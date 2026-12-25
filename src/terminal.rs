use std::env;
use std::io::{self, IsTerminal};

use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::execute;
use ratatui::{DefaultTerminal, try_init};

use crate::config::{ColorMode, UiConfig, UnicodeMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorLevel {
    None,
    Ansi16,
    Indexed256,
    TrueColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterSet {
    Ascii,
    Unicode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayProfile {
    pub color: ColorLevel,
    pub characters: CharacterSet,
}

impl DisplayProfile {
    pub fn detect(ui: &UiConfig) -> Self {
        self::detect_with(ui, |key| env::var(key).ok())
    }

    pub fn is_ascii(self) -> bool {
        self.characters == CharacterSet::Ascii
    }
}

fn detect_with(ui: &UiConfig, env_value: impl Fn(&str) -> Option<String>) -> DisplayProfile {
    let detected_color = if env_value("COLORTERM").is_some_and(|v| {
        let v = v.to_ascii_lowercase();
        v == "truecolor" || v == "24bit"
    }) {
        ColorLevel::TrueColor
    } else if env_value("TERM").is_some_and(|v| v.to_ascii_lowercase().contains("256color")) {
        ColorLevel::Indexed256
    } else {
        ColorLevel::Ansi16
    };

    let color = match ui.color {
        ColorMode::Never => ColorLevel::None,
        ColorMode::Always => detected_color,
        ColorMode::Auto if env_value("NO_COLOR").is_some() => ColorLevel::None,
        ColorMode::Auto => detected_color,
    };

    let has_utf8_hint = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().any(|key| {
        env_value(key).is_some_and(|v| {
            let v = v.to_ascii_lowercase();
            v.contains("utf-8") || v.contains("utf8")
        })
    }) || env_value("WT_SESSION").is_some();

    let characters = match ui.unicode {
        UnicodeMode::Never => CharacterSet::Ascii,
        UnicodeMode::Always => CharacterSet::Unicode,
        UnicodeMode::Auto if has_utf8_hint => CharacterSet::Unicode,
        UnicodeMode::Auto => CharacterSet::Ascii,
    };

    DisplayProfile { color, characters }
}

/// Checks that must pass before raw mode or the alternate screen is entered.
pub fn require_interactive() -> Result<(), &'static str> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("opsis needs an interactive terminal on both input and output");
    }
    if env::var("TERM").is_ok_and(|term| term.eq_ignore_ascii_case("dumb")) {
        return Err("TERM=dumb does not support the interactive Opsis interface");
    }
    Ok(())
}

/// Owns terminal state and always restores it when dropped.
pub struct TerminalSession {
    terminal: DefaultTerminal,
}

impl TerminalSession {
    pub fn enter() -> io::Result<Self> {
        let terminal = try_init()?;
        if let Err(error) = execute!(io::stdout(), EnableMouseCapture) {
            ratatui::restore();
            return Err(error);
        }
        Ok(Self { terminal })
    }

    pub fn terminal_mut(&mut self) -> &mut DefaultTerminal {
        &mut self.terminal
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        ratatui::restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(color: ColorMode, unicode: UnicodeMode, env: &[(&str, &str)]) -> DisplayProfile {
        detect_with(
            &UiConfig {
                color,
                unicode,
                ..UiConfig::default()
            },
            |key| {
                env.iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, value)| (*value).to_owned())
            },
        )
    }

    #[test]
    fn auto_color_honors_terminal_capabilities_and_no_color() {
        assert_eq!(
            profile(
                ColorMode::Auto,
                UnicodeMode::Auto,
                &[("COLORTERM", "truecolor")]
            )
            .color,
            ColorLevel::TrueColor
        );
        assert_eq!(
            profile(
                ColorMode::Auto,
                UnicodeMode::Auto,
                &[("TERM", "xterm-256color"), ("NO_COLOR", "1")]
            )
            .color,
            ColorLevel::None
        );
        assert_eq!(
            profile(ColorMode::Always, UnicodeMode::Auto, &[("NO_COLOR", "1")]).color,
            ColorLevel::Ansi16
        );
    }

    #[test]
    fn unknown_locale_is_ascii_but_explicit_modes_win() {
        assert_eq!(
            profile(ColorMode::Auto, UnicodeMode::Auto, &[]).characters,
            CharacterSet::Ascii
        );
        assert_eq!(
            profile(ColorMode::Auto, UnicodeMode::Auto, &[("WT_SESSION", "1")]).characters,
            CharacterSet::Unicode
        );
        assert_eq!(
            profile(
                ColorMode::Auto,
                UnicodeMode::Never,
                &[("LANG", "en_US.UTF-8")]
            )
            .characters,
            CharacterSet::Ascii
        );
    }
}
