use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::widgets::{Cell, Row, Table};

use crate::app::state::{AppState, ListView, ServiceSort};
use crate::core::ServiceState;

use super::theme::{Glyphs, Theme};
use super::widgets::{
    Availability, age_human, availability, message_panel, sanitize_for_cell, sort_header,
    state_panel, table_content_width, table_panel_block, table_row_capacity, table_scrollbar,
};

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let availability = availability(&state.services, state.service_caps.list);
    if !matches!(availability, Availability::Value(_, _)) {
        state_panel(frame, area, "Services", availability, theme, glyphs);
        return;
    }
    let Availability::Value(snapshot, stale) = availability else {
        return;
    };
    let rows_data = state.filtered_services();
    if rows_data.is_empty() {
        let (label, message) = if snapshot.items.is_empty() {
            ("EMPTY", "The native service manager reported no services.")
        } else {
            ("NO MATCH", "No services match the current filter.")
        };
        message_panel(
            frame,
            area,
            "Services",
            label,
            message,
            theme.muted,
            (theme, glyphs),
        );
        return;
    }
    let ascii = state.profile.is_ascii();
    let sep = glyphs.separator;
    let capacity = table_row_capacity(area);
    let start = state.list_start(ListView::Services, rows_data.len(), capacity);
    let visible = start..start.saturating_add(capacity).min(rows_data.len());
    let flexible = table_content_width(area).saturating_sub(18);
    let name_width = (flexible * 45 / 100).max(14);
    let detail_width = flexible.saturating_sub(name_width).max(16);
    let rows: Vec<Row<'_>> = rows_data
        .iter()
        .enumerate()
        .skip(visible.start)
        .take(visible.len())
        .map(|(index, service)| {
            let selected = index == state.selected.min(rows_data.len() - 1);
            let (state_word, state_style) = match service.state {
                ServiceState::Active => ("active", theme.success),
                ServiceState::Inactive => ("inactive", theme.muted),
                ServiceState::Failed => ("failed", theme.error),
                ServiceState::Activating => ("activating", theme.warning),
                ServiceState::Deactivating => ("deactivating", theme.warning),
                ServiceState::Unknown => ("unknown", theme.muted),
            };
            let detail = service
                .state_detail
                .as_deref()
                .or(service.description.as_deref())
                .unwrap_or("—");
            Row::new(vec![
                Cell::from(if selected { glyphs.selected } else { "  " }),
                Cell::from(sanitize_for_cell(&service.display_name, name_width, ascii)),
                Cell::from(state_word).style(state_style),
                Cell::from(sanitize_for_cell(detail, detail_width, ascii)),
            ])
            .style(if selected {
                theme.selected
            } else {
                theme.normal
            })
        })
        .collect();
    let header = Row::new(vec![
        Cell::from(""),
        Cell::from(sort_header(
            "SERVICE",
            state.service_sort == ServiceSort::Name,
            state.service_sort_descending,
            ascii,
        )),
        Cell::from(sort_header(
            "STATE",
            state.service_sort == ServiceSort::State,
            state.service_sort_descending,
            ascii,
        )),
        Cell::from(sort_header(
            "DETAIL",
            state.service_sort == ServiceSort::Detail,
            state.service_sort_descending,
            ascii,
        )),
    ])
    .style(theme.title);
    let widths = [
        Constraint::Length(2),
        Constraint::Length(name_width as u16),
        Constraint::Length(13),
        Constraint::Length(detail_width as u16),
    ];
    let mut block = table_panel_block(
        format!(
            "Services{sep}rows {}-{} of {}",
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
                age_human(state.services.last_success_mono)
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
