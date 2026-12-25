use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::state::{AppState, Overlay, Tab};

use super::theme::{Glyphs, Theme};
use super::widgets::{duration_human, sanitize_for_cell};

#[derive(Debug, Clone, Copy)]
pub struct ScreenAreas {
    pub header: Rect,
    pub tabs: Rect,
    pub body: Rect,
    pub footer: Rect,
    pub buttons: Rect,
}

pub fn screen_areas(area: Rect, state: &AppState) -> Option<ScreenAreas> {
    if area.width < 60 || area.height < 16 {
        return None;
    }
    let button_rows = button_layout(state, area.width).len().max(1) as u16;
    let [header, tabs, body, footer, buttons] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(button_rows),
    ])
    .areas(area);
    Some(ScreenAreas {
        header,
        tabs,
        body,
        footer,
        buttons,
    })
}

pub fn content_area(areas: ScreenAreas, state: &AppState) -> Rect {
    if state.filter_editing || !state.filter.is_empty() {
        Rect::new(
            areas.body.x,
            areas.body.y.saturating_add(1),
            areas.body.width,
            areas.body.height.saturating_sub(1),
        )
    } else {
        areas.body
    }
}

fn tab_gap(area: Rect) -> u16 {
    if area.width < 80 { 1 } else { 2 }
}

pub fn tab_index_at(area: Rect, _state: &AppState, x: u16, y: u16) -> Option<usize> {
    if y != area.y {
        return None;
    }
    let mut cursor = area.x;
    for (index, tab) in Tab::ALL.into_iter().enumerate() {
        if index > 0 {
            cursor = cursor.saturating_add(tab_gap(area));
        }
        let width = tab.label().len() as u16 + 2;
        if x >= cursor && x < cursor.saturating_add(width) {
            return Some(index);
        }
        cursor = cursor.saturating_add(width);
    }
    None
}

pub fn draw_header(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let [left, right] =
        Layout::horizontal([Constraint::Min(10), Constraint::Length(19)]).areas(area);
    let hostname = state
        .system
        .value
        .as_ref()
        .and_then(|s| s.hostname.as_deref())
        .unwrap_or("local host");
    let os = state
        .system
        .value
        .as_ref()
        .and_then(|s| s.os_display.as_deref())
        .unwrap_or("system pending");
    let uptime = state
        .system
        .value
        .as_ref()
        .and_then(|s| s.uptime)
        .map(duration_human)
        .unwrap_or_else(|| "uptime -".to_owned());
    let left_text = format!("opsis  {hostname}  ·  {os}  ·  {uptime}");
    let safe_left = sanitize_for_cell(&left_text, left.width as usize, state.profile.is_ascii());
    frame.render_widget(Paragraph::new(Line::styled(safe_left, theme.title)), left);

    let (label, style) = if state.system.value.is_some() && state.system.error.is_some() {
        ("STALE", theme.stale)
    } else if state.system.value.is_some() {
        ("LIVE", theme.success)
    } else if state.system.last_attempt_at.is_some() && !state.system_caps.cpu.is_available() {
        ("NO DATA", theme.muted)
    } else {
        ("LOADING", theme.muted)
    };
    let right_text = format!("{} {label}", glyphs.live);
    frame.render_widget(
        Paragraph::new(Line::styled(right_text, style)).right_aligned(),
        right,
    );
}

pub fn draw_tabs(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, _glyphs: Glyphs) {
    let mut spans = Vec::new();
    for (index, tab) in Tab::ALL.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw(" ".repeat(tab_gap(area) as usize)));
        }
        let label = format!("{} {}", index + 1, tab.label());
        if tab == state.tab {
            spans.push(Span::styled(label, theme.accent));
        } else {
            spans.push(Span::styled(label, theme.muted));
        }
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

pub fn draw_filter_line(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme) {
    let count = state.active_row_count();
    let marker = if state.filter_editing { "/" } else { "filter" };
    let cursor = if state.filter_editing { "_" } else { "" };
    let text = format!(
        " {marker}: {}{cursor}  [{count} matched]  Enter apply{}Esc cancel",
        state.filter,
        theme.separator()
    );
    frame.render_widget(Paragraph::new(Line::styled(text, theme.accent)), area);
}

pub fn draw_footer(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme) {
    if state.overlay.is_none()
        && !state.filter_editing
        && let Some(notice) = &state.notice
    {
        let notice = sanitize_for_cell(
            notice,
            area.width.saturating_sub(9) as usize,
            theme.is_ascii,
        );
        frame.render_widget(
            Paragraph::new(Line::styled(format!(" {notice} | q quit"), theme.accent)),
            area,
        );
        return;
    }
    if state.overlay.is_none()
        && !state.filter_editing
        && let Some(slow) = &state.slow_notice
    {
        let slow = sanitize_for_cell(slow, area.width.saturating_sub(1) as usize, theme.is_ascii);
        frame.render_widget(
            Paragraph::new(Line::styled(format!(" {slow}"), theme.warning)),
            area,
        );
        return;
    }
    let text = if state.filter_editing {
        " Enter apply filter   Esc cancel   Backspace delete   Ctrl+C quit"
    } else if matches!(state.overlay, Some(Overlay::GoTo { .. })) {
        " Type to filter | Up/Down move | Enter go | Esc close"
    } else if matches!(state.overlay, Some(Overlay::Help { .. })) {
        " j/k or PgUp/PgDn scroll | Esc/F1 close | q quit"
    } else if matches!(state.overlay, Some(Overlay::ConfirmKill { .. })) {
        " Enter or y confirm kill   Esc or n cancel   Ctrl+C quit"
    } else if matches!(state.overlay, Some(Overlay::ConfirmTerminate { .. })) {
        " Enter or y send graceful termination   Esc or n cancel"
    } else if matches!(state.overlay, Some(Overlay::ConfirmServiceAction { .. })) {
        " Enter or y confirm service action | Esc or n cancel"
    } else if matches!(state.overlay, Some(Overlay::Sort { .. })) {
        " Up/Down or j/k choose | Enter apply sort | Esc cancel"
    } else if matches!(state.overlay, Some(Overlay::LogSources { .. })) {
        " Up/Down or j/k choose | Enter open source | Esc cancel"
    } else if matches!(
        state.overlay,
        Some(
            Overlay::ProcessDetails { .. }
                | Overlay::InterfaceDetails { .. }
                | Overlay::SocketDetails { .. }
                | Overlay::StorageDetails { .. }
                | Overlay::ServiceDetails { .. }
                | Overlay::AttentionDetails { .. }
                | Overlay::LogEntryDetails { .. }
        )
    ) {
        " j/k actions | Enter run | PgUp/PgDn details | Esc close"
    } else {
        match state.tab {
            Tab::Overview => " hjkl | Enter inspect | 1-6 tabs | ? keys | q quit",
            Tab::Processes => " hjkl | s sort | Enter inspect | c kill | ? keys | q quit",
            Tab::Network => " hjkl | m mode | Enter inspect | / filter | ? keys | q quit",
            Tab::Services => " hjkl | Enter inspect | / filter | ? keys | q quit",
            Tab::Storage => " hjkl | m mode | Enter inspect | / filter | ? keys | q quit",
            Tab::Logs => " hjkl | Enter inspect | f follow | ? keys | q quit",
        }
    };
    frame.render_widget(Paragraph::new(Line::styled(text, theme.muted)), area);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonCommand {
    NextTab,
    MoveDown,
    Open,
    Back,
    Quit,
    Help,
    Refresh,
    Kill,
    Sort,
    Filter,
    Mode,
    Follow,
    Wrap,
    GoTo,
    Confirm,
    ScrollDown,
    Backspace,
}

#[derive(Debug, Clone, Copy)]
pub struct ButtonSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub command: ButtonCommand,
}

const fn button(key: &'static str, label: &'static str, command: ButtonCommand) -> ButtonSpec {
    ButtonSpec {
        key,
        label,
        command,
    }
}

fn button_groups(state: &AppState) -> (Vec<ButtonSpec>, Vec<ButtonSpec>) {
    let inspector = matches!(
        state.overlay,
        Some(
            Overlay::ProcessDetails { .. }
                | Overlay::InterfaceDetails { .. }
                | Overlay::SocketDetails { .. }
                | Overlay::StorageDetails { .. }
                | Overlay::ServiceDetails { .. }
                | Overlay::AttentionDetails { .. }
                | Overlay::LogEntryDetails { .. }
        )
    );
    if state.filter_editing {
        (
            vec![
                button("a-z", "type", ButtonCommand::Filter),
                button("Enter", "apply", ButtonCommand::Confirm),
                button("Esc", "cancel", ButtonCommand::Back),
            ],
            vec![
                button("Backspace", "delete", ButtonCommand::Backspace),
                button("Ctrl+C", "quit", ButtonCommand::Quit),
            ],
        )
    } else if matches!(state.overlay, Some(Overlay::GoTo { .. })) {
        (
            vec![
                button("a-z", "type", ButtonCommand::Filter),
                button("j/k", "move", ButtonCommand::MoveDown),
                button("Enter", "go", ButtonCommand::Confirm),
            ],
            vec![
                button("Esc", "back", ButtonCommand::Back),
                button("Ctrl+C", "quit", ButtonCommand::Quit),
            ],
        )
    } else if inspector {
        (
            vec![
                button("h/j/k/l", "menu", ButtonCommand::MoveDown),
                button("PgUp/PgDn", "info", ButtonCommand::ScrollDown),
                button("Enter", "run", ButtonCommand::Open),
            ],
            vec![
                button("Esc", "close", ButtonCommand::Back),
                button("q", "quit", ButtonCommand::Quit),
                button("?", "keys", ButtonCommand::Help),
            ],
        )
    } else if matches!(state.overlay, Some(Overlay::Help { .. })) {
        (
            vec![
                button("j/k", "scroll", ButtonCommand::MoveDown),
                button("PgUp/PgDn", "page", ButtonCommand::ScrollDown),
                button("Esc/?", "close", ButtonCommand::Back),
                button("q", "quit", ButtonCommand::Quit),
            ],
            vec![],
        )
    } else if matches!(
        state.overlay,
        Some(
            Overlay::ConfirmKill { .. }
                | Overlay::ConfirmTerminate { .. }
                | Overlay::ConfirmServiceAction { .. }
        )
    ) {
        (
            vec![
                button("Enter/y", "confirm", ButtonCommand::Confirm),
                button("Esc/n", "back", ButtonCommand::Back),
            ],
            vec![
                button("q", "quit", ButtonCommand::Quit),
                button("?", "keys", ButtonCommand::Help),
            ],
        )
    } else if matches!(
        state.overlay,
        Some(Overlay::Sort { .. } | Overlay::LogSources { .. })
    ) {
        (
            vec![
                button("j/k", "move", ButtonCommand::MoveDown),
                button("Enter", "choose", ButtonCommand::Confirm),
            ],
            vec![
                button("Esc", "back", ButtonCommand::Back),
                button("q", "quit", ButtonCommand::Quit),
                button("?", "keys", ButtonCommand::Help),
            ],
        )
    } else {
        let secondary = match state.tab {
            Tab::Overview => vec![
                button("1-6", "tabs", ButtonCommand::NextTab),
                button("g", "go-to", ButtonCommand::GoTo),
                button("r", "refresh", ButtonCommand::Refresh),
            ],
            Tab::Processes => vec![
                button("c", "kill", ButtonCommand::Kill),
                button("s", "sort", ButtonCommand::Sort),
                button("/", "filter", ButtonCommand::Filter),
            ],
            Tab::Network => vec![
                button("m", "mode", ButtonCommand::Mode),
                button("s", "sort", ButtonCommand::Sort),
                button("/", "filter", ButtonCommand::Filter),
            ],
            Tab::Services => vec![
                button("s", "sort", ButtonCommand::Sort),
                button("/", "filter", ButtonCommand::Filter),
            ],
            Tab::Storage => vec![
                button("m", "mode", ButtonCommand::Mode),
                button("s", "sort", ButtonCommand::Sort),
                button("/", "filter", ButtonCommand::Filter),
            ],
            Tab::Logs => vec![
                button("f", "follow", ButtonCommand::Follow),
                button("w", "wrap", ButtonCommand::Wrap),
                button("m", "source", ButtonCommand::Mode),
                button("s", "sort", ButtonCommand::Sort),
                button("/", "filter", ButtonCommand::Filter),
            ],
        };
        (
            vec![
                button("h/l", "tabs", ButtonCommand::NextTab),
                button("j/k", "select", ButtonCommand::MoveDown),
                button("Enter", "open", ButtonCommand::Open),
                button("Esc", "back", ButtonCommand::Back),
                button("q", "quit", ButtonCommand::Quit),
                button("?", "keys", ButtonCommand::Help),
            ],
            secondary,
        )
    }
}

pub fn button_layout(state: &AppState, width: u16) -> Vec<Vec<ButtonSpec>> {
    let (primary, secondary) = button_groups(state);
    let mut rows = Vec::new();
    let mut current = Vec::new();
    let mut used = 0usize;
    for item in primary.into_iter().chain(secondary) {
        let item_width = item.key.len() + item.label.len() + 3;
        let needed = item_width + usize::from(!current.is_empty()) * 2;
        if !current.is_empty() && used + needed > width as usize {
            rows.push(std::mem::take(&mut current));
            used = 0;
        }
        used += item_width + usize::from(!current.is_empty()) * 2;
        current.push(item);
    }
    if !current.is_empty() {
        rows.push(current);
    }
    rows
}

pub fn draw_button_bar(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme) {
    let lines = button_layout(state, area.width)
        .iter()
        .map(|row| button_line(row, theme))
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines), area);
}

fn button_line(items: &[ButtonSpec], theme: Theme) -> Line<'static> {
    let mut spans = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled("  ", theme.muted));
        }
        spans.push(Span::styled(format!(" {} ", item.key), theme.selected));
        spans.push(Span::styled(format!(" {}", item.label), theme.muted));
    }
    Line::from(spans)
}

pub fn button_command_at(area: Rect, state: &AppState, x: u16, y: u16) -> Option<ButtonCommand> {
    if y < area.y || y >= area.y.saturating_add(area.height) {
        return None;
    }
    let row = y - area.y;
    let layout = button_layout(state, area.width);
    let items = layout.get(row as usize)?;
    let mut cursor = area.x;
    for (index, item) in items.iter().enumerate() {
        let width = item.key.len() as u16 + item.label.len() as u16 + 3;
        if x >= cursor && x < cursor.saturating_add(width) {
            return Some(item.command);
        }
        cursor = cursor.saturating_add(width + u16::from(index + 1 < items.len()) * 2);
    }
    None
}
