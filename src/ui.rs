use ratatui::{prelude::*, widgets::*};
use ratatui_image::Image;
use crate::app::{App, InputMode};

pub fn render(f: &mut Frame, app: &mut App) {
    let theme = app.current_theme();
    
    // Main Layout (Header, Content, Footer)
    let vertical_layout = Layout::vertical([
        Constraint::Length(3), // Header
        Constraint::Min(0),    // Body
        Constraint::Length(1), // Footer
    ]).split(f.area());

    // --- Header ---
    let search_style = if app.input_mode == InputMode::Searching { Color::Yellow } else { theme.border };
    let border_type = BorderType::Rounded;

    f.render_widget(
        Paragraph::new(format!(" 🔍 Search: {}█", app.search_query))
            .block(Block::bordered()
                .title(" NewReader-RS ")
                .title_alignment(Alignment::Center)
                .border_type(border_type)
                .border_style(Style::default().fg(search_style))),
        vertical_layout[0],
    );

    // --- Body ---
    let body_chunks = Layout::horizontal(if app.show_sidebar {
        vec![Constraint::Percentage(25), Constraint::Percentage(75)]
    } else {
        vec![Constraint::Percentage(0), Constraint::Percentage(100)]
    }).split(vertical_layout[1]);

    // Sidebar
    if app.show_sidebar {
        let current_feed_name = app.config.feeds.get(app.current_feed_idx)
            .map(|f| f.name.as_str())
            .unwrap_or("Feed");

        let list_items: Vec<ListItem> = app.filtered_articles()
            .iter()
            .map(|a| {
                let s = if a.title.chars().count() > 30 { 
                    format!("{}...", a.title.chars().take(27).collect::<String>()) 
                } else { 
                    a.title.clone() 
                };
                ListItem::new(s).style(Style::default().fg(theme.text))
            })
            .collect();

        let list = List::new(list_items)
            .block(Block::bordered()
                .title(format!(" {} ", current_feed_name))
                .border_type(border_type)
                .border_style(Style::default().fg(if app.input_mode == InputMode::Sidebar { theme.header } else { theme.border })))
            .style(Style::default().bg(theme.sidebar_bg))
            .highlight_style(Style::default().bg(theme.selected_bg).fg(Color::White).add_modifier(Modifier::BOLD))
            .highlight_symbol(">> ");

        f.render_stateful_widget(list, body_chunks[0], &mut app.list_state);
    }
    
    // Error Popup / Message
    if let Some(err) = &app.error_message {
        let area = centered_rect(60, 20, f.area());
        f.render_widget(Clear, area);
        f.render_widget(
            Paragraph::new(err.as_str())
                .block(Block::bordered().title(" Error ").border_style(Style::default().fg(Color::Red)).border_type(border_type))
                .wrap(Wrap { trim: true }),
            area
        );
    }

    // Help Screen
    if app.show_help {
        let area = centered_rect(70, 70, f.area());
        f.render_widget(Clear, area);
        
        let help_text = vec![
            "━━━ KEYBOARD SHORTCUTS ━━━",
            "",
            "Navigation:",
            "  ↑/↓ or j/k    Navigate articles / Scroll content",
            "  Page Up/Down   Fast scroll (reading mode)",
            "  Ctrl+U/D       Fast scroll (reading mode)",
            "  h/l or ←/→     Switch Sidebar / Reader",
            "  Enter          Open article",
            "",
            "Actions:",
            "  o              Open article in browser",
            "  n              Next feed",
            "  r              Refresh current feed",
            "  /              Search articles",
            "  e              Dismiss error",
            "",
            "View:",
            "  s              Toggle sidebar",
            "  t              Toggle theme",
            "  ?              Toggle this help",
            "",
            "Other:",
            "  q              Quit (press twice)",
            "",
            "Press '?' to close this help",
        ].join("\n");
        
        f.render_widget(
            Paragraph::new(help_text)
                .block(Block::bordered()
                    .title(" 📖 Help ")
                    .title_alignment(Alignment::Center)
                    .border_style(Style::default().fg(theme.header))
                    .border_type(border_type))
                .style(Style::default().fg(theme.text))
                .alignment(Alignment::Left)
                .wrap(Wrap { trim: false }),
            area
        );
    }

    // Reader Pane
    if let Some(idx) = app.list_state.selected() {
        let filtered = app.filtered_articles();
        if let Some(art) = filtered.get(idx) {
            
            // 1. Split Title from Content
            let main_split = Layout::vertical([
                Constraint::Length(3), // Title
                Constraint::Min(0),    // Content
            ]).split(body_chunks[1]);

            // Article Title
            f.render_widget(
                Paragraph::new(art.title.as_str())
                    .alignment(Alignment::Center)
                    .style(Style::default().fg(theme.header).add_modifier(Modifier::BOLD | Modifier::UNDERLINED))
                    .block(Block::new().borders(Borders::BOTTOM).border_style(Style::default().fg(theme.border))), 
                main_split[0]
            );

            // 2. GUI-like "Hero Image" Layout
            // Image always goes on top, constrained height, centered.
            let has_image = app.current_image.is_some();
            let (image_area, text_area) = if has_image {
                // Fixed height for hero image (e.g., 30% or max 12 rows)
                let chunks = Layout::vertical([
                     Constraint::Max(12), // Hero Banner Height
                     Constraint::Min(0),  // Text Body
                ]).split(main_split[1]);
                
                // Centering the image horizontally within the top chunk
                let img_chunk = chunks[0];
                let center_chunks = Layout::horizontal([
                    Constraint::Fill(1),
                    Constraint::Min(40), // Min width for image
                    Constraint::Fill(1),
                ]).split(img_chunk);
                
                (Some(center_chunks[1]), chunks[1])
            } else {
                (None, main_split[1])
            };

            // Render Image with "Card" styling
            if let Some(area) = image_area {
                if let Some(protocol) = &app.current_image {
                    // Draw a protocol-agnostic border/block around image area first
                     f.render_widget(
                        Block::bordered()
                            .border_type(BorderType::Thick)
                            .border_style(Style::default().fg(theme.border)),
                        area
                    );
                    // Render image inside
                    let inner_area = area.inner(Margin { vertical: 1, horizontal: 1 });
                    f.render_widget(Image::new(protocol.as_ref()), inner_area);
                }
            }

            use crate::text_renderer::MarkdownRenderer;

            // RICH TEXT RENDERING
            let renderer = MarkdownRenderer::new();
            
            // Show loading indicator if still fetching content
            let content_text = if app.is_loading && art.content == "Select an article to load..." {
                "⏳ Loading article content...".to_string()
            } else {
                art.content.clone()
            };
            
            let rendered_text = renderer.render(&content_text, text_area.width as usize);

            f.render_widget(
                Paragraph::new(rendered_text)
                    .wrap(Wrap { trim: false }) 
                    .scroll((app.scroll, 0))
                    .block(Block::default() // Clean look
                        .padding(Padding::uniform(1))),
                text_area
            );
        }
    } else {
         // Empty State
         let empty_message = if app.articles.is_empty() {
             "📰 Welcome to NewReader-RS\n\n\
              Press 'n' to switch feeds\n\
              Press 'r' to refresh current feed\n\
              Press '/' to search articles"
         } else {
             "👆 Select an article from the sidebar to read\n\n\
              Use ↑/↓ or j/k to navigate"
         };
         
         f.render_widget(
            Paragraph::new(empty_message)
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.text))
                .block(Block::bordered().border_type(border_type).border_style(Style::default().fg(theme.border))),
            body_chunks[1]
        );
    }

    // --- Footer ---
    let mode_str = match app.input_mode {
        InputMode::Sidebar => "SIDEBAR",
        InputMode::Reading => "READING",
        InputMode::Searching => "SEARCH",
    };
    
    // Status or article count
    let status_or_info = if let Some(status) = &app.status_message {
        status.clone()
    } else {
        let total_articles = app.articles.len();
        let filtered_count = app.filtered_articles().len();
        if app.search_query.is_empty() {
            format!("Articles: {}", total_articles)
        } else {
            format!("Articles: {} / {}", filtered_count, total_articles)
        }
    };
    
    let footer_text = format!(
        " {} | {} | [?] Help | [q] Quit | [o] Open in Browser ", 
        mode_str, 
        status_or_info
    );
    f.render_widget(
        Paragraph::new(footer_text)
            .style(Style::default().bg(theme.status_bar).fg(theme.text)),
        vertical_layout[2]
    );
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(r);

    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(popup_layout[1])[1]
}
