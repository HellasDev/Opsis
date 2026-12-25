use std::iter::Peekable;
use std::str::Chars;
use std::time::Duration;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{
    Block, Cell, Padding, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap,
};

use crate::app::state::DataState;
use crate::core::{ErrorKind, Support};

use super::theme::{Glyphs, Theme};

pub enum Availability<'a, T> {
    Loading,
    Unsupported,
    RequiresPrivilege,
    Error(&'a str),
    Value(&'a T, Option<&'a str>),
}

pub fn availability<'a, T>(data: &'a DataState<T>, support: Support) -> Availability<'a, T> {
    if let Some(value) = data.value.as_ref() {
        return Availability::Value(value, data.error.as_ref().map(|e| e.message.as_str()));
    }
    let attempted = data.last_attempt_at.is_some();
    if data
        .error
        .as_ref()
        .is_some_and(|error| error.kind == ErrorKind::PermissionDenied)
    {
        return Availability::RequiresPrivilege;
    }
    if attempted && support == Support::Unavailable {
        Availability::Unsupported
    } else if attempted && support == Support::RequiresPrivilege {
        Availability::RequiresPrivilege
    } else if let Some(error) = &data.error {
        Availability::Error(error.message.as_str())
    } else {
        Availability::Loading
    }
}

pub fn state_panel(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<String>,
    availability: Availability<'_, impl Sized>,
    theme: Theme,
    glyphs: Glyphs,
) {
    let title = title.into();
    let (label, message, style) = match availability {
        Availability::Loading => (
            "LOADING",
            "Collecting the first sample...".to_owned(),
            theme.muted,
        ),
        Availability::Unsupported => (
            "UNSUPPORTED",
            "This data source is not supported on this host yet.".to_owned(),
            theme.muted,
        ),
        Availability::RequiresPrivilege => (
            "PRIVILEGE",
            "Additional privileges are required to read this data.".to_owned(),
            theme.warning,
        ),
        Availability::Error(message) => ("ERROR", message.to_owned(), theme.error),
        Availability::Value(_, error) => (
            "STALE",
            error.unwrap_or("The current view has no rows.").to_owned(),
            theme.stale,
        ),
    };
    let text = vec![
        Line::styled(label, style.add_modifier(ratatui::style::Modifier::BOLD)),
        Line::raw(""),
        Line::styled(message, style),
    ];
    let block = Block::bordered()
        .border_set(glyphs.border)
        .border_style(theme.border)
        .title(Line::styled(format!(" {title} "), theme.title))
        .padding(Padding::new(2, 2, 1, 0));
    frame.render_widget(
        Paragraph::new(text)
            .block(block)
            .wrap(Wrap { trim: true })
            .style(theme.normal),
        area,
    );
}

pub fn message_panel(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<String>,
    label: &str,
    message: &str,
    style: Style,
    chrome: (Theme, Glyphs),
) {
    let (theme, glyphs) = chrome;
    let title = title.into();
    let text = vec![
        Line::styled(
            label.to_owned(),
            style.add_modifier(ratatui::style::Modifier::BOLD),
        ),
        Line::raw(""),
        Line::styled(message.to_owned(), style),
    ];
    let block = Block::bordered()
        .border_set(glyphs.border)
        .border_style(theme.border)
        .title(Line::styled(format!(" {title} "), theme.title))
        .padding(Padding::new(2, 2, 1, 0));
    frame.render_widget(
        Paragraph::new(text)
            .block(block)
            .wrap(Wrap { trim: true })
            .style(theme.normal),
        area,
    );
}

pub fn panel_block(title: impl Into<String>, theme: Theme, glyphs: Glyphs) -> Block<'static> {
    Block::bordered()
        .border_set(glyphs.border)
        .border_style(theme.border)
        .title(Line::styled(format!(" {} ", title.into()), theme.title))
}

pub fn table_panel_block(title: impl Into<String>, theme: Theme, glyphs: Glyphs) -> Block<'static> {
    panel_block(title, theme, glyphs).padding(Padding::new(2, 2, 1, 0))
}

pub fn table_content_width(area: Rect) -> usize {
    area.width.saturating_sub(6) as usize
}

pub fn table_row_capacity(area: Rect) -> usize {
    area.height.saturating_sub(4).max(1) as usize
}

/// Draw a vertical scrollbar in the right table padding. The track aligns with
/// data rows only: it never overlays the header, outer border or cell content.
pub fn table_scrollbar(
    frame: &mut Frame,
    area: Rect,
    total: usize,
    position: usize,
    viewport: usize,
    theme: Theme,
) {
    if total <= viewport || area.width < 8 || area.height < 5 {
        return;
    }
    let track = Rect::new(
        area.x + area.width.saturating_sub(2),
        area.y.saturating_add(3),
        1,
        area.height.saturating_sub(4),
    );
    render_vertical_scrollbar(frame, track, total, position, viewport, theme);
}

pub fn render_vertical_scrollbar(
    frame: &mut Frame,
    area: Rect,
    content_length: usize,
    position: usize,
    viewport_length: usize,
    theme: Theme,
) {
    if area.width == 0
        || area.height == 0
        || content_length == 0
        || content_length <= viewport_length
    {
        return;
    }
    let mut state = ScrollbarState::new(content_length)
        .position(position.min(content_length - 1))
        .viewport_content_length(viewport_length.max(1));
    let unicode = !theme.is_ascii;
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .thumb_symbol(if unicode { "█" } else { "#" })
        .track_symbol(Some(if unicode { "│" } else { "|" }))
        .begin_symbol(None)
        .end_symbol(None)
        .style(theme.border)
        .thumb_style(theme.accent);
    frame.render_stateful_widget(scrollbar, area, &mut state);
}

pub fn right_cell(text: impl Into<String>) -> Cell<'static> {
    Cell::from(Line::raw(text.into()).alignment(Alignment::Right))
}

pub fn banner_line(text: &str, style: Style) -> Line<'static> {
    Line::styled(text.to_owned(), style)
}

pub fn sort_header(label: &str, active: bool, descending: bool, ascii: bool) -> String {
    if !active {
        return label.to_owned();
    }
    let arrow = match (ascii, descending) {
        (true, true) => " v",
        (true, false) => " ^",
        (false, true) => " ▼",
        (false, false) => " ▲",
    };
    format!("{label}{arrow}")
}

/// Produce terminal-safe display text with a bounded cell width.
pub fn sanitize_for_cell(text: &str, max_width: usize, ascii: bool) -> String {
    if max_width == 0 {
        return String::new();
    }
    let mut chars = text.chars().peekable();
    let mut out = String::new();
    let mut width = 0usize;
    let mut truncated = false;

    while let Some(mut ch) = chars.next() {
        if ch == '\u{1b}' {
            // Drop ECMA-48 control strings. A lone ESC disappears while the
            // following visible character stays.
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    skip_csi(&mut chars);
                }
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    chars.next();
                    skip_control_string(&mut chars);
                }
                _ => {}
            }
            continue;
        }
        if ch == '\u{9b}' {
            skip_csi(&mut chars);
            continue;
        }
        if matches!(ch, '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}') {
            skip_control_string(&mut chars);
            continue;
        }

        if matches!(ch, '\n' | '\r' | '\t') {
            ch = ' ';
        } else if ascii && ch == '·' {
            ch = '|';
        } else if ascii && ch == '—' {
            ch = '-';
        } else if ch.is_control() || is_directional_control(ch) || (ascii && !ch.is_ascii()) {
            ch = '?';
        }

        let cell_width = if ch.is_ascii() {
            1
        } else {
            UnicodeWidthChar::width(ch).unwrap_or(1)
        };
        if cell_width == 0 {
            if !out.is_empty() && width <= max_width {
                out.push(ch);
            }
            continue;
        }
        if width + cell_width > max_width {
            truncated = true;
            break;
        }
        out.push(ch);
        width += cell_width;
    }

    if truncated {
        let marker = if ascii { "..." } else { "…" };
        let marker_width = if ascii {
            marker.len()
        } else {
            UnicodeWidthStr::width(marker)
        };
        if max_width < marker_width {
            return if ascii {
                ".".repeat(max_width)
            } else {
                "…".repeat(max_width.min(out.chars().count()))
            };
        }
        while width + marker_width > max_width {
            let Some(removed) = out.pop() else {
                break;
            };
            let removed_width = if removed.is_ascii() {
                1
            } else {
                UnicodeWidthChar::width(removed).unwrap_or(1)
            };
            width = width.saturating_sub(removed_width);
        }
        out.push_str(marker);
        out
    } else {
        out
    }
}

fn skip_csi(chars: &mut Peekable<Chars<'_>>) {
    for c in chars.by_ref() {
        if ('@'..='~').contains(&c) {
            break;
        }
    }
}

fn skip_control_string(chars: &mut Peekable<Chars<'_>>) {
    while let Some(c) = chars.next() {
        if matches!(c, '\u{7}' | '\u{9c}') {
            break;
        }
        if c == '\u{1b}' && chars.peek() == Some(&'\\') {
            chars.next();
            break;
        }
    }
}

fn is_directional_control(ch: char) -> bool {
    matches!(ch, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub fn bytes_human(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn bytes_per_sec(value: f64) -> String {
    if !value.is_finite() || value < 0.0 {
        return "—".to_owned();
    }
    format!("{}/s", bytes_human(value.round() as u64))
}

pub fn bytes_per_sec_compact(value: f64) -> String {
    if !value.is_finite() || value < 0.0 {
        return "-".to_owned();
    }
    const UNITS: [(&str, f64); 4] = [
        ("G", 1_073_741_824.0),
        ("M", 1_048_576.0),
        ("K", 1_024.0),
        ("B", 1.0),
    ];
    for (unit, divisor) in UNITS {
        if value >= divisor {
            let scaled = value / divisor;
            return if scaled >= 10.0 {
                format!("{scaled:.0}{unit}/s")
            } else {
                format!("{scaled:.1}{unit}/s")
            };
        }
    }
    "0B/s".to_owned()
}

pub fn percent_bar(value: f32, width: usize, ascii: bool) -> String {
    if !value.is_finite() || width == 0 {
        return String::new();
    }
    let ratio = value.clamp(0.0, 100.0) / 100.0;
    let filled = ((ratio * width as f32).round() as usize).min(width);
    if ascii {
        format!("{}{}", "#".repeat(filled), "-".repeat(width - filled))
    } else {
        format!("{}{}", "█".repeat(filled), "░".repeat(width - filled))
    }
}

pub fn duration_human(duration: std::time::Duration) -> String {
    let total = duration.as_secs();
    let days = total / 86_400;
    let hours = (total % 86_400) / 3_600;
    let minutes = (total % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours:02}h")
    } else if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else {
        format!("{minutes}m")
    }
}

pub fn age_human(at: Option<std::time::Instant>) -> String {
    let Some(at) = at else {
        return "unknown age".to_owned();
    };
    let seconds = at.elapsed().as_secs();
    if seconds < 60 {
        format!("{seconds}s ago")
    } else {
        duration_human(Duration::from_secs(seconds))
    }
}

/// Returns the first row of a viewport that keeps `selected` visible, preferring
/// to keep it near the middle after the first page and before the last page.
pub fn viewport_start(selected: usize, total: usize, capacity: usize) -> usize {
    if total <= capacity || capacity == 0 {
        return 0;
    }
    selected
        .saturating_sub(capacity / 2)
        .min(total.saturating_sub(capacity))
}

pub fn visible_range(selected: usize, total: usize, capacity: usize) -> std::ops::Range<usize> {
    let start = viewport_start(selected, total, capacity);
    let end = start.saturating_add(capacity).min(total);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_sequences_never_reach_a_cell() {
        let hostile = "ok\u{1b}[31mred\u{1b}]0;pwn\u{7}!";
        assert_eq!(sanitize_for_cell(hostile, 80, true), "okred!");
    }

    #[test]
    fn c1_controls_control_strings_and_bidi_characters_are_neutralized() {
        let hostile = concat!(
            "A",
            "\u{1b}]52;c;cHduYWdl\u{7}",
            "B",
            "\u{1b}P1;2|payload\u{1b}\\",
            "C",
            "\u{1b}[2J",
            "D",
            "\u{202e}",
            "E",
            "\u{9d}0;window title\u{9c}",
            "\u{9b}31m",
            "F",
            "\0",
            "G",
        );
        let safe = sanitize_for_cell(hostile, 80, false);
        assert_eq!(safe, "ABCD?EF?G");
        assert!(!safe.contains('\u{1b}'));
        assert!(!safe.chars().any(char::is_control));
    }

    #[test]
    fn hostile_megabyte_input_is_truncated_without_unbounded_output() {
        let hostile = "x".repeat(1_000_000);
        let safe = sanitize_for_cell(&hostile, 80, true);
        assert_eq!(safe.len(), 80);
        assert!(safe.ends_with("..."));

        let wide = "界".repeat(100_000);
        let bounded = sanitize_for_cell(&wide, 80, false);
        assert!(UnicodeWidthStr::width(bounded.as_str()) <= 80);
        assert!(bounded.ends_with('…'));
    }

    #[test]
    fn ascii_fallback_and_truncation_are_bounded() {
        assert_eq!(sanitize_for_cell("Ελλάδα", 80, true), "??????");
        let clipped = sanitize_for_cell("abcdefghij", 7, true);
        assert_eq!(clipped, "abcd...");
        assert_eq!(sanitize_for_cell("abcdefghij", 5, false), "abcd…");
    }

    #[test]
    fn widths_and_units_are_stable() {
        assert_eq!(sanitize_for_cell("a\tb", 10, true), "a b");
        assert_eq!(bytes_human(1024), "1.0 KiB");
        assert_eq!(percent_bar(50.0, 4, true), "##--");
    }

    #[test]
    fn viewport_always_contains_the_selected_row() {
        assert_eq!(visible_range(0, 100, 10), 0..10);
        assert_eq!(visible_range(5, 100, 10), 0..10);
        assert_eq!(visible_range(6, 100, 10), 1..11);
        assert!(visible_range(57, 100, 10).contains(&57));
        assert_eq!(visible_range(99, 100, 10), 90..100);
        assert_eq!(visible_range(4, 8, 10), 0..8);
    }
}
