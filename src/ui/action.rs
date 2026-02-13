use {
    crate::{
        app::{App, InputFocus, RightPanelTab},
        ui::helper::{is_at_or_past_last_word_boundary, normalize_altgr_key},
    },
    crossterm::event::{self, KeyCode, KeyEvent, KeyModifiers},
    edtui::EditorEventHandler,
};

pub enum KeyAction {
    Quit,
    ShowHelp,
    CloseHelp,
    Copy,
    SwitchFocusForward,
    SwitchFocusBack,
    FocusRegex,
    NextRightTab,
    PrevRightTab,
    QuickRefUp,
    QuickRefDown,
    QuickRefPageUp,
    QuickRefPageDown,
    QuickRefLeft,
    QuickRefRight,
    QuickRefHome,
    QuickRefInsert,
    ExplainUp,
    ExplainDown,
    ExplainPageUp,
    ExplainPageDown,
    ExplainLeft,
    ExplainRight,
    ExplainHome,
    SnippetUp,
    SnippetDown,
    SnippetPageUp,
    SnippetPageDown,
    SnippetInsert,
    SnippetLoadSample,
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

    if let KeyCode::F(item) = key.code {
        match item {
            1 => return KeyAction::NextRightTab,
            2 => return KeyAction::ShowHelp,
            3 => return KeyAction::PrevRightTab,
            _ => {}
        };
    }

    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return KeyAction::Copy;
    }

    if app.input_focus == InputFocus::RightPanel {
        return determine_right_panel_action(app, key);
    }

    if matches!(key.code, KeyCode::Tab) {
        return KeyAction::SwitchFocusForward;
    }

    if matches!(key.code, KeyCode::BackTab) {
        return KeyAction::SwitchFocusBack;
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

    if app.input_focus == InputFocus::Regex || app.input_focus == InputFocus::Replacement {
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
                let (text, cursor_pos) = match app.input_focus {
                    InputFocus::Regex => (
                        app.regex_input.lines.to_string(),
                        app.regex_input.cursor.col,
                    ),
                    InputFocus::Replacement => (
                        app.replacement_input.lines.to_string(),
                        app.replacement_input.cursor.col,
                    ),
                    InputFocus::Sample => {
                        let text = app.sample_text.lines.to_string();
                        let row = app.sample_text.cursor.row;
                        let col = app.sample_text.cursor.col;
                        let lines: Vec<&str> = text.lines().collect();
                        let line_text = if row < lines.len() {
                            lines[row].to_string()
                        } else {
                            String::new()
                        };
                        (line_text, col)
                    }
                    _ => (String::new(), 0),
                };

                if is_at_or_past_last_word_boundary(&text, cursor_pos) {
                    let end_key = event::KeyEvent::new(KeyCode::End, KeyModifiers::empty());
                    return KeyAction::PassToEditor(end_key);
                }

                let emacs_key = event::KeyEvent::new(KeyCode::Char('f'), KeyModifiers::ALT);
                return KeyAction::PassToEditor(emacs_key);
            }
            _ => {}
        }
    }

    KeyAction::PassToEditor(*key)
}

fn determine_right_panel_action(app: &App, key: &event::KeyEvent) -> KeyAction {
    match key.code {
        KeyCode::Esc => return KeyAction::FocusRegex,
        KeyCode::Tab => return KeyAction::SwitchFocusForward,
        KeyCode::BackTab => return KeyAction::SwitchFocusBack,
        _ => {}
    }

    match app.right_panel_tab {
        RightPanelTab::QuickRef => match key.code {
            KeyCode::Up | KeyCode::Char('k') => KeyAction::QuickRefUp,
            KeyCode::Down | KeyCode::Char('j') => KeyAction::QuickRefDown,
            KeyCode::PageUp => KeyAction::QuickRefPageUp,
            KeyCode::PageDown => KeyAction::QuickRefPageDown,
            KeyCode::Left | KeyCode::Char('h') => KeyAction::QuickRefLeft,
            KeyCode::Right | KeyCode::Char('l') => KeyAction::QuickRefRight,
            KeyCode::Home => KeyAction::QuickRefHome,
            KeyCode::Enter => KeyAction::QuickRefInsert,
            _ => KeyAction::None,
        },
        RightPanelTab::Explain => match key.code {
            KeyCode::Up | KeyCode::Char('k') => KeyAction::ExplainUp,
            KeyCode::Down | KeyCode::Char('j') => KeyAction::ExplainDown,
            KeyCode::PageUp => KeyAction::ExplainPageUp,
            KeyCode::PageDown => KeyAction::ExplainPageDown,
            KeyCode::Left | KeyCode::Char('h') => KeyAction::ExplainLeft,
            KeyCode::Right | KeyCode::Char('l') => KeyAction::ExplainRight,
            KeyCode::Home => KeyAction::ExplainHome,
            _ => KeyAction::None,
        },
        RightPanelTab::Snippets => match key.code {
            KeyCode::Up | KeyCode::Char('k') => KeyAction::SnippetUp,
            KeyCode::Down | KeyCode::Char('j') => KeyAction::SnippetDown,
            KeyCode::PageUp => KeyAction::SnippetPageUp,
            KeyCode::PageDown => KeyAction::SnippetPageDown,
            KeyCode::Enter => KeyAction::SnippetInsert,
            KeyCode::Char('s') => KeyAction::SnippetLoadSample,
            _ => KeyAction::None,
        },
    }
}

impl KeyAction {
    fn cycle_focus(focus: InputFocus, back: bool) -> InputFocus {
        // regex -> replacement -> sample -> right panel -> regex
        // back: regex -> right panel -> sample -> replacement -> regex
        match focus {
            InputFocus::Regex if back => InputFocus::RightPanel,
            InputFocus::RightPanel if back => InputFocus::Sample,
            InputFocus::Sample if back => InputFocus::Replacement,
            InputFocus::Replacement if back => InputFocus::Regex,
            InputFocus::Regex => InputFocus::Replacement,
            InputFocus::Replacement => InputFocus::Sample,
            InputFocus::Sample => InputFocus::RightPanel,
            InputFocus::RightPanel => InputFocus::Regex,
        }
    }

    pub fn execute(&self, app: &mut App, event_handler: &mut EditorEventHandler) -> bool {
        match self {
            KeyAction::Quit => return true,
            KeyAction::ShowHelp => app.toggle_help(),
            KeyAction::CloseHelp => app.show_help = false,
            KeyAction::SwitchFocusForward => {
                app.input_focus = Self::cycle_focus(app.input_focus, false);
            }
            KeyAction::SwitchFocusBack => {
                app.input_focus = Self::cycle_focus(app.input_focus, true);
            }
            KeyAction::FocusRegex => {
                app.input_focus = InputFocus::Regex;
            }
            KeyAction::NextRightTab => app.next_right_tab(),
            KeyAction::PrevRightTab => app.prev_right_tab(),
            KeyAction::Copy => app.copy_stuff().expect("Failed to copy"),
            KeyAction::QuickRefUp => app.quick_ref_up(),
            KeyAction::QuickRefDown => app.quick_ref_down(),
            KeyAction::QuickRefPageUp => app.quick_ref_page_up(),
            KeyAction::QuickRefPageDown => app.quick_ref_page_down(),
            KeyAction::QuickRefLeft => app.quick_ref_scroll_left(),
            KeyAction::QuickRefRight => app.quick_ref_scroll_right(),
            KeyAction::QuickRefHome => app.quick_ref_scroll_home(),
            KeyAction::QuickRefInsert => app.insert_selected_quick_ref(),
            KeyAction::ExplainUp => app.explain_scroll_up(),
            KeyAction::ExplainDown => app.explain_scroll_down(),
            KeyAction::ExplainPageUp => app.explain_page_up(),
            KeyAction::ExplainPageDown => app.explain_page_down(),
            KeyAction::ExplainLeft => app.explain_scroll_left(),
            KeyAction::ExplainRight => app.explain_scroll_right(),
            KeyAction::ExplainHome => app.explain_scroll_home(),
            KeyAction::SnippetUp => app.snippet_up(),
            KeyAction::SnippetDown => app.snippet_down(),
            KeyAction::SnippetPageUp => app.snippet_page_up(),
            KeyAction::SnippetPageDown => app.snippet_page_down(),
            KeyAction::SnippetInsert => app.insert_selected_snippet(),
            KeyAction::SnippetLoadSample => app.load_snippet_sample(),

            KeyAction::SamplePageUp | KeyAction::SamplePageDown => {
                Self::handle_sample_page_navigation(app, matches!(self, KeyAction::SamplePageDown));
            }

            KeyAction::PassToEditor(key) => Self::handle_editor_input(app, *key, event_handler),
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
            InputFocus::Replacement => {
                let old_value = app.replacement_input.lines.to_string();
                event_handler.on_key_event(normalized_key, &mut app.replacement_input);
                if app.replacement_input.lines.to_string() != old_value {
                    app.update_substitution();
                }
            }
            InputFocus::Sample => {
                let old_text = app.get_sample_text();
                event_handler.on_key_event(normalized_key, &mut app.sample_text);
                if app.get_sample_text() != old_text {
                    app.update_match_count();
                    app.update_substitution();
                }
            }
            InputFocus::RightPanel => {}
        }
    }
}
