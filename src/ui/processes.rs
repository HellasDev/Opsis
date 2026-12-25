use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::widgets::{Cell, Row, Table};

use crate::app::state::{AppState, ListView};
use crate::core::ProcessState;

use super::theme::{Glyphs, Theme};
use super::widgets::{
    Availability, age_human, availability, bytes_human, message_panel, right_cell,
    sanitize_for_cell, sort_header, state_panel, table_content_width, table_panel_block,
    table_row_capacity, table_scrollbar,
};

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let availability = availability(&state.processes, state.process_caps.list);
    if !matches!(availability, Availability::Value(_, _)) {
        state_panel(frame, area, "Processes", availability, theme, glyphs);
        return;
    }
    let Availability::Value(snapshot, stale) = availability else {
        return;
    };
    if snapshot.items.is_empty() {
        message_panel(
            frame,
            area,
            "Processes",
            "EMPTY",
            "The source answered successfully and reported no processes.",
            theme.muted,
            (theme, glyphs),
        );
        return;
    }

    let rows_data = state.filtered_processes();
    if rows_data.is_empty() {
        message_panel(
            frame,
            area,
            "Processes",
            "NO MATCH",
            &format!("No processes match filter '{}'.", state.filter),
            theme.muted,
            (theme, glyphs),
        );
        return;
    }

    let ascii = state.profile.is_ascii();
    let content_width = table_content_width(area);
    let compact = content_width < 74;
    let capacity = table_row_capacity(area);
    let start = state.list_start(ListView::Processes, rows_data.len(), capacity);
    let visible = start..start.saturating_add(capacity).min(rows_data.len());
    let rows: Vec<Row<'_>> = rows_data
        .iter()
        .enumerate()
        .skip(visible.start)
        .take(visible.len())
        .map(|(index, process)| {
            let selected = index == state.selected.min(rows_data.len() - 1);
            let cpu = process
                .cpu_percent
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|| if ascii { "-" } else { "—" }.to_owned());
            let memory = process
                .memory_rss_bytes
                .map(bytes_human)
                .unwrap_or_else(|| if ascii { "-" } else { "—" }.to_owned());
            let state_word = match process.state {
                ProcessState::Running => "running",
                ProcessState::Sleeping => "sleeping",
                ProcessState::Zombie => "zombie",
                ProcessState::Stopped => "stopped",
                ProcessState::Unknown => "unknown",
            };
            let command = process
                .command
                .as_ref()
                .map(|argv| argv.join(" "))
                .filter(|cmd| !cmd.is_empty())
                .unwrap_or_else(|| process.name.clone());
            let width = content_width.saturating_sub(if compact { 31 } else { 56 });
            let user = sanitize_for_cell(process.user.as_deref().unwrap_or("—"), 12, ascii);
            let command = sanitize_for_cell(&command, width.max(8), ascii);
            let mut cells = vec![
                Cell::from(if selected { glyphs.selected } else { "  " }),
                right_cell(process.pid.to_string()),
            ];
            if !compact {
                cells.push(Cell::from(user));
            }
            cells.push(right_cell(cpu));
            cells.push(right_cell(memory));
            if !compact {
                cells.push(Cell::from(state_word));
            }
            cells.push(Cell::from(command));
            Row::new(cells).style(if selected {
                theme.selected
            } else {
                theme.normal
            })
        })
        .collect();

    let descending = state.process_sort_descending;
    let mut header_cells = vec![
        Cell::from(""),
        right_cell(sort_header(
            "PID",
            state.process_sort == crate::app::state::ProcessSort::Pid,
            descending,
            ascii,
        )),
    ];
    if !compact {
        header_cells.push(Cell::from("USER"));
    }
    header_cells.push(right_cell(sort_header(
        "CPU%",
        state.process_sort == crate::app::state::ProcessSort::Cpu,
        descending,
        ascii,
    )));
    header_cells.push(right_cell(sort_header(
        "MEMORY",
        state.process_sort == crate::app::state::ProcessSort::Memory,
        descending,
        ascii,
    )));
    if !compact {
        header_cells.push(Cell::from(sort_header(
            "STATE",
            state.process_sort == crate::app::state::ProcessSort::State,
            descending,
            ascii,
        )));
    }
    header_cells.push(Cell::from(sort_header(
        "COMMAND",
        state.process_sort == crate::app::state::ProcessSort::Name,
        descending,
        ascii,
    )));
    let header = Row::new(header_cells).style(theme.title);
    let widths: Vec<Constraint> = if compact {
        vec![
            Constraint::Length(2),
            Constraint::Length(7),
            Constraint::Length(7),
            Constraint::Length(11),
            Constraint::Min(20),
        ]
    } else {
        vec![
            Constraint::Length(2),
            Constraint::Length(7),
            Constraint::Length(13),
            Constraint::Length(7),
            Constraint::Length(11),
            Constraint::Length(10),
            Constraint::Min(18),
        ]
    };
    let sep = glyphs.separator;
    let title = format!(
        "Processes{sep}rows {}-{} of {}",
        visible.start + 1,
        visible.end,
        rows_data.len()
    );
    let mut block = table_panel_block(title, theme, glyphs);
    if snapshot.skipped_items > 0 || stale.is_some() || !state.filter.is_empty() {
        let note = if let Some(error) = stale {
            format!(
                "stale{sep}last good {}{sep}{error}",
                age_human(state.processes.last_success_mono)
            )
        } else if snapshot.skipped_items > 0 {
            format!("partial{sep}{} unreadable", snapshot.skipped_items)
        } else {
            format!("filter: {}", state.filter)
        };
        block = block.title_bottom(ratatui::text::Line::styled(
            format!(
                " {} ",
                sanitize_for_cell(&note, area.width.saturating_sub(4) as usize, ascii)
            ),
            if stale.is_some() {
                theme.stale
            } else {
                theme.muted
            },
        ));
    }
    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .column_spacing(1);
    frame.render_widget(table, area);
    table_scrollbar(
        frame,
        area,
        rows_data.len(),
        visible.start,
        visible.len(),
        theme,
    );
}
