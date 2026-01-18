use ratatui::text::{Line, Span, Text};
use ratatui::style::{Style, Color, Modifier};
use pulldown_cmark::{Parser, Event, Tag, TagEnd, HeadingLevel};

pub struct MarkdownRenderer {
    current_style: Style,
}

impl MarkdownRenderer {
    pub fn new() -> Self {
        Self {
            current_style: Style::default().fg(Color::Gray),
        }
    }

    pub fn render(mut self, markdown: &str, _width: usize) -> Text<'static> {
        let parser = Parser::new(markdown);
        let mut lines = Vec::new();
        let mut current_line = Vec::new();

        for event in parser {
            match event {
                Event::Start(tag) => {
                    match tag {
                        Tag::Heading { level, .. } => {
                            self.current_style = match level {
                                HeadingLevel::H1 => Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
                                HeadingLevel::H2 => Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                                _ => Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                            };
                            if !current_line.is_empty() {
                                lines.push(Line::from(current_line.clone()));
                                current_line.clear();
                            }
                        }
                        Tag::Paragraph => {
                             if !current_line.is_empty() {
                                lines.push(Line::from(current_line.clone()));
                                current_line.clear();
                                lines.push(Line::from("")); // Margin
                            }
                        }
                        Tag::Strong => self.current_style = self.current_style.add_modifier(Modifier::BOLD),
                        Tag::Emphasis => self.current_style = self.current_style.add_modifier(Modifier::ITALIC),
                        Tag::List(_) => {
                            if !current_line.is_empty() {
                                lines.push(Line::from(current_line.clone()));
                                current_line.clear();
                            }
                        }
                        Tag::Item => {
                           current_line.push(Span::styled("• ", Style::default().fg(Color::Green)));
                        }
                        Tag::CodeBlock(_) => {
                            self.current_style = Style::default().bg(Color::Rgb(40, 40, 40)).fg(Color::White);
                        }
                        _ => {}
                    }
                }
                Event::End(tag) => {
                    match tag {
                        TagEnd::Heading(..) => {
                            self.current_style = Style::default().fg(Color::Gray);
                            lines.push(Line::from(current_line.clone()));
                            current_line.clear();
                            lines.push(Line::from("")); // Margin
                        }
                        TagEnd::Paragraph => {
                            lines.push(Line::from(current_line.clone()));
                            current_line.clear();
                        }
                        TagEnd::Strong => self.current_style = self.current_style.remove_modifier(Modifier::BOLD),
                        TagEnd::Emphasis => self.current_style = self.current_style.remove_modifier(Modifier::ITALIC),
                        TagEnd::List(_) => {
                             // End of list margin
                             if !current_line.is_empty() {
                                lines.push(Line::from(current_line.clone()));
                                current_line.clear();
                            }
                             lines.push(Line::from(""));
                        }
                        TagEnd::Item => {
                            lines.push(Line::from(current_line.clone()));
                            current_line.clear();
                        }
                         TagEnd::CodeBlock => {
                            self.current_style = Style::default().fg(Color::Gray);
                            lines.push(Line::from(current_line.clone()));
                            current_line.clear();
                        }
                        _ => {}
                    }
                }
                Event::Text(text) => {
                    current_line.push(Span::styled(text.to_string(), self.current_style));
                }
                Event::Code(text) => {
                    current_line.push(Span::styled(format!(" `{}` ", text), Style::default().bg(Color::DarkGray).fg(Color::White)));
                }
                Event::SoftBreak => {
                    current_line.push(Span::raw(" "));
                }
                Event::HardBreak => {
                    lines.push(Line::from(current_line.clone()));
                    current_line.clear();
                }
                _ => {}
            }
        }

        if !current_line.is_empty() {
            lines.push(Line::from(current_line));
        }

        Text::from(lines)
    }
}
