use ratatui::style::{Color, Modifier, Style};

use crate::terminal::{ColorLevel, DisplayProfile};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub is_ascii: bool,
    pub normal: Style,
    pub muted: Style,
    pub accent: Style,
    pub selected: Style,
    pub success: Style,
    pub warning: Style,
    pub error: Style,
    pub stale: Style,
    pub border: Style,
    pub title: Style,
}

impl Theme {
    pub fn from_profile(profile: DisplayProfile) -> Self {
        match profile.color {
            ColorLevel::None => Self::without_color(profile.is_ascii()),
            ColorLevel::Ansi16 | ColorLevel::Indexed256 | ColorLevel::TrueColor => {
                Self::ansi(profile.is_ascii())
            }
        }
    }

    fn without_color(is_ascii: bool) -> Self {
        Self {
            is_ascii,
            normal: Style::default(),
            muted: Style::default().add_modifier(Modifier::DIM),
            accent: Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            selected: Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
            success: Style::default().add_modifier(Modifier::BOLD),
            warning: Style::default().add_modifier(Modifier::BOLD),
            error: Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            stale: Style::default().add_modifier(Modifier::DIM),
            border: Style::default().add_modifier(Modifier::DIM),
            title: Style::default().add_modifier(Modifier::BOLD),
        }
    }

    fn ansi(is_ascii: bool) -> Self {
        Self {
            is_ascii,
            normal: Style::default().fg(Color::Reset),
            muted: Style::default().fg(Color::DarkGray),
            accent: Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
            selected: Style::default()
                .fg(Color::White)
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
            success: Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
            warning: Style::default().fg(Color::Yellow),
            error: Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            stale: Style::default()
                .fg(Color::DarkGray)
                .add_modifier(Modifier::DIM),
            border: Style::default().fg(Color::DarkGray),
            title: Style::default()
                .fg(Color::Reset)
                .add_modifier(Modifier::BOLD),
        }
    }

    pub fn separator(self) -> &'static str {
        if self.is_ascii { " | " } else { " · " }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Glyphs {
    pub selected: &'static str,
    pub live: &'static str,
    pub separator: &'static str,
    pub border: ratatui::symbols::border::Set<'static>,
}

const ASCII_BORDER: ratatui::symbols::border::Set<'static> = ratatui::symbols::border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

impl Glyphs {
    pub fn from_profile(profile: DisplayProfile) -> Self {
        if profile.is_ascii() {
            Self {
                selected: "> ",
                live: "*",
                separator: " | ",
                border: ASCII_BORDER,
            }
        } else {
            Self {
                selected: "▌ ",
                live: "●",
                separator: " · ",
                border: ratatui::symbols::border::ROUNDED,
            }
        }
    }
}
