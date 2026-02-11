use {
    crate::{
        app::{App, InputFocus},
        colors::{BG_DARK, FG_PRIMARY, styles},
        qref::QuickRefEntry,
        ui::{action::determine_action, helper::build_label},
    },
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    edtui::{
        EditorEventHandler, EditorMode, EditorTheme, EditorView,
        actions::{Action, DeleteChar, DeleteCharForward, Paste},
        events::{KeyEventRegister, KeyInput},
    },
    miette::IntoDiagnostic,
    ratatui::{
        Frame, Terminal,
        layout::{Alignment, Constraint, Direction, Layout, Rect},
        prelude::CrosstermBackend,
        style::Style,
        text::{Line, Span},
        widgets::{
            Block, BorderType, Borders, Padding, Paragraph, Scrollbar, ScrollbarOrientation,
            ScrollbarState, Widget,
        },
    },
    std::io::Stdout,
    unicode_width::UnicodeWidthStr,
};

impl App {
    pub fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> miette::Result<()> {
        let mut event_handler = EditorEventHandler::emacs_mode();
        let binds: [(KeyCode, Action); 2] = [
            (KeyCode::Backspace, DeleteChar(1).into()),
            (KeyCode::Delete, DeleteCharForward(1).into()),
        ];

        for (key_code, action) in binds {
            event_handler.key_handler.insert(
                KeyEventRegister::new(vec![KeyInput::new(key_code)], EditorMode::Insert),
                action,
            );
        }

        event_handler.key_handler.insert(
            KeyEventRegister::new(vec![KeyInput::ctrl('v')], EditorMode::Insert),
            Paste,
        );

        loop {
            terminal.draw(|f| self.draw_ui(f)).into_diagnostic()?;

            let Event::Key(key) = event::read().into_diagnostic()? else {
                continue;
            };

            if key.kind != KeyEventKind::Press {
                continue;
            }

            let action = determine_action(self, &key);

            if action.execute(self, &mut event_handler) {
                return Ok(());
            }
        }
    }

    pub fn draw_ui(&mut self, f: &mut ratatui::Frame) {
        let outer_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(styles::border_unfocused())
            .title(Line::from(vec![Span::styled(
                " Regex Explorer ",
                styles::focused(),
            )]))
            .title_alignment(Alignment::Left);

        let inner_area = outer_block.inner(f.area());
        f.render_widget(outer_block, f.area());

        if self.show_quick_ref {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Min(40), Constraint::Length(40)])
                .split(inner_area);

            self.draw_main_content(f, chunks[0]);
            self.draw_quick_ref_panel(f, chunks[1]);
        } else {
            self.draw_main_content(f, inner_area);
        }

        if self.show_help {
            self.draw_help_modal_overlay(f, f.area());
        }
    }

    fn draw_main_content(&mut self, f: &mut ratatui::Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(6),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .horizontal_margin(2)
            .split(area);

        self.draw_regex_section(f, chunks[1], chunks[2]);
        self.draw_sample_section(f, chunks[4], chunks[5]);
        self.draw_help(f, chunks[7]);
    }

    pub fn draw_regex_section(&mut self, frame: &mut Frame, label_area: Rect, input_area: Rect) {
        let focused = self.input_focus == InputFocus::Regex;

        let status = match (&self.regex_error, &self.compiled_regex) {
            (Some(_), _) => Some(("invalid", styles::status_error())),
            (None, Some(_)) => Some(("valid", styles::status_success())),
            _ => None,
        };

        let label = build_label(
            "Regex Pattern",
            focused,
            status.map(|(t, s)| (t.to_string(), s)),
        );

        frame.render_widget(Paragraph::new(label), label_area);

        let border_style = if focused {
            if self.regex_error.is_none() {
                styles::border_error()
            } else {
                styles::border_focused()
            }
        } else {
            styles::border_unfocused()
        };

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(border_style)
            .padding(Padding::horizontal(1));

        let content = block.inner(input_area);
        let theme = EditorTheme::default()
            .block(block)
            .base(Style::default())
            .hide_cursor()
            .hide_status_line();

        EditorView::new(&mut self.regex_input)
            .theme(theme)
            .render(input_area, frame.buffer_mut());

        if focused {
            let cursor_col = self.regex_input.cursor.col;
            let cursor_row = self.regex_input.cursor.row;
            frame.set_cursor_position((
                content.x + cursor_col as u16,
                content.y + cursor_row as u16,
            ));
        }
    }

    pub fn draw_sample_section(&mut self, frame: &mut Frame, label_area: Rect, content_area: Rect) {
        let focused = self.input_focus == InputFocus::Sample;

        let status: Option<(String, Style)> = if self.match_count > 0 {
            let text = if self.match_count == 1 {
                "1 match".to_string()
            } else {
                format!("{} matches", self.match_count)
            };

            Some((text, styles::separator()))
        } else if self.compiled_regex.is_some() {
            Some(("no matches".to_string(), styles::status_warning()))
        } else {
            None
        };

        let label = crate::ui::helper::build_label("Test String", focused, status);

        frame.render_widget(Paragraph::new(label), label_area);

        let block = Block::default()
            .borders(Borders::all())
            .border_type(BorderType::Rounded)
            .border_style(if focused {
                styles::border_focused()
            } else {
                styles::border_unfocused()
            })
            .padding(Padding::horizontal(1));

        let content = block.inner(content_area);

        self.sample_view_height = content.height;
        frame.render_widget(block, content_area);

        let cursor_row = self.sample_text.cursor.row;
        let cursor_col = self.sample_text.cursor.col;
        let visible_height = content.height as usize;
        let visible_width = content.width as usize;
        let total_lines = self.sample_text.lines.len();

        self.sample_scroll_v = crate::ui::helper::calculate_viewport_scroll(
            cursor_row,
            self.sample_scroll_v,
            visible_height,
            total_lines,
        );

        self.sample_scroll_h = crate::ui::helper::calculate_viewport_scroll(
            cursor_col,
            self.sample_scroll_h,
            visible_width,
            cursor_col + visible_width,
        );

        let highlighted = self.get_highlighted_text();
        let viewport = crate::ui::helper::extract_viewport_text(
            highlighted,
            self.sample_scroll_v,
            visible_height,
        );

        let paragraph = Paragraph::new(viewport).scroll((0, self.sample_scroll_h));

        frame.render_widget(paragraph, content);

        if focused {
            let rel_row = cursor_row.saturating_sub(self.sample_scroll_v as usize);
            let rel_col = cursor_col.saturating_sub(self.sample_scroll_h as usize);

            if rel_col < content.height as usize && rel_col < content.width as usize {
                frame.set_cursor_position((content.x + rel_col as u16, content.y + rel_row as u16));
            }
        }
    }

    pub fn draw_help(&mut self, frame: &mut Frame, area: Rect) {
        let sep = Span::styled("  •  ", styles::separator());

        let mut spans = vec![
            Self::help_key("Tab"),
            Self::help_desc(" Switch Focus"),
            sep.clone(),
            Self::help_key("Esc"),
            Self::help_desc(" Focus Regex"),
            sep.clone(),
            Self::help_key("Ctrl+C"),
            Self::help_desc(" Copy from the focused field"),
            sep.clone(),
            Self::help_key("F1"),
            Self::help_desc(if self.show_quick_ref {
                " Hide Quick Ref"
            } else {
                " Quick Ref"
            }),
            sep.clone(),
            Self::help_key("F2"),
            Self::help_desc(" Help"),
            sep.clone(),
            Self::help_key("Ctrl+Q"),
            Self::help_desc(" Exit"),
        ];

        if self.show_quick_ref && self.input_focus == InputFocus::QuickRef {
            spans.push(sep);
            spans.push(Self::help_key("↑↓"));
            spans.push(Self::help_desc(" Navigate"));
            spans.push(Span::styled("  ", styles::separator()));
            spans.push(Self::help_key("←→"));
            spans.push(Self::help_desc(" Scroll"));
            spans.push(Span::styled("  ", styles::separator()));
            spans.push(Self::help_key("Enter"));
            spans.push(Self::help_desc(" Insert"));
        }

        frame.render_widget(Paragraph::new(Line::from(spans)), area);
    }

    pub fn draw_quick_ref_panel(&mut self, frame: &mut Frame, area: Rect) {
        let focused = self.input_focus == InputFocus::QuickRef;
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(if focused {
                styles::border_focused()
            } else {
                styles::border_unfocused()
            })
            .title(Line::from(vec![Span::styled(
                " Quick Reference ",
                styles::focused(),
            )]))
            .title_alignment(Alignment::Center)
            .padding(Padding::horizontal(1));

        let inner = block.inner(area);
        let visible_height = inner.height as usize;
        let visible_width = inner.width;

        frame.render_widget(block, area);

        self.quick_ref_view_height = visible_height;
        self.quick_ref_view_width = visible_width;

        if self.quick_ref_selected < self.quick_ref_scroll {
            self.quick_ref_scroll = self.quick_ref_selected;
        } else if self.quick_ref_selected >= self.quick_ref_scroll + visible_height {
            self.quick_ref_scroll = self.quick_ref_selected - visible_height + 1;
        }

        let lines: Vec<Line> = self
            .quick_ref_entries
            .iter()
            .enumerate()
            .skip(self.quick_ref_scroll)
            .take(visible_height)
            .map(|(idx, entry)| {
                Self::build_quick_ref_line(entry, idx, self.quick_ref_selected, focused)
            })
            .collect();

        let paragraph = Paragraph::new(lines).scroll((0, self.quick_ref_scroll_h as u16));
        frame.render_widget(paragraph, inner);

        if self.quick_ref_entries.len() > visible_height {
            self.draw_scrollbar(
                frame,
                area,
                self.quick_ref_entries.len(),
                self.quick_ref_scroll,
            );
        }
    }

    pub fn build_quick_ref_line(
        entry: &QuickRefEntry,
        idx: usize,
        selected: usize,
        focused: bool,
    ) -> Line<'static> {
        const SYNTAX_WIDTH: usize = 14;

        match entry {
            QuickRefEntry::Category(name) => Line::from(vec![Span::styled(
                format!("─ {} ─────────────────────────────────────", name),
                styles::category_header(),
            )]),
            QuickRefEntry::Item(item) => {
                let is_selected = idx == selected && focused;
                let syntax = format!("{:<width$}", item.syntax, width = SYNTAX_WIDTH);

                if is_selected {
                    Line::from(vec![
                        Span::styled(syntax, styles::selected_bold()),
                        Span::styled(" ", styles::selected()),
                        Span::styled(item.description.to_string(), styles::selected()),
                        Span::styled("          ", styles::selected()),
                    ])
                } else {
                    Line::from(vec![
                        Span::styled(syntax, styles::focused()),
                        Span::styled(" ", styles::unfocused()),
                        Span::styled(item.description.to_string(), styles::unfocused()),
                    ])
                }
            }
        }
    }

    fn draw_scrollbar(
        &mut self,
        frame: &mut ratatui::Frame,
        area: Rect,
        total: usize,
        position: usize,
    ) {
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(Some("↑"))
            .end_symbol(Some("↓"));

        let mut state = ScrollbarState::new(total).position(position);

        let scrollbar_area = Rect {
            x: area.x + area.width - 2,
            y: area.y + 1,
            width: 1,
            height: area.height.saturating_sub(2),
        };

        frame.render_stateful_widget(scrollbar, scrollbar_area, &mut state);
    }

    fn draw_help_modal_overlay(&self, frame: &mut ratatui::Frame, area: Rect) {
        let help_lines = vec![
            "Global Shortcuts",
            "  Ctrl+Q       Exit",
            "  F2           Toggle Help",
            "  F1           Toggle Quick Ref",
            "  Tab          Switch Focus",
            "  Esc          Focus Regex",
            "",
            "Quick Reference Panel",
            "  ↑↓ / jk      Navigate",
            "  ←→ / hl      Scroll",
            "  Enter        Insert",
            "  PgUp/PgDn    Page Scroll",
            "  Home         Scroll to Start",
            "",
            "Regex Pattern Pane (single line)",
            "  ←→                    Move cursor",
            "  Ctrl+F/B              Forward/Back char",
            "  Ctrl+A/E              Line head/end",
            "  Alt+F/B               Forward/Back word",
            "  Backspace/Ctrl+H      Delete char before",
            "  Delete/Ctrl+D         Delete char after",
            "  Ctrl+K                Delete to line end",
            "  Alt+U                 Delete to line head",
            "  Alt+Backspace         Delete word before",
            "  Alt+D                 Delete word after",
            "  Ctrl+U                Undo",
            "  Ctrl+R                Redo",
            "  Ctrl+V / Ctrl+Y       Paste from clipboard",
            "  Ctrl+C                Copy from focused field",
            "",
            "Test String Pane (multi-line) (same as above plus:)",
            "  Ctrl+N/P              Next/Previous line",
            "  Enter/Ctrl+J          Insert newline",
            "",
            "Press any key to close",
        ];

        let content_height = help_lines.len() as u16;
        let content_width = help_lines
            .iter()
            .map(|line| line.width() as u16)
            .max()
            .unwrap_or(30);

        let modal_width = (content_width + 6).min(area.width - 4);
        let modal_height = (content_height + 4).min(area.height - 4);
        let modal_x = (area.width - modal_width) / 2;
        let modal_y = (area.height - modal_height) / 2;
        let modal_area = Rect::new(modal_x, modal_y, modal_width, modal_height);
        let modal_bg = Style::default().bg(BG_DARK).fg(FG_PRIMARY);
        let buf = frame.buffer_mut();

        for y in modal_area.y..modal_area.y + modal_area.height {
            for x in modal_area.x..modal_area.x + modal_area.width {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(' ');
                    cell.set_style(modal_bg);
                }
            }
        }

        let modal_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(styles::border_focused().bg(BG_DARK))
            .style(modal_bg)
            .title(Line::from(vec![Span::styled(
                " Keybindings Help ",
                styles::focused().bg(BG_DARK),
            )]))
            .title_alignment(Alignment::Center)
            .padding(Padding::horizontal(2));

        let inner_area = modal_block.inner(modal_area);
        frame.render_widget(modal_block, modal_area);

        let help_text: Vec<Line> = help_lines
            .into_iter()
            .map(|line| {
                if line.is_empty() {
                    Line::from(Span::styled(" ", modal_bg))
                } else if line.starts_with("  ") {
                    let parts: Vec<&str> = line.splitn(2, "  ").collect();
                    if parts.len() == 2 {
                        Line::from(vec![
                            Span::styled(parts[0].trim_end(), styles::focused().bg(BG_DARK)),
                            Span::styled(" ", modal_bg),
                            Span::styled(parts[1], styles::modal_desc().bg(BG_DARK)),
                        ])
                    } else {
                        Line::from(vec![Span::styled(line, styles::modal_desc().bg(BG_DARK))])
                    }
                } else {
                    Line::from(vec![Span::styled(
                        line,
                        styles::category_header().bg(BG_DARK),
                    )])
                }
            })
            .collect();

        let paragraph = Paragraph::new(help_text)
            .style(modal_bg)
            .wrap(ratatui::widgets::Wrap { trim: false })
            .scroll((0, 0));

        frame.render_widget(paragraph, inner_area);
    }

    fn help_key(text: &str) -> Span<'static> {
        Span::styled(text.to_string(), styles::focused())
    }

    fn help_desc(text: &str) -> Span<'static> {
        Span::styled(text.to_string(), styles::separator())
    }
}
