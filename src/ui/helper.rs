use {
    crate::colors::styles,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    ratatui::{
        style::Style,
        text::{Line, Span, Text},
    },
};

pub fn is_at_or_past_last_word_boundary(text: &str, cursor_pos: usize) -> bool {
    let mut chars = text.chars();

    if cursor_pos > 0 {
        chars.nth(cursor_pos - 1);
    }

    let remaining = chars.as_str();
    let cursor_char = remaining.chars().next();
    let start_alphanumeric = cursor_char.is_some_and(|c| c.is_ascii_alphanumeric());
    let start_punctuation = cursor_char.is_some_and(|c| c.is_ascii_punctuation());
    for (index, next_char) in remaining.char_indices().skip(1) {
        let next_alphanumeric = next_char.is_ascii_alphanumeric();
        let next_punctuation = next_char.is_ascii_punctuation();
        if next_alphanumeric && !start_alphanumeric
            || next_punctuation && !start_punctuation
            || !next_alphanumeric && !next_punctuation
        {
            return remaining.chars().skip(index).all(|c| c.is_whitespace());
        }
    }

    true
}

pub fn normalize_altgr_key(key: &KeyEvent) -> KeyEvent {
    if let KeyCode::Char(c) = key.code {
        let has_altgr_modifiers = key
            .modifiers
            .contains(KeyModifiers::CONTROL | KeyModifiers::ALT)
            || key.modifiers == KeyModifiers::ALT;

        if has_altgr_modifiers && !c.is_ascii_alphabetic() {
            let new_modifiers = key.modifiers & KeyModifiers::SHIFT;
            return KeyEvent::new_with_kind_and_state(key.code, new_modifiers, key.kind, key.state);
        }
    }

    *key
}

pub fn build_label(
    title: &str,
    focused: bool,
    status: Option<(impl Into<String>, Style)>,
) -> Line<'static> {
    let mut spans = if focused {
        vec![
            Span::styled("> ", styles::focus_indicator()),
            Span::styled(title.to_string(), styles::focused()),
        ]
    } else {
        vec![
            Span::styled("  ", styles::unfocused()),
            Span::styled(title.to_string(), styles::unfocused()),
        ]
    };

    if let Some((text, style)) = status {
        spans.push(Span::styled("  [", styles::status_bracket()));
        spans.push(Span::styled(text.into(), style));
        spans.push(Span::styled("]", styles::status_bracket()));
    }

    Line::from(spans)
}

pub fn calculate_viewport_scroll(
    cursor_position: usize,
    current_scroll: u16,
    visible_size: usize,
    total_size: usize,
) -> u16 {
    let mut scroll = current_scroll as usize;

    if cursor_position < scroll {
        scroll = cursor_position;
    } else if cursor_position >= scroll + visible_size {
        scroll = cursor_position.saturating_sub(visible_size - 1);
    }

    let max_scroll = total_size.saturating_sub(visible_size);
    scroll.min(max_scroll) as u16
}

pub fn extract_viewport_text(
    highlighted_text: Text<'static>,
    scroll_offset: u16,
    visible_height: usize,
) -> Text<'static> {
    if scroll_offset == 0 && highlighted_text.lines.len() <= visible_height {
        return highlighted_text;
    }

    let start = scroll_offset as usize;
    let end = start
        .saturating_add(visible_height)
        .min(highlighted_text.lines.len());

    Text::from(highlighted_text.lines[start..end].to_vec())
}
