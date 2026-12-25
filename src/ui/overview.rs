use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Padding, Paragraph};

use crate::app::state::{AppState, AttentionSeverity, ListView};

use super::theme::{Glyphs, Theme};
use super::widgets::{
    age_human, bytes_human, duration_human, panel_block, percent_bar, render_vertical_scrollbar,
    sanitize_for_cell,
};

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let block = panel_block("Overview", theme, glyphs).padding(Padding::new(2, 2, 1, 0));
    let inner = block.inner(area);
    let inner_height = inner.height as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut attention_scrollbar = None;

    if let Some(system) = &state.system.value {
        let host = sanitize_for_cell(system.hostname.as_deref().unwrap_or(dash), 48, ascii);
        let os = sanitize_for_cell(system.os_display.as_deref().unwrap_or(dash), 48, ascii);
        let uptime = system
            .uptime
            .map(duration_human)
            .unwrap_or_else(|| dash.to_owned());
        let summary = sanitize_for_cell(
            &format!(
                "{host}  ·  {os}  ·  up {uptime}  ·  sampled {}",
                age_human(state.system.last_success_mono)
            ),
            inner.width.saturating_sub(7) as usize,
            ascii,
        );
        lines.push(Line::from(vec![
            Span::styled("HOST", theme.accent),
            Span::raw("  "),
            Span::styled(summary, theme.normal),
        ]));
    } else if state.system.last_attempt_at.is_some() && !state.system_caps.cpu.is_available() {
        lines.push(Line::styled("HOST  Unsupported on this host.", theme.muted));
    } else if let Some(error) = &state.system.error {
        lines.push(Line::styled(
            format!("HOST  {}", error.message),
            theme.error,
        ));
    } else {
        lines.push(Line::styled(
            "HOST  Collecting the first sample...",
            theme.muted,
        ));
    }

    lines.push(Line::styled("PRESSURE", theme.accent));
    let content_width = area.width.saturating_sub(6) as usize;
    let bar_width = if area.width >= 76 { 20 } else { 10 };
    let tail_width = content_width.saturating_sub(12 + bar_width + 4);
    if let Some(system) = &state.system.value {
        if let Some(cpu) = system.cpu {
            let line = match cpu.usage_percent {
                Some(value) => pressure_line(
                    "CPU",
                    Some((value, bar_width)),
                    bar_width,
                    sanitize_for_cell(&format!("{value:5.1}%"), tail_width, ascii),
                    theme,
                    theme.accent,
                ),
                None => pressure_line(
                    "CPU",
                    Some((0.0, bar_width)),
                    bar_width,
                    sanitize_for_cell("waiting for second sample", tail_width, ascii),
                    theme,
                    theme.muted,
                ),
            };
            lines.push(line);
        }
        if let Some(memory) = system.memory {
            let used = memory
                .available_bytes
                .map(|a| memory.total_bytes.saturating_sub(a));
            let percent =
                used.map(|u| (u as f64 / memory.total_bytes.max(1) as f64 * 100.0) as f32);
            let line = match (used, percent) {
                (Some(u), Some(p)) => {
                    let tail = format!(
                        "{p:5.1}%   {} / {}",
                        bytes_human(u),
                        bytes_human(memory.total_bytes)
                    );
                    pressure_line(
                        "Memory",
                        Some((p, bar_width)),
                        bar_width,
                        sanitize_for_cell(&tail, tail_width, ascii),
                        theme,
                        theme.accent,
                    )
                }
                _ => pressure_line(
                    "Memory",
                    None,
                    bar_width,
                    sanitize_for_cell(
                        &format!("{} total", bytes_human(memory.total_bytes)),
                        tail_width,
                        ascii,
                    ),
                    theme,
                    theme.accent,
                ),
            };
            lines.push(line);
            let line = match (memory.swap_total_bytes, memory.swap_used_bytes) {
                (Some(total), Some(used)) if total > 0 => {
                    let p = (used as f64 / total as f64 * 100.0) as f32;
                    let tail = format!("{p:5.1}%   {} / {}", bytes_human(used), bytes_human(total));
                    pressure_line(
                        "Swap",
                        Some((p, bar_width)),
                        bar_width,
                        sanitize_for_cell(&tail, tail_width, ascii),
                        theme,
                        theme.accent,
                    )
                }
                (Some(total), _) => pressure_line(
                    "Swap",
                    None,
                    bar_width,
                    sanitize_for_cell(&format!("{} total", bytes_human(total)), tail_width, ascii),
                    theme,
                    theme.accent,
                ),
                _ => pressure_line(
                    "Swap",
                    None,
                    bar_width,
                    dash.to_owned(),
                    theme,
                    theme.accent,
                ),
            };
            lines.push(line);
        }
    } else {
        lines.push(Line::styled("  Unavailable", theme.muted));
    }
    if let Some(storage) = &state.storage.value {
        let tightest = storage
            .items
            .iter()
            .filter(|filesystem| filesystem.kind != crate::core::FileSystemKind::Pseudo)
            .filter_map(|filesystem| {
                let total = filesystem.total_bytes?;
                let used = filesystem.used_bytes?;
                (total > 0).then(|| {
                    (
                        used as f64 / total as f64 * 100.0,
                        used,
                        total,
                        filesystem.mount_point.to_string_lossy().into_owned(),
                    )
                })
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((percent, used, total, mount)) = tightest {
            let tail = format!(
                "{percent:5.1}%   {} / {}   {mount}",
                bytes_human(used),
                bytes_human(total)
            );
            lines.push(pressure_line(
                "Storage",
                Some((percent as f32, bar_width)),
                bar_width,
                sanitize_for_cell(&tail, tail_width, ascii),
                theme,
                theme.accent,
            ));
        }
    }
    if inner_height >= 16
        && let Some(system) = &state.system.value
        && let Some(load) = system.load_average
    {
        let load = format!("{:.2}  {:.2}  {:.2}", load.one, load.five, load.fifteen);
        lines.push(pressure_line(
            "Load",
            None,
            bar_width,
            sanitize_for_cell(&load, tail_width, ascii),
            theme,
            theme.accent,
        ));
    }

    if inner_height >= 14 {
        lines.push(Line::styled("ACTIVITY", theme.accent));
    }
    let count = |value: Option<usize>| {
        value
            .map(|n| n.to_string())
            .unwrap_or_else(|| dash.to_owned())
    };
    let processes = count(state.processes.value.as_ref().map(|s| s.items.len()));
    let sockets = count(state.sockets.value.as_ref().map(|snapshot| {
        snapshot
            .items
            .iter()
            .filter(|socket| {
                matches!(
                    socket.state,
                    crate::core::SocketState::Listen | crate::core::SocketState::Bound
                )
            })
            .count()
    }));
    let interfaces = count(state.interfaces.value.as_ref().map(|s| s.items.len()));
    let services = count(state.services.value.as_ref().map(|s| s.items.len()));
    let filesystems = count(
        state
            .storage
            .value
            .as_ref()
            .map(|s| s.items.iter().filter(|f| f.total_bytes.is_some()).count()),
    );
    let activity_columns = if content_width >= 66 { 3 } else { 2 };
    if inner_height >= 14 {
        push_activity_row(
            &mut lines,
            &[
                ("Processes", processes),
                ("Listening", sockets),
                ("Services", services),
            ],
            activity_columns,
            content_width,
            theme,
        );
        push_activity_row(
            &mut lines,
            &[("Interfaces", interfaces), ("Filesystems", filesystems)],
            activity_columns,
            content_width,
            theme,
        );
    }

    lines.push(Line::from(vec![
        Span::styled("ATTENTION", theme.accent),
        Span::styled(
            format!("  j/k select{}Enter investigate", theme.separator()),
            theme.muted,
        ),
    ]));
    let report = state.attention_report();
    let gap_line = (!report.not_inspected.is_empty())
        .then(|| format!("  Not inspected: {}.", report.not_inspected.join(", ")));
    let gap_rows = usize::from(gap_line.is_some());
    if report.issues.is_empty() {
        lines.push(Line::styled(
            "  No issues in inspected sources.",
            if gap_line.is_some() {
                theme.muted
            } else {
                theme.success
            },
        ));
    } else {
        let severity_width = 8usize;
        let source_width = 12usize;
        let detail_width = content_width.saturating_sub(2 + severity_width + 3 + source_width + 3);
        lines.push(Line::styled(
            format!(
                "  {:<severity_width$} | {:<source_width$} | DETAIL",
                "LEVEL", "SOURCE"
            ),
            theme.title,
        ));
        let list_start = lines.len();
        let capacity = inner_height
            .saturating_sub(list_start)
            .saturating_sub(gap_rows)
            .max(1);
        let start = state.list_start(ListView::Attention, report.issues.len(), capacity);
        let visible = start..start.saturating_add(capacity).min(report.issues.len());
        for (index, item) in report
            .issues
            .iter()
            .enumerate()
            .skip(visible.start)
            .take(visible.len())
        {
            let selected = index == state.selected.min(report.issues.len() - 1);
            let severity_style = match item.severity {
                AttentionSeverity::Error => theme.error,
                AttentionSeverity::Warning => theme.warning,
            };
            let severity = if selected {
                theme.selected
            } else {
                severity_style
            };
            let secondary = if selected {
                theme.selected
            } else {
                theme.muted
            };
            let detail_style = if selected {
                theme.selected
            } else {
                severity_style
            };
            let level = match item.severity {
                AttentionSeverity::Error => "ERROR",
                AttentionSeverity::Warning => "WARNING",
            };
            let detail = sanitize_for_cell(&item.text, detail_width, ascii);
            lines.push(Line::from(vec![
                Span::styled(if selected { glyphs.selected } else { "  " }, severity),
                Span::styled(format!("{level:<severity_width$}"), severity),
                Span::styled(" | ", secondary),
                Span::styled(format!("{:<source_width$}", item.source), secondary),
                Span::styled(" | ", secondary),
                Span::styled(detail, detail_style),
            ]));
        }
        let track_height = inner_height.saturating_sub(list_start + gap_rows);
        attention_scrollbar = Some((
            Rect::new(
                area.x + area.width.saturating_sub(2),
                inner.y.saturating_add(list_start as u16),
                1,
                track_height as u16,
            ),
            report.issues.len(),
            visible.start,
            capacity.min(track_height).max(1),
        ));
    }
    if let Some(gap_line) = gap_line {
        let text = sanitize_for_cell(&gap_line, content_width, ascii);
        lines.push(Line::styled(text, theme.muted));
    }

    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(lines).style(theme.normal), inner);
    if let Some((rect, total, position, viewport)) = attention_scrollbar {
        render_vertical_scrollbar(frame, rect, total, position, viewport, theme);
    }
}

fn pressure_line<'a>(
    label: &'static str,
    bar: Option<(f32, usize)>,
    bar_width: usize,
    tail: String,
    theme: Theme,
    bar_style: ratatui::style::Style,
) -> Line<'a> {
    let mut spans = vec![Span::styled(format!("  {label:<9} "), theme.muted)];
    if let Some((value, width)) = bar {
        spans.push(Span::styled("[", theme.muted));
        spans.push(Span::styled(
            percent_bar(value, width, theme.is_ascii),
            bar_style,
        ));
        spans.push(Span::styled("]  ", theme.muted));
    } else {
        spans.push(Span::raw(" ".repeat(bar_width + 4)));
    }
    spans.push(Span::styled(tail, theme.normal));
    Line::from(spans)
}

fn push_activity_row(
    lines: &mut Vec<Line<'static>>,
    cells: &[(&'static str, String)],
    columns: usize,
    content_width: usize,
    theme: Theme,
) {
    let columns = columns.max(1);
    let column_width = content_width / columns;
    let value_width = column_width.saturating_sub(14).max(1);
    for chunk in cells.chunks(columns) {
        let mut spans = Vec::new();
        for (label, value) in chunk {
            spans.push(Span::styled(format!("  {label:<12}"), theme.muted));
            spans.push(Span::styled(format!("{value:<value_width$}"), theme.normal));
        }
        lines.push(Line::from(spans));
    }
}

/// Shared hit geometry for the Attention scrollbar. It mirrors the band counts
/// used by draw so track clicks/drags address the same visible rows.
pub(crate) fn attention_scrollbar_geometry(
    area: Rect,
    state: &AppState,
) -> Option<(Rect, usize, usize, usize)> {
    let report = state.attention_report();
    if report.issues.is_empty() {
        return None;
    }
    let inner_height = area.height.saturating_sub(3) as usize;
    let mut before = 1usize; // host
    before += 1; // pressure heading
    let pressure_rows = if state.system.value.is_some() {
        let system = state.system.value.as_ref()?;
        let mut rows = 0;
        rows += usize::from(system.cpu.is_some());
        if system.memory.is_some() {
            rows += 2; // memory + swap row
        }
        let has_storage = state.storage.value.as_ref().is_some_and(|storage| {
            storage.items.iter().any(|filesystem| {
                filesystem.kind != crate::core::FileSystemKind::Pseudo
                    && filesystem.total_bytes.is_some_and(|total| total > 0)
                    && filesystem.used_bytes.is_some()
            })
        });
        rows += usize::from(has_storage);
        rows += usize::from(inner_height >= 16 && system.load_average.is_some());
        rows
    } else {
        1
    };
    before += pressure_rows;
    if inner_height >= 14 {
        before += 3; // activity heading + two wrapped rows
    }
    before += 2; // attention heading + column header
    let gap = usize::from(!report.not_inspected.is_empty());
    let capacity = inner_height.saturating_sub(before + gap).max(1);
    let visible = state.list_start(ListView::Attention, report.issues.len(), capacity);
    let track_height = inner_height.saturating_sub(before + gap) as u16;
    let rect = Rect::new(
        area.x + area.width.saturating_sub(2),
        area.y.saturating_add(2).saturating_add(before as u16),
        1,
        track_height,
    );
    Some((rect, report.issues.len(), visible, capacity))
}
