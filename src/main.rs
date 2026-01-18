mod app;
mod cache;
mod scraper;
mod ui;
mod config;
mod text_renderer;

use crate::app::InputMode;
use crate::config::Config;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, EnableMouseCapture, DisableMouseCapture, MouseEventKind},
    execute,
    terminal::*,
};
use ratatui::prelude::*;
use ratatui_image::picker::Picker;
use std::{error::Error, sync::Arc, time::Duration};
use tokio::sync::mpsc;

pub enum Msg {
    Feed(Result<Vec<scraper::Article>, String>),
    Content(usize, String, Option<Box<dyn ratatui_image::protocol::Protocol>>),
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // --- Config ---
    let config = Config::load().unwrap_or_else(|_| Config::default());

    // --- Terminal Setup ---
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    // --- State & Background Communication ---
    let (tx, mut rx) = mpsc::channel(20);
    let mut app = app::App::new(config);
    let picker = Picker::from_termios().unwrap_or(Picker::new((8, 12)));
    let cache = Arc::new(cache::CacheManager::new());

    // Initial Fetch
    // Fetch the first feed if available
    if let Some(feed_config) = app.config.feeds.first() {
        let t_tx = tx.clone();
        let url = feed_config.url.clone();
        tokio::spawn(async move {
            match scraper::fetch_feed(&url).await {
                Ok(arts) => { let _ = t_tx.send(Msg::Feed(Ok(arts))).await; }
                Err(e) => { let _ = t_tx.send(Msg::Feed(Err(e.to_string()))).await; }
            }
        });
        app.is_loading = true;
    }

    loop {
        terminal.draw(|f| ui::render(f, &mut app))?;

        if event::poll(Duration::from_millis(10))? {
            match event::read()? {
                Event::Key(key) => {
                    if key.kind == KeyEventKind::Release {
                        continue;
                    }

                match app.input_mode {
                    InputMode::Searching => match key.code {
                        KeyCode::Enter | KeyCode::Esc => app.input_mode = InputMode::Sidebar,
                        KeyCode::Backspace => {
                            app.search_query.pop();
                        }
                        KeyCode::Char(c) => {
                            app.search_query.push(c);
                        }
                        _ => {}
                    },
                // Unified Command Mode (Sidebar + Reading)
                InputMode::Sidebar | InputMode::Reading => match key.code {
                    // --- Global Commands ---
                    KeyCode::Char('q') => {
                        if app.quit_confirm {
                            break;
                        } else {
                            app.quit_confirm = true;
                            app.status_message = Some("Press 'q' again to quit".to_string());
                        }
                    }
                    KeyCode::Char('?') => app.show_help = !app.show_help,
                    KeyCode::Char('t') => app.theme_idx = (app.theme_idx + 1) % 2,
                    KeyCode::Char('s') => app.show_sidebar = !app.show_sidebar,
                    KeyCode::Char('e') => app.error_message = None, // Dismiss error
                    KeyCode::Char('o') => {
                        // Open current article in browser
                        if let Some(idx) = app.list_state.selected() {
                            let filtered = app.filtered_articles();
                            if let Some(art) = filtered.get(idx) {
                                let url = art.url.clone();
                                std::thread::spawn(move || {
                                    let _ = std::process::Command::new("open").arg(&url).spawn();
                                });
                                app.status_message = Some("Opening in browser...".to_string());
                            }
                        }
                    }
                    KeyCode::Char('/') => {
                        app.input_mode = InputMode::Searching;
                        app.search_query.clear();
                    }
                    
                    // --- Navigation Commands (Feed / Refresh) ---
                    KeyCode::Char('n') => {
                             if !app.config.feeds.is_empty() {
                                 app.current_feed_idx = (app.current_feed_idx + 1) % app.config.feeds.len();
                                 app.articles.clear();
                                 app.list_state.select(None);
                                 app.current_image = None;
                                 app.is_loading = true;
                                 app.error_message = None;

                                 // Auto-switch back to sidebar to show new list
                                 app.input_mode = InputMode::Sidebar;

                                 if let Some(feed) = app.config.feeds.get(app.current_feed_idx) {
                                     app.status_message = Some(format!("Loading feed: {}", feed.name));
                                     let t_tx = tx.clone();
                                     let url = feed.url.clone();
                                     tokio::spawn(async move {
                                         match scraper::fetch_feed(&url).await {
                                            Ok(arts) => { let _ = t_tx.send(Msg::Feed(Ok(arts))).await; }
                                            Err(e) => { let _ = t_tx.send(Msg::Feed(Err(e.to_string()))).await; }
                                         }
                                     });
                                 }
                             }
                    }
                    KeyCode::Char('r') => {
                             if let Some(feed) = app.config.feeds.get(app.current_feed_idx) {
                                 app.is_loading = true;
                                 app.error_message = None;
                                 app.status_message = Some("Refreshing feed...".to_string());
                                 let t_tx = tx.clone();
                                 let url = feed.url.clone();
                                 tokio::spawn(async move {
                                     match scraper::fetch_feed(&url).await {
                                        Ok(arts) => { let _ = t_tx.send(Msg::Feed(Ok(arts))).await; }
                                        Err(e) => { let _ = t_tx.send(Msg::Feed(Err(e.to_string()))).await; }
                                     }
                                 });
                             }
                    }

                    // --- Mode Switching ---
                    KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
                         app.input_mode = InputMode::Reading;
                    }
                    KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left => {
                         app.input_mode = InputMode::Sidebar;
                    }

                    // --- Context Specific Scrolling / Selection ---
                    KeyCode::Down | KeyCode::Char('j') => {
                        if app.input_mode == InputMode::Reading {
                            app.scroll = app.scroll.saturating_add(1);
                        } else {
                            // Sidebar Logic (Next Item)
                            if !app.filtered_articles().is_empty() {
                                let len = app.filtered_articles().len();
                                let current = app.list_state.selected().unwrap_or(0);
                                let next = (current + 1).min(len - 1);
                                
                                // Trigger load if changed
                                if next != current || app.list_state.selected().is_none() {
                                    app.list_state.select(Some(next));
                                    // Trigger content fetch logic (simplified reuse)
                                    let url = app.filtered_articles()[next].url.clone();
                                    app.current_image = None;
                                    app.scroll = 0;
                                    app.is_loading = true;
                                    let tx_c = tx.clone();
                                    let cache_c = cache.clone();
                                    let mut picker_c = picker.clone();
                                    tokio::spawn(async move {
                                        let (text, img_url) = scraper::fetch_full_content(&url).await;
                                        let mut prot = None;
                                        if let Some(u) = img_url {
                                            if let Some(img) = cache_c.get_image(&u).await {
                                                prot = picker_c.new_protocol(img, Rect::new(0,0,100,50), ratatui_image::Resize::Fit(None)).ok();
                                            }
                                        }
                                        let _ = tx_c.send(Msg::Content(next, text, prot)).await;
                                    });
                                }
                            }
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if app.input_mode == InputMode::Reading {
                            app.scroll = app.scroll.saturating_sub(1);
                        } else {
                            // Sidebar Logic (Prev Item)
                            if !app.filtered_articles().is_empty() {
                                let current = app.list_state.selected().unwrap_or(0);
                                let next = current.saturating_sub(1);
                                
                                if next != current {
                                    app.list_state.select(Some(next));
                                    // Trigger content fetch logic
                                    let url = app.filtered_articles()[next].url.clone();
                                    app.current_image = None;
                                    app.scroll = 0;
                                    app.is_loading = true;
                                    let tx_c = tx.clone();
                                    let cache_c = cache.clone();
                                    let mut picker_c = picker.clone();
                                    tokio::spawn(async move {
                                        let (text, img_url) = scraper::fetch_full_content(&url).await;
                                        let mut prot = None;
                                        if let Some(u) = img_url {
                                            if let Some(img) = cache_c.get_image(&u).await {
                                                prot = picker_c.new_protocol(img, Rect::new(0,0,100,50), ratatui_image::Resize::Fit(None)).ok();
                                            }
                                        }
                                        let _ = tx_c.send(Msg::Content(next, text, prot)).await;
                                    });
                                }
                            }
                        }
                    }
                    
                    // --- Page Scrolling (Reading Mode Only) ---
                    KeyCode::PageDown => {
                        if app.input_mode == InputMode::Reading {
                            app.scroll = app.scroll.saturating_add(10);
                        }
                    }
                    KeyCode::PageUp => {
                        if app.input_mode == InputMode::Reading {
                            app.scroll = app.scroll.saturating_sub(10);
                        }
                    }
                    KeyCode::Char('d') if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) => {
                        if app.input_mode == InputMode::Reading {
                            app.scroll = app.scroll.saturating_add(10);
                        }
                    }
                    KeyCode::Char('u') if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) => {
                        if app.input_mode == InputMode::Reading {
                            app.scroll = app.scroll.saturating_sub(10);
                        }
                    }
                    _ => {
                        // Clear quit confirmation on any other key
                        app.quit_confirm = false;
                    }
                }
                }
                }
                Event::Mouse(mouse) => {
                    let kind = mouse.kind;
                    match app.input_mode {
                        InputMode::Sidebar => {
                            if matches!(kind, MouseEventKind::ScrollDown) {
                                let count = app.filtered_articles().len();
                                if count > 0 {
                                     let idx = app.list_state.selected().unwrap_or(0);
                                     let new_idx = (idx + 1).min(count - 1);
                                     if new_idx != idx {
                                         app.list_state.select(Some(new_idx));
                                         // Trigger content fetch
                                         let url = app.filtered_articles()[new_idx].url.clone();
                                         app.current_image = None;
                                         app.scroll = 0;
                                         app.is_loading = true;
                                         let tx_c = tx.clone();
                                         let cache_c = cache.clone();
                                         let mut picker_c = picker.clone();
                                         tokio::spawn(async move {
                                             let (text, img_url) = scraper::fetch_full_content(&url).await;
                                             let mut prot = None;
                                             if let Some(u) = img_url {
                                                 if let Some(img) = cache_c.get_image(&u).await {
                                                     prot = picker_c.new_protocol(img, Rect::new(0,0,100,50), ratatui_image::Resize::Fit(None)).ok();
                                                 }
                                             }
                                             let _ = tx_c.send(Msg::Content(new_idx, text, prot)).await;
                                         });
                                     }
                                }
                            } else if matches!(kind, MouseEventKind::ScrollUp) {
                                let count = app.filtered_articles().len();
                                if count > 0 {
                                     let idx = app.list_state.selected().unwrap_or(0);
                                     let new_idx = idx.saturating_sub(1);
                                      if new_idx != idx {
                                         app.list_state.select(Some(new_idx));
                                         // Trigger content fetch
                                         let url = app.filtered_articles()[new_idx].url.clone();
                                         app.current_image = None;
                                         app.scroll = 0;
                                         app.is_loading = true;
                                         let tx_c = tx.clone();
                                         let cache_c = cache.clone();
                                         let mut picker_c = picker.clone();
                                         tokio::spawn(async move {
                                             let (text, img_url) = scraper::fetch_full_content(&url).await;
                                             let mut prot = None;
                                             if let Some(u) = img_url {
                                                 if let Some(img) = cache_c.get_image(&u).await {
                                                     prot = picker_c.new_protocol(img, Rect::new(0,0,100,50), ratatui_image::Resize::Fit(None)).ok();
                                                 }
                                             }
                                             let _ = tx_c.send(Msg::Content(new_idx, text, prot)).await;
                                         });
                                     }
                                }
                            }
                        }
                        InputMode::Reading => {
                             match kind {
                                MouseEventKind::ScrollDown => app.scroll = app.scroll.saturating_add(1),
                                MouseEventKind::ScrollUp => app.scroll = app.scroll.saturating_sub(1),
                                _ => {}
                            }
                        }
                         _ => {}
                    }
                }
                _ => {}
            }
        }

        // Handle background messages
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Feed(res) => {
                    app.is_loading = false;
                    match res {
                        Ok(a) => app.articles = a,
                        Err(e) => app.error_message = Some(e),
                    }
                },
                Msg::Content(idx, txt, img) => {
                    if app.list_state.selected() == Some(idx) {
                        let target_url = {
                            app.filtered_articles()
                                .get(idx)
                                .map(|a| a.url.clone())
                        };

                        if let Some(url) = target_url {
                            if let Some(art) = app.articles.iter_mut().find(|a| a.url == url) {
                                art.content = txt;
                            }
                        }
                        
                        app.current_image = img;
                        app.is_loading = false;
                    }
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    Ok(())
}
