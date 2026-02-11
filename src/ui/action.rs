use {
    crate::{
        app::{App, InputFocus},
        ui::helper::{is_at_or_past_last_word_boundary, normalize_altgr_key},
    },
    crossterm::event::{self, KeyCode, KeyEvent, KeyModifiers},
    edtui::EditorEventHandler,
};

pub enum KeyAction {
    Quit,
    ToggleQuickRef,
    ShowHelp,
    CloseHelp,
    Copy,
    SwitchFocus,
    FocusRegex,
    QuickRefUp,
    QuickRefDown,
    QuickRefPageUp,
    QuickRefPageDown,
    QuickRefLeft,
    QuickRefRight,
    QuickRefHome,
    QuickRefInsert,
    SamplePageUp,
    SamplePageDown,
    PassToEditor(event::KeyEvent),
    None,
}

pub fn determine_action(app: &App, key: &event::KeyEvent) -> KeyAction {
    if app.show_help {
        return KeyAction::CloseHelp;
    }

    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('q') {
        return KeyAction::Quit;
    }

    if key.code == KeyCode::F(1) {
        return KeyAction::ToggleQuickRef;
    }

    if key.code == KeyCode::F(2) {
        return KeyAction::ShowHelp;
    }

    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return KeyAction::Copy;
    }

    if app.show_quick_ref && app.input_focus == InputFocus::QuickRef {
        return match key.code {
            KeyCode::Up | KeyCode::Char('k') => KeyAction::QuickRefUp,
            KeyCode::Down | KeyCode::Char('j') => KeyAction::QuickRefDown,
            KeyCode::PageUp => KeyAction::QuickRefPageUp,
            KeyCode::PageDown => KeyAction::QuickRefPageDown,
            KeyCode::Left | KeyCode::Char('h') => KeyAction::QuickRefLeft,
            KeyCode::Right | KeyCode::Char('l') => KeyAction::QuickRefRight,
            KeyCode::Home => KeyAction::QuickRefHome,
            KeyCode::Enter => KeyAction::QuickRefInsert,
            KeyCode::Esc | KeyCode::Tab | KeyCode::BackTab => KeyAction::FocusRegex,
            _ => KeyAction::None,
        };
    }

    if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
        return KeyAction::SwitchFocus;
    }

    if key.code == KeyCode::Esc {
        return KeyAction::FocusRegex;
    }

    if app.input_focus == InputFocus::Sample {
        match key.code {
            KeyCode::PageUp => return KeyAction::SamplePageUp,
            KeyCode::PageDown => return KeyAction::SamplePageDown,
            _ => {}
        }
    }

    if app.input_focus == InputFocus::Regex {
        match key.code {
            KeyCode::Enter => return KeyAction::None,
            KeyCode::Char('j') | KeyCode::Char('m')
                if key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                return KeyAction::None;
            }
            KeyCode::PageUp => {
                let home_key = event::KeyEvent::new(KeyCode::Home, KeyModifiers::empty());
                return KeyAction::PassToEditor(home_key);
            }
            KeyCode::PageDown => {
                let end_key = event::KeyEvent::new(KeyCode::End, KeyModifiers::empty());
                return KeyAction::PassToEditor(end_key);
            }
            _ => {}
        }
    }

    if key.modifiers.contains(KeyModifiers::CONTROL) {
        match key.code {
            KeyCode::Left => {
                let emacs_key = event::KeyEvent::new(KeyCode::Char('b'), KeyModifiers::ALT);
                return KeyAction::PassToEditor(emacs_key);
            }
            KeyCode::Right => {
                if app.input_focus == InputFocus::Regex {
                    let text = app.regex_input.lines.to_string();
                    let cursor_pos = app.regex_input.cursor.col;
                    if is_at_or_past_last_word_boundary(&text, cursor_pos) {
                        let end_key = event::KeyEvent::new(KeyCode::End, KeyModifiers::empty());
                        return KeyAction::PassToEditor(end_key);
                    }
                } else if app.input_focus == InputFocus::Sample {
                    let text = app.sample_text.lines.to_string();
                    let cursor_row = app.sample_text.cursor.row;
                    let cursor_col = app.sample_text.cursor.col;
                    let lines: Vec<&str> = text.lines().collect();
                    if cursor_row < lines.len()
                        && is_at_or_past_last_word_boundary(lines[cursor_row], cursor_col)
                    {
                        let end_key = event::KeyEvent::new(KeyCode::End, KeyModifiers::empty());
                        return KeyAction::PassToEditor(end_key);
                    }
                }
                let emacs_key = event::KeyEvent::new(KeyCode::Char('f'), KeyModifiers::ALT);
                return KeyAction::PassToEditor(emacs_key);
            }
            _ => {}
        }
    }

    KeyAction::PassToEditor(*key)
}

impl KeyAction {
    pub fn execute(&self, app: &mut App, event_handler: &mut EditorEventHandler) -> bool {
        match self {
            KeyAction::Quit => return true,
            KeyAction::ToggleQuickRef => app.toggle_quick_ref(),
            KeyAction::ShowHelp => app.toggle_help(),
            KeyAction::CloseHelp => app.show_help = false,
            KeyAction::SwitchFocus => {
                app.input_focus = match app.input_focus {
                    InputFocus::Regex => InputFocus::Sample,
                    InputFocus::Sample | InputFocus::QuickRef => InputFocus::Regex,
                }
            }

            KeyAction::FocusRegex => {
                if app.show_quick_ref && app.input_focus == InputFocus::QuickRef {
                    app.close_quick_ref();
                } else {
                    app.input_focus = InputFocus::Regex;
                }
            }

            KeyAction::QuickRefUp => app.quick_ref_up(),
            KeyAction::QuickRefDown => app.quick_ref_down(),
            KeyAction::QuickRefPageUp => app.quick_ref_page_up(),
            KeyAction::QuickRefPageDown => app.quick_ref_page_down(),
            KeyAction::QuickRefLeft => app.quick_ref_scroll_left(),
            KeyAction::QuickRefRight => app.quick_ref_scroll_right(),
            KeyAction::QuickRefHome => app.quick_ref_scroll_home(),
            KeyAction::QuickRefInsert => app.insert_selected_quick_ref(),
            KeyAction::SamplePageUp | KeyAction::SamplePageDown => {
                Self::handle_sample_page_navigation(app, matches!(self, KeyAction::SamplePageDown));
            }
            KeyAction::PassToEditor(key) => Self::handle_editor_input(app, *key, event_handler),
            KeyAction::Copy => app.copy_stuff().expect("Failed to copy"),
            KeyAction::None => {}
        }

        false
    }

    fn handle_sample_page_navigation(app: &mut App, page_down: bool) {
        let viewport_height = app.sample_view_height.max(1) as usize;
        let total_lines = app.sample_text.lines.len();
        let max_scroll = total_lines.saturating_sub(viewport_height);
        let current_scroll = app.sample_scroll_v as usize;
        let new_scroll = if page_down {
            (current_scroll + viewport_height).min(max_scroll)
        } else {
            current_scroll.saturating_sub(viewport_height)
        };

        app.sample_scroll_v = new_scroll as u16;

        let cursor_row = app.sample_text.cursor.row;

        if cursor_row < new_scroll {
            app.sample_text.cursor.row = new_scroll;
        } else if cursor_row >= new_scroll + viewport_height {
            app.sample_text.cursor.row = new_scroll + viewport_height.saturating_sub(1);
        }

        let max_cursor_row = total_lines.saturating_sub(1);
        app.sample_text.cursor.row = app.sample_text.cursor.row.min(max_cursor_row);
    }

    fn handle_editor_input(app: &mut App, key: KeyEvent, event_handler: &mut EditorEventHandler) {
        let normalized_key = normalize_altgr_key(&key);

        match app.input_focus {
            InputFocus::Regex => {
                let old_value = app.regex_input.lines.to_string();
                event_handler.on_key_event(normalized_key, &mut app.regex_input);
                if app.regex_input.lines.to_string() != old_value {
                    app.compile_regex();
                }
            }
            InputFocus::Sample => {
                let old_text = app.get_sample_text();
                event_handler.on_key_event(normalized_key, &mut app.sample_text);
                if app.get_sample_text() != old_text {
                    app.update_match_count();
                }
            }
            InputFocus::QuickRef => {}
        }
    }
}
