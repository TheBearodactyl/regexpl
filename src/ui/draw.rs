use {
    crate::{
        app::{App, InputFocus, RightPanelTab},
        colors::{BG_DARK, FG_PRIMARY, styles},
        qref::QuickRefEntry,
        snippets::SnippetEntry,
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
            ScrollbarState, Tabs, Widget,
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

        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(40), Constraint::Length(44)])
            .split(inner_area);

        self.draw_main_content(f, chunks[0]);
        self.draw_right_panel(f, chunks[1]);

        if self.show_help {
            self.draw_help_modal_overlay(f, f.area());
        }
    }

    fn draw_main_content(&mut self, f: &mut ratatui::Frame, area: Rect) {
        let has_substitution =
            !self.get_replacement_input().is_empty() && self.compiled_regex.is_some();

        let constraints = if has_substitution {
            vec![
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Min(3),
                Constraint::Length(1),
                Constraint::Min(3),
                Constraint::Length(1),
                Constraint::Length(1),
            ]
        } else {
            vec![
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Min(6),
                Constraint::Length(1),
                Constraint::Length(1),
            ]
        };

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints(constraints)
            .horizontal_margin(2)
            .split(area);

        self.draw_regex_section(f, chunks[1], chunks[2]);
        self.draw_replacement_section(f, chunks[3], chunks[4]);
        self.draw_sample_section(f, chunks[5], chunks[6]);

        if has_substitution {
            self.draw_substitution_section(f, chunks[7], chunks[8]);
            self.draw_help(f, *chunks.last().unwrap());
        } else {
            self.draw_help(f, *chunks.last().unwrap());
        }
    }

    fn draw_right_panel(&mut self, f: &mut Frame, area: Rect) {
        let focused = self.input_focus == InputFocus::RightPanel;

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(if focused {
                styles::border_focused()
            } else {
                styles::border_unfocused()
            })
            .padding(Padding::horizontal(1));

        let inner = block.inner(area);
        f.render_widget(block, area);

        let panel_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(1),
            ])
            .split(inner);

        let tab_titles = vec!["Quick Ref", "Explain", "Snippets"];
        let tabs = Tabs::new(tab_titles)
            .select(self.right_panel_tab.index())
            .style(styles::tab_inactive())
            .highlight_style(styles::tab_active())
            .divider(" | ");

        f.render_widget(tabs, panel_chunks[0]);

        let content_area = panel_chunks[2];

        match self.right_panel_tab {
            RightPanelTab::QuickRef => self.draw_quick_ref_content(f, content_area, focused),
            RightPanelTab::Explain => self.draw_explain_content(f, content_area),
            RightPanelTab::Snippets => self.draw_snippets_content(f, content_area, focused),
        }
    }

    fn draw_quick_ref_content(&mut self, frame: &mut Frame, area: Rect, focused: bool) {
        let visible_height = area.height as usize;
        let visible_width = area.width;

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
        frame.render_widget(paragraph, area);

        if self.quick_ref_entries.len() > visible_height {
            self.draw_scrollbar(
                frame,
                area,
                self.quick_ref_entries.len(),
                self.quick_ref_scroll,
            );
        }
    }

    fn draw_explain_content(&mut self, frame: &mut Frame, area: Rect) {
        let visible_height = area.height as usize;
        self.explain_view_height = visible_height;

        if let Some(ref err) = self.explain_error {
            let err_line = Line::from(vec![Span::styled(err.clone(), styles::status_error())]);
            frame.render_widget(Paragraph::new(vec![err_line]), area);
            return;
        }

        if self.explain_lines.is_empty() {
            let hint = Line::from(vec![Span::styled(
                "Enter a regex to see its explanation",
                styles::unfocused(),
            )]);
            frame.render_widget(Paragraph::new(vec![hint]), area);
            return;
        }

        let max_scroll = self.explain_lines.len().saturating_sub(visible_height);
        self.explain_scroll = self.explain_scroll.min(max_scroll);

        let lines: Vec<Line> = self
            .explain_lines
            .iter()
            .skip(self.explain_scroll)
            .take(visible_height)
            .map(|entry| {
                let indent = "  ".repeat(entry.depth);
                let frag_span = if entry.regex_fragment.is_empty() {
                    Span::styled("", Style::default())
                } else {
                    Span::styled(format!("{} ", entry.regex_fragment), styles::focused())
                };
                let desc_span = Span::styled(entry.description.clone(), styles::unfocused());
                Line::from(vec![Span::raw(indent), frag_span, desc_span])
            })
            .collect();

        let paragraph = Paragraph::new(lines).scroll((0, self.explain_scroll_h as u16));
        frame.render_widget(paragraph, area);

        if self.explain_lines.len() > visible_height {
            self.draw_scrollbar(frame, area, self.explain_lines.len(), self.explain_scroll);
        }
    }

    fn draw_snippets_content(&mut self, frame: &mut Frame, area: Rect, focused: bool) {
        let visible_height = area.height as usize;
        self.snippet_view_height = visible_height;

        if self.snippet_selected < self.snippet_scroll {
            self.snippet_scroll = self.snippet_selected;
        } else if self.snippet_selected >= self.snippet_scroll + visible_height {
            self.snippet_scroll = self.snippet_selected - visible_height + 1;
        }

        let lines: Vec<Line> = self
            .snippet_entries
            .iter()
            .enumerate()
            .skip(self.snippet_scroll)
            .take(visible_height)
            .map(|(idx, entry)| {
                Self::build_snippet_line(entry, idx, self.snippet_selected, focused)
            })
            .collect();

        frame.render_widget(Paragraph::new(lines), area);

        if self.snippet_entries.len() > visible_height {
            self.draw_scrollbar(frame, area, self.snippet_entries.len(), self.snippet_scroll);
        }
    }

    pub fn build_snippet_line(
        entry: &SnippetEntry,
        idx: usize,
        selected: usize,
        focused: bool,
    ) -> Line<'static> {
        const NAME_WIDTH: usize = 16;

        match entry {
            SnippetEntry::Category(name) => Line::from(vec![Span::styled(
                format!("─ {} ──────────────────────────", name),
                styles::category_header(),
            )]),
            SnippetEntry::Item(snippet) => {
                let is_selected = idx == selected && focused;
                let name = format!("{:<width$}", snippet.name, width = NAME_WIDTH);

                if is_selected {
                    Line::from(vec![
                        Span::styled(name, styles::selected_bold()),
                        Span::styled(" ", styles::selected()),
                        Span::styled(snippet.description.to_string(), styles::selected()),
                        Span::styled("          ", styles::selected()),
                    ])
                } else {
                    Line::from(vec![
                        Span::styled(name, styles::focused()),
                        Span::styled(" ", styles::unfocused()),
                        Span::styled(snippet.description.to_string(), styles::unfocused()),
                    ])
                }
            }
        }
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
            if self.regex_error.is_some() {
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

    pub fn draw_replacement_section(
        &mut self,
        frame: &mut Frame,
        label_area: Rect,
        input_area: Rect,
    ) {
        let focused = self.input_focus == InputFocus::Replacement;

        let status: Option<(String, Style)> = if let Some(ref err) = self.substitution_error {
            Some((format!("error: {}", err), styles::status_error()))
        } else if !self.substitution_result.is_empty() {
            Some(("active".to_string(), styles::status_success()))
        } else {
            None
        };

        let label = build_label("Replacement", focused, status);
        frame.render_widget(Paragraph::new(label), label_area);

        let border_style = if focused {
            if self.substitution_error.is_some() {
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

        EditorView::new(&mut self.replacement_input)
            .theme(theme)
            .render(input_area, frame.buffer_mut());

        if focused {
            let cursor_col = self.replacement_input.cursor.col;
            let cursor_row = self.replacement_input.cursor.row;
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

            if rel_col < content.width as usize && rel_row < content.height as usize {
                frame.set_cursor_position((content.x + rel_col as u16, content.y + rel_row as u16));
            }
        }
    }

    pub fn draw_substitution_section(
        &mut self,
        frame: &mut Frame,
        label_area: Rect,
        content_area: Rect,
    ) {
        let label = build_label(
            "Substitution Result",
            false,
            Option::<(String, Style)>::None,
        );
        frame.render_widget(Paragraph::new(label), label_area);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(styles::border_unfocused())
            .padding(Padding::horizontal(1));

        let content = block.inner(content_area);
        self.substitution_view_height = content.height;
        frame.render_widget(block, content_area);

        if let Some(ref err) = self.substitution_error {
            let err_line = Line::from(vec![Span::styled(err.clone(), styles::status_error())]);
            frame.render_widget(Paragraph::new(vec![err_line]), content);
            return;
        }

        if self.substitution_result.is_empty() {
            let hint = Line::from(vec![Span::styled(
                "Enter a replacement pattern to see results",
                styles::unfocused(),
            )]);
            frame.render_widget(Paragraph::new(vec![hint]), content);
            return;
        }

        let result_lines = self.get_substitution_highlighted_text();
        let visible_height = content.height as usize;

        self.substitution_scroll_v = crate::ui::helper::calculate_viewport_scroll(
            0,
            self.substitution_scroll_v,
            visible_height,
            result_lines.lines.len(),
        );

        let viewport = crate::ui::helper::extract_viewport_text(
            result_lines,
            self.substitution_scroll_v,
            visible_height,
        );

        frame.render_widget(Paragraph::new(viewport), content);
    }

    fn get_substitution_highlighted_text(&self) -> ratatui::text::Text<'static> {
        let sample = self.get_sample_text();
        let result = &self.substitution_result;
        let Some(ref regex) = self.compiled_regex else {
            return ratatui::text::Text::from(result.clone());
        };

        let mut lines: Vec<Line> = Vec::new();
        let mut highlights: Vec<(usize, usize)> = Vec::new();

        let mut offset: isize = 0;

        if let Ok(captures_iter) = regex.captures_iter(&sample).collect::<Result<Vec<_>, _>>() {
            let replacement = self.get_replacement_input();
            for caps in &captures_iter {
                if let Some(m) = caps.get(0) {
                    let match_start = m.start();
                    let matched_text = m.as_str();

                    let mut expanded = String::new();
                    caps.expand(&replacement, &mut expanded);

                    let result_start = (match_start as isize + offset) as usize;
                    let result_end = result_start + expanded.len();

                    if expanded != matched_text {
                        highlights.push((result_start, result_end));
                    }

                    offset += expanded.len() as isize - matched_text.len() as isize;
                }
            }
        }

        if highlights.is_empty() {
            return ratatui::text::Text::from(result.clone());
        }

        let mut current_line = Line::from("");

        let mut all_boundaries: Vec<(usize, bool)> = Vec::new();
        for &(start, end) in &highlights {
            all_boundaries.push((start, true));
            all_boundaries.push((end, false));
        }
        all_boundaries.sort_by_key(|&(p, _)| p);

        let mut in_highlight = false;
        let mut boundary_idx = 0;

        for (char_byte_pos, ch) in result.char_indices() {
            while boundary_idx < all_boundaries.len()
                && all_boundaries[boundary_idx].0 <= char_byte_pos
            {
                in_highlight = all_boundaries[boundary_idx].1;
                boundary_idx += 1;
            }

            if ch == '\n' {
                lines.push(current_line);
                current_line = Line::from("");
            } else {
                let style = if in_highlight {
                    styles::substitution_new()
                } else {
                    Style::default()
                };
                current_line.push_span(Span::styled(ch.to_string(), style));
            }
        }
        lines.push(current_line);

        ratatui::text::Text::from(lines)
    }

    pub fn draw_help(&mut self, frame: &mut Frame, area: Rect) {
        let sep = Span::styled("  •  ", styles::separator());

        let tab_label = match self.right_panel_tab {
            RightPanelTab::QuickRef => "Quick Ref ",
            RightPanelTab::Explain => "Explain ",
            RightPanelTab::Snippets => "Snippets ",
        };

        let mut spans = vec![
            Self::help_key("Tab"),
            Self::help_desc(" Switch Focus"),
            sep.clone(),
            Self::help_key("Esc"),
            Self::help_desc(" Focus Regex"),
            sep.clone(),
            Self::help_key("Ctrl+C"),
            Self::help_desc(" Copy"),
            sep.clone(),
            Self::help_key("F1/F3"),
            Self::help_desc(" Panel Tab"),
            sep.clone(),
            Self::help_key("F2"),
            Self::help_desc(" Help"),
            sep.clone(),
            Self::help_key("Ctrl+Q"),
            Self::help_desc(" Exit"),
        ];

        if self.input_focus == InputFocus::RightPanel {
            spans.push(sep);
            spans.push(Span::styled(tab_label, styles::unfocused()));
            match self.right_panel_tab {
                RightPanelTab::QuickRef => {
                    spans.push(Self::help_key("↑↓"));
                    spans.push(Self::help_desc(" Nav"));
                    spans.push(Span::styled("  ", styles::separator()));
                    spans.push(Self::help_key("Enter"));
                    spans.push(Self::help_desc(" Insert"));
                }
                RightPanelTab::Explain => {
                    spans.push(Self::help_key("↑/↓/←/→"));
                    spans.push(Self::help_desc(" Scroll"));
                    spans.push(Span::styled("  ", styles::separator()));
                    spans.push(Self::help_key("Home"));
                    spans.push(Self::help_desc(" Reset H-Scroll"));
                }
                RightPanelTab::Snippets => {
                    spans.push(Self::help_key("↑/↓"));
                    spans.push(Self::help_desc(" Nav"));
                    spans.push(Span::styled("  ", styles::separator()));
                    spans.push(Self::help_key("Enter"));
                    spans.push(Self::help_desc(" Append"));
                    spans.push(Span::styled("  ", styles::separator()));
                    spans.push(Self::help_key("s"));
                    spans.push(Self::help_desc(" Load Sample"));
                }
            }
        }

        frame.render_widget(Paragraph::new(Line::from(spans)), area);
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
            x: area.x + area.width.saturating_sub(1),
            y: area.y,
            width: 1,
            height: area.height,
        };

        frame.render_stateful_widget(scrollbar, scrollbar_area, &mut state);
    }

    fn draw_help_modal_overlay(&self, frame: &mut ratatui::Frame, area: Rect) {
        let help_lines = vec![
            "Global Shortcuts",
            "  Ctrl+Q       Exit",
            "  F2           Toggle Help",
            "  F1           Next Panel Tab",
            "  F3           Prev Panel Tab",
            "  Tab          Cycle Focus (Regex > Replace > Sample > Panel)",
            "  Esc          Focus Regex",
            "  Ctrl+C       Copy from focused field",
            "",
            "Right Panel (Quick Ref tab)",
            "  ↑/↓/j/k      Navigate items",
            "  ←/→/h/l      Scroll horizontally",
            "  Enter        Insert selected into regex",
            "  PgUp/PgDn    Page scroll",
            "  Home         Scroll to start",
            "",
            "Right Panel (Snippets tab)",
            "  ↑/↓/j/k      Navigate snippets",
            "  Enter        Append snippet to regex",
            "  s            Load snippet's sample text",
            "  PgUp/PgDn    Page scroll",
            "",
            "Right Panel (Explain tab)",
            "  ↑/↓/j/k      Scroll explanation",
            "  PgUp/PgDn    Page scroll",
            "",
            "Regex / Replacement Panes (single line)",
            "  ←→                    Move cursor",
            "  Ctrl+A/E              Line head/end",
            "  Alt+F/B               Forward/Back word",
            "  Backspace/Delete      Delete char",
            "  Ctrl+K                Delete to line end",
            "  Ctrl+U                Undo",
            "  Ctrl+R                Redo",
            "  Ctrl+V                Paste",
            "",
            "Test String Pane (multi-line, same as above plus:)",
            "  Ctrl+N/P              Next/Previous line",
            "  Enter                 Insert newline",
            "",
            "Replacement supports $1, $2, ${name} for group substitution",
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
