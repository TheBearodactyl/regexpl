use {
    crate::{
        explain::{ExplainLine, explain_regex},
        qref::{QuickRefEntry, get_flattened_entries},
        snippets::{SnippetEntry, get_flattened_snippets},
    },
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
    Replacement,
    Sample,
    RightPanel,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum RightPanelTab {
    #[default]
    QuickRef,
    Explain,
    Snippets,
}

impl RightPanelTab {
    pub fn next(self) -> Self {
        match self {
            Self::QuickRef => Self::Explain,
            Self::Explain => Self::Snippets,
            Self::Snippets => Self::QuickRef,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::QuickRef => Self::Snippets,
            Self::Explain => Self::QuickRef,
            Self::Snippets => Self::Explain,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::QuickRef => 0,
            Self::Explain => 1,
            Self::Snippets => 2,
        }
    }
}

pub struct App {
    pub input_focus: InputFocus,
    pub regex_input: EditorState,
    pub replacement_input: EditorState,
    pub sample_text: EditorState,
    pub compiled_regex: Option<Regex>,
    pub regex_error: Option<String>,
    pub sample_scroll_v: u16,
    pub sample_scroll_h: u16,
    pub sample_view_height: u16,
    pub match_count: usize,
    pub show_help: bool,
    pub right_panel_tab: RightPanelTab,
    pub quick_ref_selected: usize,
    pub quick_ref_scroll: usize,
    pub quick_ref_scroll_h: usize,
    pub quick_ref_view_height: usize,
    pub quick_ref_view_width: u16,
    pub quick_ref_entries: Vec<QuickRefEntry>,
    pub explain_lines: Vec<ExplainLine>,
    pub explain_scroll: usize,
    pub explain_scroll_h: usize,
    pub explain_view_height: usize,
    pub explain_error: Option<String>,
    pub snippet_entries: Vec<SnippetEntry>,
    pub snippet_selected: usize,
    pub snippet_scroll: usize,
    pub snippet_view_height: usize,
    pub substitution_result: String,
    pub substitution_error: Option<String>,
    pub substitution_scroll_v: u16,
    pub substitution_view_height: u16,
}

impl App {
    pub fn new(input_string: String) -> Self {
        let mut regex_input = EditorState::default();
        let mut replacement_input = EditorState::default();
        let mut sample_text = EditorState::new(Lines::from(input_string.as_str()));
        let quick_ref_entries = get_flattened_entries();
        let quick_ref_selected = Self::find_next_item(&quick_ref_entries, 0).unwrap_or(0);
        let snippet_entries = get_flattened_snippets();
        let snippet_selected = Self::find_next_snippet(&snippet_entries, 0).unwrap_or(0);

        regex_input.mode = EditorMode::Insert;
        replacement_input.mode = EditorMode::Insert;
        sample_text.mode = EditorMode::Insert;

        Self {
            input_focus: InputFocus::default(),
            regex_input,
            replacement_input,
            sample_text,
            compiled_regex: None,
            regex_error: None,
            sample_scroll_v: 0,
            sample_scroll_h: 0,
            sample_view_height: 0,
            match_count: 0,
            show_help: false,
            right_panel_tab: RightPanelTab::default(),
            quick_ref_selected,
            quick_ref_scroll: 0,
            quick_ref_scroll_h: 0,
            quick_ref_view_height: 0,
            quick_ref_view_width: 0,
            quick_ref_entries,
            explain_lines: Vec::new(),
            explain_scroll: 0,
            explain_scroll_h: 0,

            explain_view_height: 0,
            explain_error: None,
            snippet_entries,
            snippet_selected,
            snippet_scroll: 0,
            snippet_view_height: 0,
            substitution_result: String::new(),
            substitution_error: None,
            substitution_scroll_v: 0,
            substitution_view_height: 0,
        }
    }

    pub fn get_sample_text(&self) -> String {
        self.sample_text.lines.to_string()
    }

    pub fn get_regex_input(&self) -> String {
        self.regex_input.lines.to_string()
    }

    pub fn get_replacement_input(&self) -> String {
        self.replacement_input.lines.to_string()
    }

    pub fn compile_regex(&mut self) {
        self.compiled_regex = None;
        self.regex_error = None;
        self.match_count = 0;

        let regex_input = self.regex_input.lines.to_string();

        if regex_input.is_empty() {
            self.explain_lines.clear();
            self.explain_error = None;
            self.substitution_result.clear();
            self.substitution_error = None;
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

        self.update_explanation();
        self.update_substitution();
    }

    pub fn update_explanation(&mut self) {
        let regex_input = self.regex_input.lines.to_string();
        if regex_input.is_empty() {
            self.explain_lines.clear();
            self.explain_error = None;
            return;
        }

        match explain_regex(&regex_input) {
            Ok(lines) => {
                self.explain_lines = lines;
                self.explain_error = None;
            }
            Err(e) => {
                self.explain_lines.clear();
                self.explain_error = Some(e);
            }
        }

        let max = self
            .explain_lines
            .len()
            .saturating_sub(self.explain_view_height.max(1));

        self.explain_scroll = self.explain_scroll.min(max);
        self.explain_scroll_h = 0;
    }

    pub fn update_substitution(&mut self) {
        self.substitution_result.clear();
        self.substitution_error = None;

        let replacement = self.get_replacement_input();
        if replacement.is_empty() {
            return;
        }

        let Some(ref regex) = self.compiled_regex else {
            return;
        };

        let sample_text = self.get_sample_text();
        self.substitution_result = regex
            .replace_all(&sample_text, replacement.as_str())
            .to_string();
    }

    pub fn next_right_tab(&mut self) {
        self.right_panel_tab = self.right_panel_tab.next();
    }

    pub fn prev_right_tab(&mut self) {
        self.right_panel_tab = self.right_panel_tab.prev();
    }

    pub fn explain_scroll_up(&mut self) {
        self.explain_scroll = self.explain_scroll.saturating_sub(1);
    }

    pub fn explain_scroll_down(&mut self) {
        let max = self
            .explain_lines
            .len()
            .saturating_sub(self.explain_view_height.max(1));
        self.explain_scroll = (self.explain_scroll + 1).min(max);
    }

    pub fn explain_page_up(&mut self) {
        self.explain_scroll = self
            .explain_scroll
            .saturating_sub(self.explain_view_height.max(1));
    }

    pub fn explain_page_down(&mut self) {
        let max = self
            .explain_lines
            .len()
            .saturating_sub(self.explain_view_height.max(1));
        self.explain_scroll = (self.explain_scroll + self.explain_view_height.max(1)).min(max);
    }

    pub fn copy_sample(&mut self) -> miette::Result<()> {
        let mut cb = Clipboard::new().into_diagnostic()?;
        cb.set_text(self.get_sample_text()).into_diagnostic()
    }

    pub fn copy_regex(&mut self) -> miette::Result<()> {
        let mut cb = Clipboard::new().into_diagnostic()?;
        cb.set_text(self.get_regex_input()).into_diagnostic()
    }

    pub fn copy_replacement(&mut self) -> miette::Result<()> {
        let mut cb = Clipboard::new().into_diagnostic()?;
        cb.set_text(self.get_replacement_input()).into_diagnostic()
    }

    #[allow(dead_code, reason = "will use later")]
    pub fn copy_substitution_result(&mut self) -> miette::Result<()> {
        let mut cb = Clipboard::new().into_diagnostic()?;
        cb.set_text(self.substitution_result.clone())
            .into_diagnostic()
    }

    pub fn copy_stuff(&mut self) -> miette::Result<()> {
        match self.input_focus {
            InputFocus::Regex => self.copy_regex(),
            InputFocus::Replacement => self.copy_replacement(),
            InputFocus::Sample => self.copy_sample(),
            InputFocus::RightPanel => Ok(()),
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

    pub fn update_match_count(&mut self) {
        if let Some(ref regex) = self.compiled_regex {
            let sample_text = self.get_sample_text();
            self.match_count = regex.captures_iter(&sample_text).flatten().count();
        }
    }

    pub fn explain_scroll_left(&mut self) {
        self.explain_scroll_h = self.explain_scroll_h.saturating_sub(4);
    }

    pub fn explain_scroll_right(&mut self) {
        self.explain_scroll_h = self.explain_scroll_h.saturating_add(4);
    }

    pub fn explain_scroll_home(&mut self) {
        self.explain_scroll_h = 0;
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

    pub fn snippet_up(&mut self) {
        if let Some(prev) = Self::find_prev_snippet(&self.snippet_entries, self.snippet_selected) {
            self.snippet_selected = prev;
        }
    }

    pub fn snippet_down(&mut self) {
        if let Some(next) = Self::find_next_snippet(&self.snippet_entries, self.snippet_selected) {
            self.snippet_selected = next;
        }
    }

    pub fn snippet_page_up(&mut self) {
        let target = self
            .snippet_selected
            .saturating_sub(self.snippet_view_height.max(1));
        self.snippet_selected = Self::find_nearest_snippet(&self.snippet_entries, target)
            .unwrap_or(self.snippet_selected);
    }

    pub fn snippet_page_down(&mut self) {
        let target = (self.snippet_selected + self.snippet_view_height.max(1))
            .min(self.snippet_entries.len().saturating_sub(1));
        self.snippet_selected = Self::find_nearest_snippet_reverse(&self.snippet_entries, target)
            .unwrap_or(self.snippet_selected);
    }

    pub fn insert_selected_snippet(&mut self) {
        if let Some(SnippetEntry::Item(snippet)) = self.snippet_entries.get(self.snippet_selected) {
            for ch in snippet.pattern.chars() {
                self.regex_input.execute(InsertChar(ch));
            }
            self.compile_regex();
        }
    }

    pub fn load_snippet_sample(&mut self) {
        if let Some(SnippetEntry::Item(snippet)) = self.snippet_entries.get(self.snippet_selected) {
            self.sample_text = EditorState::new(Lines::from(snippet.sample));
            self.sample_text.mode = EditorMode::Insert;
            self.sample_scroll_v = 0;
            self.sample_scroll_h = 0;
            self.update_match_count();
            self.update_substitution();
        }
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

    fn is_snippet_selectable(entries: &[SnippetEntry], idx: usize) -> bool {
        matches!(entries.get(idx), Some(SnippetEntry::Item(_)))
    }

    fn find_next_snippet(entries: &[SnippetEntry], from: usize) -> Option<usize> {
        ((from + 1)..entries.len()).find(|&i| Self::is_snippet_selectable(entries, i))
    }

    fn find_prev_snippet(entries: &[SnippetEntry], from: usize) -> Option<usize> {
        (0..from)
            .rev()
            .find(|&i| Self::is_snippet_selectable(entries, i))
    }

    fn find_nearest_snippet(entries: &[SnippetEntry], from: usize) -> Option<usize> {
        (from..entries.len()).find(|&i| Self::is_snippet_selectable(entries, i))
    }

    fn find_nearest_snippet_reverse(entries: &[SnippetEntry], from: usize) -> Option<usize> {
        (0..=from)
            .rev()
            .find(|&i| Self::is_snippet_selectable(entries, i))
    }
}
