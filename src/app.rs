use {
    crate::qref::{QuickRefEntry, get_flattened_entries},
    arboard::Clipboard,
    edtui::{EditorMode, EditorState, Lines, actions::InsertChar},
    fancy_regex::Regex,
    miette::IntoDiagnostic,
    ratatui::{
        style::Style,
        text::{Line, Span, Text},
    },
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum InputFocus {
    #[default]
    Regex,
    Sample,
    QuickRef,
}

pub struct App {
    pub input_focus: InputFocus,
    pub regex_input: EditorState,
    pub sample_text: EditorState,
    pub compiled_regex: Option<Regex>,
    pub regex_error: Option<String>,
    pub sample_scroll_v: u16,
    pub sample_scroll_h: u16,
    pub sample_view_height: u16,
    pub match_count: usize,
    pub show_quick_ref: bool,
    pub show_help: bool,
    pub quick_ref_selected: usize,
    pub quick_ref_scroll: usize,
    pub quick_ref_scroll_h: usize,
    pub quick_ref_view_height: usize,
    pub quick_ref_view_width: u16,
    pub quick_ref_entries: Vec<QuickRefEntry>,
}

impl App {
    pub fn new(input_string: String) -> Self {
        let mut regex_input = EditorState::default();
        let mut sample_text = EditorState::new(Lines::from(input_string.as_str()));
        let quick_ref_entries = get_flattened_entries();
        let quick_ref_selected = Self::find_next_item(&quick_ref_entries, 0).unwrap_or(0);

        regex_input.mode = EditorMode::Insert;
        sample_text.mode = EditorMode::Insert;

        Self {
            input_focus: InputFocus::default(),
            regex_input,
            sample_text,
            compiled_regex: None,
            regex_error: None,
            sample_scroll_v: 0,
            sample_scroll_h: 0,
            sample_view_height: 0,
            match_count: 0,
            show_quick_ref: false,
            show_help: false,
            quick_ref_selected,
            quick_ref_scroll: 0,
            quick_ref_scroll_h: 0,
            quick_ref_view_height: 0,
            quick_ref_view_width: 0,
            quick_ref_entries,
        }
    }

    pub fn get_sample_text(&self) -> String {
        self.sample_text.lines.to_string()
    }

    pub fn get_regex_input(&self) -> String {
        self.regex_input.lines.to_string()
    }

    pub fn compile_regex(&mut self) {
        self.compiled_regex = None;
        self.regex_error = None;
        self.match_count = 0;

        let regex_input = self.regex_input.lines.to_string();

        if regex_input.is_empty() {
            return;
        }

        match Regex::new(&regex_input) {
            Ok(regex) => {
                self.compiled_regex = Some(regex);
                self.update_match_count();
            }
            Err(e) => {
                self.regex_error = Some(e.to_string());
            }
        }
    }

    pub fn copy_sample(&mut self) -> miette::Result<()> {
        let mut cb = Clipboard::new().into_diagnostic()?;
        cb.set_text(self.get_sample_text()).into_diagnostic()
    }

    pub fn copy_regex(&mut self) -> miette::Result<()> {
        let mut cb = Clipboard::new().into_diagnostic()?;
        cb.set_text(self.get_regex_input()).into_diagnostic()
    }

    pub fn copy_stuff(&mut self) -> miette::Result<()> {
        match self.input_focus {
            InputFocus::Regex => self.copy_regex(),
            InputFocus::Sample => self.copy_sample(),
            _ => Ok(()),
        }
    }

    pub fn get_highlighted_text(&self) -> Text<'static> {
        let sample_text = self.get_sample_text();
        let Some(regex) = &self.compiled_regex else {
            return Text::from(sample_text);
        };

        let mut highlights: Vec<(usize, usize, Style)> = regex
            .captures_iter(&sample_text)
            .flatten()
            .flat_map(|capture| {
                capture
                    .iter()
                    .enumerate()
                    .filter_map(|(group, submatch)| {
                        submatch
                            .map(|m| (m.start(), m.end(), crate::colors::highlight_style(group)))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();

        highlights.push((0, sample_text.len(), Style::new()));
        highlights.sort_by_key(|(start, end, _)| (*end - *start, *start));

        let mut boundaries: Vec<usize> = highlights.iter().flat_map(|(s, e, _)| [*s, *e]).collect();
        boundaries.sort();
        boundaries.dedup();

        let mut lines: Vec<Line> = Vec::new();
        let mut current_line = Line::from("");

        for window in boundaries.windows(2) {
            let [start, end] = [window[0], window[1]];

            let Some((_, _, style)) = highlights.iter().find(|(s, e, _)| *s <= start && *e >= end)
            else {
                continue;
            };

            let fragment = &sample_text[start..end];
            for (idx, part) in fragment.split('\n').enumerate() {
                if idx > 0 {
                    lines.push(current_line);
                    current_line = Line::from("");
                }
                if !part.is_empty() {
                    current_line.push_span(Span::styled(part.to_string(), *style));
                }
            }
        }

        lines.push(current_line);
        Text::from(lines)
    }

    pub fn toggle_quick_ref(&mut self) {
        self.show_quick_ref = !self.show_quick_ref;
        self.input_focus = if self.show_quick_ref {
            InputFocus::QuickRef
        } else {
            InputFocus::Regex
        };
    }

    pub fn close_quick_ref(&mut self) {
        self.show_quick_ref = false;
        self.input_focus = InputFocus::Regex;
    }

    pub fn update_match_count(&mut self) {
        if let Some(ref regex) = self.compiled_regex {
            let sample_text = self.get_sample_text();
            self.match_count = regex.captures_iter(&sample_text).flatten().count();
        }
    }

    pub fn toggle_help(&mut self) {
        self.show_help = !self.show_help;
    }

    pub fn quick_ref_up(&mut self) {
        if let Some(prev) = Self::find_prev_item(&self.quick_ref_entries, self.quick_ref_selected) {
            self.quick_ref_selected = prev;
        }
    }

    pub fn quick_ref_down(&mut self) {
        if let Some(next) = Self::find_next_item(&self.quick_ref_entries, self.quick_ref_selected) {
            self.quick_ref_selected = next;
        }
    }

    pub fn quick_ref_page_up(&mut self) {
        let target = self
            .quick_ref_selected
            .saturating_sub(self.quick_ref_view_height.max(1));
        self.quick_ref_selected = Self::find_nearest_item(&self.quick_ref_entries, target)
            .unwrap_or(self.quick_ref_selected);
    }

    pub fn quick_ref_page_down(&mut self) {
        let target = (self.quick_ref_selected + self.quick_ref_view_height.max(1))
            .min(self.quick_ref_entries.len().saturating_sub(1));
        self.quick_ref_selected = Self::find_nearest_item_reverse(&self.quick_ref_entries, target)
            .unwrap_or(self.quick_ref_selected);
    }

    pub fn insert_selected_quick_ref(&mut self) {
        if let Some(QuickRefEntry::Item(item)) = self.quick_ref_entries.get(self.quick_ref_selected)
        {
            for ch in item.insert.chars() {
                self.regex_input.execute(InsertChar(ch));
            }
            self.compile_regex();
        }
    }

    pub fn quick_ref_scroll_left(&mut self) {
        self.quick_ref_scroll_h = self.quick_ref_scroll_h.saturating_sub(4);
    }

    pub fn quick_ref_scroll_right(&mut self) {
        self.quick_ref_scroll_h = self.quick_ref_scroll_h.saturating_add(4);
    }

    pub fn quick_ref_scroll_home(&mut self) {
        self.quick_ref_scroll_h = 0;
    }

    fn is_selectable(entries: &[QuickRefEntry], idx: usize) -> bool {
        matches!(entries.get(idx), Some(QuickRefEntry::Item(_)))
    }

    fn find_next_item(entries: &[QuickRefEntry], from: usize) -> Option<usize> {
        ((from + 1)..entries.len()).find(|&i| Self::is_selectable(entries, i))
    }

    fn find_prev_item(entries: &[QuickRefEntry], from: usize) -> Option<usize> {
        (0..from).rev().find(|&i| Self::is_selectable(entries, i))
    }

    fn find_nearest_item(entries: &[QuickRefEntry], from: usize) -> Option<usize> {
        (from..entries.len()).find(|&i| Self::is_selectable(entries, i))
    }

    fn find_nearest_item_reverse(entries: &[QuickRefEntry], from: usize) -> Option<usize> {
        (0..=from).rev().find(|&i| Self::is_selectable(entries, i))
    }
}
