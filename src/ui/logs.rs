use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use std::ops::Range;

use crate::app::state::{AppState, LogSort};
use crate::core::{LogEntry, LogLevel};

use super::theme::{Glyphs, Theme};
use super::widgets::{
    Availability, availability, message_panel, render_vertical_scrollbar, sanitize_for_cell,
    sort_header, state_panel, table_content_width, table_panel_block,
};

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let sources = availability(&state.logs.sources, state.log_caps.read);
    if !matches!(sources, Availability::Value(_, _)) {
        state_panel(frame, area, "Logs", sources, theme, glyphs);
        return;
    }
    let Availability::Value(sources, _) = sources else {
        return;
    };
    if sources.is_empty() {
        message_panel(
            frame,
            area,
            "Logs",
            "EMPTY",
            "No native log sources are available on this host.",
            theme.muted,
            (theme, glyphs),
        );
        return;
    }

    let ascii = state.profile.is_ascii();
    let sep = glyphs.separator;
    let source_index = state
        .logs
        .selected_source
        .unwrap_or(0)
        .min(sources.len() - 1);
    let source = &sources[source_index];
    let follow = if state.logs.following {
        "FOLLOW"
    } else {
        "PAUSED"
    };
    let wrap = if state.logs.wrap { "WRAP" } else { "NOWRAP" };
    let total_entries = state.logs.page.value.as_ref().map_or(0, Vec::len);
    let entries = state.filtered_logs();
    let title = format!(
        "Logs{sep}{}{sep}{follow}{sep}{wrap}",
        sanitize_for_cell(&source.label, 38, ascii)
    );
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut block = table_panel_block(title, theme, glyphs);

    match availability(&state.logs.page, state.log_caps.read) {
        Availability::Loading => lines.push(Line::styled(
            format!("Loading log page{}", if ascii { "..." } else { "…" }),
            theme.muted,
        )),
        Availability::Unsupported => lines.push(Line::styled(
            "Log reading is unsupported on this host.",
            theme.muted,
        )),
        Availability::RequiresPrivilege => {
            lines.push(Line::styled("RESTRICTED", theme.warning));
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                "This channel is restricted for the current account.",
                theme.warning,
            ));
            lines.push(Line::styled(
                "Opsis will not elevate or request credentials. Press m and choose another source.",
                theme.muted,
            ));
        }
        Availability::Error(error) => lines.push(Line::styled(error.to_owned(), theme.error)),
        Availability::Value(_, stale) => {
            if let Some(error) = stale {
                block =
                    block.title_bottom(Line::styled(format!(" stale{sep}{error} "), theme.stale));
            }
            if entries.is_empty() {
                let empty = if state.filter.is_empty() {
                    "No log entries were returned.".to_owned()
                } else {
                    format!("No log entries match filter: {}", state.filter)
                };
                lines.push(Line::styled(empty, theme.muted));
            } else {
                let view_limit = state.logs.visible_entry_limit(total_entries);
                let status = if !state.filter.is_empty() {
                    format!(" {} of {view_limit} visible entries matched", entries.len())
                } else if view_limit < total_entries {
                    format!(
                        " {view_limit} paused entries{sep}{total_entries} retained{sep}f resumes live tail"
                    )
                } else {
                    format!(" {total_entries} retained entries")
                };
                lines.push(Line::styled(status, theme.muted));
                let descending = state.log_sort_descending;
                let time_header = sort_header(
                    "TIME (UTC)",
                    state.log_sort == LogSort::NativeOrder,
                    descending,
                    ascii,
                );
                let level_header = sort_header(
                    "LEVEL",
                    state.log_sort == LogSort::Severity,
                    descending,
                    ascii,
                );
                let message_header = sort_header(
                    "MESSAGE",
                    state.log_sort == LogSort::Message,
                    descending,
                    ascii,
                );
                lines.push(Line::styled(
                    format!("  {time_header:<19} | {level_header:<8} | {message_header}"),
                    theme.title,
                ));
                let message_width = table_content_width(area).saturating_sub(35);
                let content_height = area.height.saturating_sub(5) as usize;
                let filtered_indices = state.filtered_log_indices();
                let selected_position = state
                    .logs
                    .selected_entry
                    .and_then(|selected| {
                        filtered_indices.iter().position(|index| *index == selected)
                    })
                    .unwrap_or_else(|| entries.len().saturating_sub(1));
                let visible = visible_log_range(
                    &entries,
                    selected_position,
                    state.logs.view_start,
                    content_height,
                    state.logs.wrap,
                    message_width,
                    ascii,
                );
                let (start, end) = (visible.start, visible.end);
                for (offset, entry) in entries[start..end].iter().enumerate() {
                    let raw_index = filtered_indices[start + offset];
                    let selected = state.logs.selected_entry == Some(raw_index);
                    let timestamp = entry.timestamp.map(format_utc).unwrap_or_else(|| {
                        if ascii { "-------------------" } else { "—" }.to_owned()
                    });
                    let timestamp = sanitize_for_cell(&timestamp, 19, ascii);
                    let level = entry.level.label();
                    let level_style = if selected {
                        theme.selected
                    } else {
                        match entry.level {
                            LogLevel::Critical | LogLevel::Error => theme.error,
                            LogLevel::Warning => theme.warning,
                            LogLevel::Information => theme.normal,
                            LogLevel::Verbose | LogLevel::Unknown => theme.muted,
                        }
                    };
                    let message_limit = if state.logs.wrap {
                        message_width
                            .saturating_mul(content_height.max(1))
                            .min(16_384)
                    } else {
                        message_width
                    };
                    let full_message = log_display_message(entry);
                    let message = sanitize_for_cell(&full_message, message_limit, ascii);
                    let text_style = if selected {
                        theme.selected
                    } else {
                        level_style
                    };
                    let timestamp_style = if selected {
                        theme.selected
                    } else {
                        theme.muted
                    };
                    lines.push(Line::from(vec![
                        Span::styled(if selected { glyphs.selected } else { "  " }, text_style),
                        Span::styled(format!("{timestamp:<19}"), timestamp_style),
                        Span::styled(if ascii { " | " } else { " │ " }, timestamp_style),
                        Span::styled(format!("{level:<8}"), level_style),
                        Span::styled(if ascii { " | " } else { " │ " }, timestamp_style),
                        Span::styled(message, text_style),
                    ]));
                }
                let scrollbar_area = Rect::new(
                    area.x + area.width.saturating_sub(2),
                    area.y.saturating_add(4),
                    1,
                    area.height.saturating_sub(5),
                );
                let (content_rows, position_rows) = if state.logs.wrap {
                    let rows: Vec<usize> = entries
                        .iter()
                        .map(|entry| {
                            log_visual_rows(entry, message_width, ascii).min(content_height.max(1))
                        })
                        .collect();
                    (rows.iter().sum(), rows.iter().take(start).sum::<usize>())
                } else {
                    (entries.len(), start)
                };
                render_vertical_scrollbar(
                    frame,
                    scrollbar_area,
                    content_rows,
                    position_rows,
                    content_height,
                    theme,
                );
            }
        }
    }
    let paragraph = Paragraph::new(lines).block(block).style(theme.normal);
    if state.logs.wrap {
        frame.render_widget(paragraph.wrap(Wrap { trim: false }), area);
    } else {
        frame.render_widget(paragraph, area);
    }
}

pub fn log_display_message(entry: &LogEntry) -> String {
    let mut prefix = entry
        .provider
        .as_deref()
        .unwrap_or("Unknown provider")
        .to_owned();
    if let Some(event_id) = &entry.event_id {
        prefix.push_str(" · ");
        prefix.push_str(event_id);
    }
    let mut output = if entry.message.is_empty() {
        prefix
    } else {
        format!("{prefix}: {}", entry.message)
    };
    if entry.truncated {
        output.push_str(" [payload truncated]");
    }
    output
}

pub(super) fn log_visual_rows(entry: &LogEntry, message_width: usize, ascii: bool) -> usize {
    let message = sanitize_for_cell(&log_display_message(entry), 16_384, ascii);
    let width = unicode_width::UnicodeWidthStr::width(message.as_str()).max(1);
    width.div_ceil(message_width.max(1))
}

pub(super) fn visible_log_range(
    entries: &[&LogEntry],
    selected_position: usize,
    stored_start: usize,
    viewport_rows: usize,
    wrap: bool,
    message_width: usize,
    ascii: bool,
) -> Range<usize> {
    if entries.is_empty() || viewport_rows == 0 {
        return 0..0;
    }
    if !wrap {
        let max_start = entries.len().saturating_sub(viewport_rows);
        let selected = selected_position.min(entries.len() - 1);
        let mut start = stored_start.min(max_start);
        if selected < start {
            start = selected;
        } else if selected >= start.saturating_add(viewport_rows) {
            start = selected
                .saturating_add(1)
                .saturating_sub(viewport_rows)
                .min(max_start);
        }
        return start..start.saturating_add(viewport_rows).min(entries.len());
    }
    let selected_position = selected_position.min(entries.len() - 1);
    let rows: Vec<usize> = entries
        .iter()
        .map(|entry| log_visual_rows(entry, message_width, ascii).min(viewport_rows))
        .collect();
    let mut start = stored_start.min(entries.len() - 1);
    let mut end = start;
    let mut used = 0usize;
    while end < entries.len() {
        let next = rows[end];
        if used > 0 && used.saturating_add(next) > viewport_rows {
            break;
        }
        used += next;
        end += 1;
    }
    if selected_position < start {
        start = selected_position;
        end = selected_position + 1;
        used = rows[selected_position];
        while end < entries.len() && used.saturating_add(rows[end]) <= viewport_rows {
            used += rows[end];
            end += 1;
        }
    } else if selected_position >= end {
        start = selected_position;
        end = selected_position + 1;
        used = rows[selected_position];
        while start > 0 && used.saturating_add(rows[start - 1]) <= viewport_rows {
            start -= 1;
            used += rows[start];
        }
    }
    start..end
}

pub(super) fn row_index_at(area: Rect, state: &AppState, y: u16) -> Option<(usize, usize)> {
    let entries = state.filtered_logs();
    let filtered_indices = state.filtered_log_indices();
    let content_height = area.height.saturating_sub(5) as usize;
    if entries.is_empty() || y < area.y.saturating_add(4) {
        return None;
    }
    let offset = (y - area.y.saturating_add(4)) as usize;
    if offset >= content_height {
        return None;
    }
    let selected_position = state
        .logs
        .selected_entry
        .and_then(|selected| filtered_indices.iter().position(|index| *index == selected))
        .unwrap_or_else(|| entries.len().saturating_sub(1));
    let message_width = table_content_width(area).saturating_sub(35);
    let visible = visible_log_range(
        &entries,
        selected_position,
        state.logs.view_start,
        content_height,
        state.logs.wrap,
        message_width,
        state.profile.is_ascii(),
    );
    if !state.logs.wrap {
        let position = visible.start.saturating_add(offset);
        return (position < visible.end).then(|| (filtered_indices[position], visible.start));
    }
    let mut row = 0usize;
    for position in visible.clone() {
        let rows = log_visual_rows(entries[position], message_width, state.profile.is_ascii())
            .min(content_height);
        if offset < row.saturating_add(rows) {
            return Some((filtered_indices[position], visible.start));
        }
        row = row.saturating_add(rows);
    }
    None
}

pub(super) fn scrollbar_geometry(
    area: Rect,
    state: &AppState,
) -> Option<(Rect, usize, usize, usize)> {
    let entries = state.filtered_logs();
    let content_height = area.height.saturating_sub(5) as usize;
    if entries.len() <= content_height {
        return None;
    }
    let filtered_indices = state.filtered_log_indices();
    let selected_position = state
        .logs
        .selected_entry
        .and_then(|selected| filtered_indices.iter().position(|index| *index == selected))
        .unwrap_or_else(|| entries.len().saturating_sub(1));
    let message_width = table_content_width(area).saturating_sub(35);
    let visible = visible_log_range(
        &entries,
        selected_position,
        state.logs.view_start,
        content_height,
        state.logs.wrap,
        message_width,
        state.profile.is_ascii(),
    );
    let rows = entries
        .iter()
        .map(|entry| {
            log_visual_rows(entry, message_width, state.profile.is_ascii()).min(content_height)
        })
        .collect::<Vec<_>>();
    let total = rows.iter().sum::<usize>();
    let position = rows.iter().take(visible.start).sum::<usize>();
    let rect = Rect::new(
        area.x + area.width.saturating_sub(2),
        area.y.saturating_add(4),
        1,
        area.height.saturating_sub(5),
    );
    Some((rect, total, position, content_height))
}

pub(super) fn format_utc(time: std::time::SystemTime) -> String {
    let Ok(duration) = time.duration_since(std::time::UNIX_EPOCH) else {
        return "—".to_owned();
    };
    let seconds = duration.as_secs();
    let days = seconds / 86_400;
    let day_seconds = seconds % 86_400;
    let (year, month, day) = civil_from_days(days as i64);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        day_seconds / 3_600,
        (day_seconds % 3_600) / 60,
        day_seconds % 60
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_timestamp_format_is_stable() {
        assert_eq!(format_utc(std::time::UNIX_EPOCH), "1970-01-01 00:00:00");
        assert_eq!(
            format_utc(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_120_800)),
            "2026-12-24 14:00:00"
        );
    }
}
