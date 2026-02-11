use ratatui::style::{Color, Modifier, Style};

pub const ACCENT: Color = Color::Cyan;
pub const SUCCESS: Color = Color::Green;
pub const ERROR: Color = Color::Red;
pub const WARNING: Color = Color::Yellow;
pub const BG_DARK: Color = Color::Black;
pub const FG_PRIMARY: Color = Color::Reset;
pub const FG_MUTED: Color = Color::DarkGray;
pub const FG_LIGHT: Color = Color::Gray;

pub const HIGHLIGHT_COLORS: &[Color] = &[
    Color::LightBlue,
    Color::LightGreen,
    Color::LightRed,
    Color::LightYellow,
    Color::Blue,
    Color::Green,
    Color::Red,
    Color::Yellow,
    Color::Magenta,
];

pub const fn highlight_fg(color: Color) -> Color {
    match color {
        Color::Red | Color::Magenta | Color::Blue => Color::White,
        _ => Color::Black,
    }
}

pub fn highlight_style(group: usize) -> Style {
    let bg = HIGHLIGHT_COLORS[group % HIGHLIGHT_COLORS.len()];
    Style::new().bg(bg).fg(highlight_fg(bg))
}

pub mod styles {
    use super::*;

    pub fn focused() -> Style {
        Style::new().fg(FG_PRIMARY).bold()
    }

    pub fn unfocused() -> Style {
        Style::new().fg(FG_MUTED)
    }

    pub fn focus_indicator() -> Style {
        Style::new().fg(FG_PRIMARY)
    }

    pub fn separator() -> Style {
        Style::new().fg(FG_MUTED)
    }

    pub fn status_bracket() -> Style {
        Style::new().fg(FG_MUTED)
    }

    pub fn status_success() -> Style {
        Style::new().fg(SUCCESS)
    }

    pub fn status_error() -> Style {
        Style::new().fg(ERROR)
    }

    pub fn status_warning() -> Style {
        Style::new().fg(WARNING)
    }

    pub fn category_header() -> Style {
        Style::new()
            .fg(ACCENT)
            .bold()
            .add_modifier(Modifier::UNDERLINED)
    }

    pub fn selected() -> Style {
        Style::new().fg(BG_DARK).bg(ACCENT)
    }

    pub fn selected_bold() -> Style {
        selected().bold()
    }

    pub fn border_focused() -> Style {
        Style::new().fg(ACCENT)
    }

    pub fn border_error() -> Style {
        Style::new().fg(ERROR)
    }

    pub fn border_unfocused() -> Style {
        Style::new().fg(FG_MUTED)
    }

    pub fn modal_desc() -> Style {
        Style::new().fg(FG_LIGHT)
    }

    pub fn tab_active() -> Style {
        Style::new().fg(ACCENT).bold()
    }

    pub fn tab_inactive() -> Style {
        Style::new().fg(FG_MUTED)
    }

    pub fn substitution_new() -> Style {
        Style::new().fg(SUCCESS)
    }
}
