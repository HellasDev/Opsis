use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::widgets::{Cell, Row, Table};

use crate::app::state::{AppState, ListView, StorageMode, StorageSort};

use super::theme::{Glyphs, Theme};
use super::widgets::{
    Availability, age_human, availability, bytes_human, message_panel, right_cell,
    sanitize_for_cell, sort_header, state_panel, table_content_width, table_panel_block,
    table_row_capacity, table_scrollbar,
};

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let availability = availability(&state.storage, state.storage_caps.filesystems);
    if !matches!(availability, Availability::Value(_, _)) {
        state_panel(frame, area, "Storage", availability, theme, glyphs);
        return;
    }
    let Availability::Value(snapshot, stale) = availability else {
        return;
    };
    let rows_data = state.filtered_storage();
    if rows_data.is_empty() {
        let (label, message) = if snapshot.items.is_empty() {
            ("EMPTY", "The source reported no mounted filesystems.")
        } else {
            ("NO MATCH", "No filesystems match this mode and filter.")
        };
        message_panel(
            frame,
            area,
            "Storage",
            label,
            message,
            theme.muted,
            (theme, glyphs),
        );
        return;
    }
    let ascii = state.profile.is_ascii();
    let sep = glyphs.separator;
    let dash = if ascii { "-" } else { "—" };
    let capacity = table_row_capacity(area);
    let start = state.list_start(ListView::Storage, rows_data.len(), capacity);
    let visible = start..start.saturating_add(capacity).min(rows_data.len());
    let content_width = table_content_width(area);
    let compact = content_width < 68;
    let mount_width = if compact {
        content_width.saturating_sub(31).max(12)
    } else {
        content_width.saturating_sub(57).max(12)
    };
    let rows: Vec<Row<'_>> = rows_data
        .iter()
        .enumerate()
        .skip(visible.start)
        .take(visible.len())
        .map(|(index, fs)| {
            let selected = index == state.selected.min(rows_data.len() - 1);
            let mount = fs.mount_point.to_string_lossy();
            let kind = match fs.kind {
                crate::core::FileSystemKind::Local => "local",
                crate::core::FileSystemKind::Remote => "remote",
                crate::core::FileSystemKind::Pseudo => "pseudo",
                crate::core::FileSystemKind::Unknown => "unknown",
            };
            let (capacity, usage) = match (fs.total_bytes, fs.used_bytes) {
                (Some(total), Some(used)) => (
                    format!("{} / {}", bytes_human(used), bytes_human(total)),
                    format!("{:.1}%", used as f64 / total.max(1) as f64 * 100.0),
                ),
                (Some(total), None) => (format!("? / {}", bytes_human(total)), dash.to_owned()),
                _ => (dash.to_owned(), dash.to_owned()),
            };
            let flags = match fs.is_read_only {
                Some(true) => "ro",
                _ if fs.kind == crate::core::FileSystemKind::Remote => "remote",
                _ => "",
            };
            let mut cells = vec![
                Cell::from(if selected { glyphs.selected } else { "  " }),
                Cell::from(sanitize_for_cell(&mount, mount_width, ascii)),
            ];
            if !compact {
                cells.push(Cell::from(sanitize_for_cell(
                    fs.fs_type.as_deref().unwrap_or(dash),
                    7,
                    ascii,
                )));
                cells.push(Cell::from(kind));
            }
            cells.push(right_cell(capacity));
            cells.push(right_cell(usage));
            if !compact {
                cells.push(Cell::from(flags));
            }
            Row::new(cells).style(if selected {
                theme.selected
            } else {
                theme.normal
            })
        })
        .collect();
    let descending = state.storage_sort_descending;
    let mut header_cells = vec![
        String::new(),
        sort_header(
            "MOUNT",
            state.storage_sort == StorageSort::Mount,
            descending,
            ascii,
        ),
    ];
    if !compact {
        header_cells.extend([
            sort_header(
                "TYPE",
                state.storage_sort == StorageSort::FileSystem,
                descending,
                ascii,
            ),
            sort_header(
                "CLASS",
                state.storage_sort == StorageSort::Class,
                descending,
                ascii,
            ),
        ]);
    }
    header_cells.extend([
        "USED / TOTAL".to_owned(),
        sort_header(
            "USE",
            state.storage_sort == StorageSort::Usage,
            descending,
            ascii,
        ),
    ]);
    if !compact {
        header_cells.push(sort_header(
            "FLAGS",
            state.storage_sort == StorageSort::ReadOnly,
            descending,
            ascii,
        ));
    }
    let header = Row::new(header_cells.into_iter().map(Cell::from)).style(theme.title);
    let mut widths = vec![
        Constraint::Length(2),
        Constraint::Length(mount_width as u16),
    ];
    if !compact {
        widths.extend([Constraint::Length(7), Constraint::Length(7)]);
    }
    widths.extend([
        Constraint::Length(if compact { 20 } else { 21 }),
        Constraint::Length(6),
    ]);
    if !compact {
        widths.push(Constraint::Length(8));
    }
    let mode = match state.storage_mode {
        StorageMode::Capacity => "capacity",
        StorageMode::AllMounts => "all mounts",
    };
    let mut block = table_panel_block(
        format!(
            "Storage{sep}{mode}{sep}rows {}-{} of {}",
            visible.start + 1,
            visible.end,
            rows_data.len()
        ),
        theme,
        glyphs,
    );
    if let Some(error) = stale {
        block = block.title_bottom(ratatui::text::Line::styled(
            format!(
                " stale{sep}last good {}{sep}{error} ",
                age_human(state.storage.last_success_mono)
            ),
            theme.stale,
        ));
    }
    frame.render_widget(
        Table::new(rows, widths)
            .header(header)
            .block(block)
            .column_spacing(1),
        area,
    );
    table_scrollbar(
        frame,
        area,
        rows_data.len(),
        visible.start,
        visible.len(),
        theme,
    );
}
