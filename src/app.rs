use ratatui::widgets::ListState;
use ratatui::style::Color;
use ratatui_image::protocol::Protocol;
use crate::scraper::Article;

#[derive(PartialEq)]
pub enum InputMode { Sidebar, Reading, Searching }

#[derive(Clone, Copy)]
pub struct Theme {
    pub sidebar_bg: Color,
    pub text: Color,
    pub header: Color,
    pub border: Color,
    pub selected_bg: Color,
    pub status_bar: Color,
}

impl App {
    pub fn current_theme(&self) -> Theme {
        // "Pro" Dark Theme (Catppuccin-inspired)
        Theme {
             sidebar_bg: Color::Rgb(30, 30, 46), // Slightly lighter sidebar
             text: Color::Rgb(205, 214, 244),    // Soft white text
             header: Color::Rgb(137, 180, 250),  // Blue accent
             border: Color::Rgb(88, 91, 112),    // Muted border
             selected_bg: Color::Rgb(69, 71, 90),// Highlight
             status_bar: Color::Rgb(24, 24, 32), // Dark status bar
        }
    }
}

use crate::config::Config;

pub struct App {
    pub articles: Vec<Article>,
    pub list_state: ListState,
    pub current_image: Option<Box<dyn Protocol>>,
    pub input_mode: InputMode,
    pub show_sidebar: bool,
    pub theme_idx: usize,
    pub search_query: String,
    pub scroll: u16,
    pub is_loading: bool,
    pub config: Config,
    pub current_feed_idx: usize,
    pub error_message: Option<String>,
    pub status_message: Option<String>,
    pub show_help: bool,
    pub quit_confirm: bool,
}

impl App {
    pub fn new(config: Config) -> Self {
        Self {
            articles: Vec::new(),
            list_state: ListState::default(),
            current_image: None,
            input_mode: InputMode::Sidebar,
            show_sidebar: true,
            theme_idx: 0,
            search_query: String::new(),
            scroll: 0,
            is_loading: false,
            config,
            current_feed_idx: 0,
            error_message: None,
            status_message: None,
            show_help: false,
            quit_confirm: false,
        }
    }

    pub fn filtered_articles(&self) -> Vec<&Article> {
        self.articles.iter()
            .filter(|a| a.title.to_lowercase().contains(&self.search_query.to_lowercase()))
            .collect()
    }


}
