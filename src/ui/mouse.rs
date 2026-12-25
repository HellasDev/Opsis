use ratatui::layout::Rect;

use crate::app::state::{AppState, Overlay, Tab};

use super::layout;
use super::{logs, overview};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollArea {
    Table,
    Logs,
    Attention,
    Inspector,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollbarHit {
    pub area: ScrollArea,
    pub track_y: u16,
    pub track_height: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowHit {
    Primary(usize),
    Log { index: usize, view_start: usize },
    Attention(usize),
}

pub fn inspector_action_at(area: Rect, state: &AppState, x: u16, y: u16) -> Option<usize> {
    let (inner, menu, _) = inspector_regions(area, state)?;
    if !contains(inner, x, y) || y < menu.y.saturating_add(2) {
        return None;
    }
    let index = (y - menu.y.saturating_add(2)) as usize;
    (index < state.inspector_actions().len()).then_some(index)
}

pub fn scrollbar_at(area: Rect, state: &AppState, x: u16, y: u16) -> Option<ScrollbarHit> {
    if let Some((_, _, detail)) = inspector_regions(area, state) {
        let rect = Rect::new(
            detail.x + detail.width.saturating_sub(1),
            detail.y,
            1,
            detail.height,
        );
        return contains(rect, x, y).then_some(ScrollbarHit {
            area: ScrollArea::Inspector,
            track_y: rect.y,
            track_height: rect.height,
        });
    }
    if matches!(state.overlay, Some(Overlay::Help { .. }))
        && let Some((rect, _, _)) = super::help_scrollbar_geometry(area)
    {
        return contains(rect, x, y).then_some(ScrollbarHit {
            area: ScrollArea::Help,
            track_y: rect.y,
            track_height: rect.height,
        });
    }
    if state.overlay.is_some() {
        return None;
    }
    let areas = layout::screen_areas(area, state)?;
    let content = layout::content_area(areas, state);
    let geometry = match state.tab {
        Tab::Overview => overview::attention_scrollbar_geometry(content, state),
        Tab::Logs => logs::scrollbar_geometry(content, state),
        _ => table_scrollbar_geometry(content, state),
    }?;
    let (rect, total, _, viewport) = geometry;
    if total <= viewport {
        return None;
    }
    let area_kind = match state.tab {
        Tab::Overview => ScrollArea::Attention,
        Tab::Logs => ScrollArea::Logs,
        _ => ScrollArea::Table,
    };
    contains(rect, x, y).then_some(ScrollbarHit {
        area: area_kind,
        track_y: rect.y,
        track_height: rect.height,
    })
}

pub fn row_at(area: Rect, state: &AppState, x: u16, y: u16) -> Option<RowHit> {
    if state.overlay.is_some() || state.filter_editing {
        return None;
    }
    let areas = layout::screen_areas(area, state)?;
    let content = layout::content_area(areas, state);
    if x < content.x || x >= content.x + content.width.saturating_sub(2) {
        return None;
    }
    match state.tab {
        Tab::Overview => {
            let (rect, total, start, capacity) =
                overview::attention_scrollbar_geometry(content, state)?;
            if y < rect.y
                || y >= rect
                    .y
                    .saturating_add(capacity.min(rect.height as usize) as u16)
            {
                return None;
            }
            let index = start + (y - rect.y) as usize;
            (index < total).then_some(RowHit::Attention(index))
        }
        Tab::Logs => logs::row_index_at(content, state, y)
            .map(|(index, view_start)| RowHit::Log { index, view_start }),
        _ => {
            let capacity = content.height.saturating_sub(4).max(1) as usize;
            let total = state.active_row_count();
            if y < content.y.saturating_add(3) || y >= content.y.saturating_add(3 + capacity as u16)
            {
                return None;
            }
            let offset = (y - content.y.saturating_add(3)) as usize;
            let view = state.active_list_view()?;
            let start = state.list_start(view, total, capacity);
            let end = start.saturating_add(capacity).min(total);
            let index = start + offset;
            (index < end).then_some(RowHit::Primary(index))
        }
    }
}

fn table_scrollbar_geometry(
    content: Rect,
    state: &AppState,
) -> Option<(Rect, usize, usize, usize)> {
    let capacity = content.height.saturating_sub(4).max(1) as usize;
    let total = state.active_row_count();
    if total <= capacity {
        return None;
    }
    let view = state.active_list_view()?;
    let visible = state.list_start(view, total, capacity);
    let rect = Rect::new(
        content.x + content.width.saturating_sub(2),
        content.y.saturating_add(3),
        1,
        content.height.saturating_sub(4),
    );
    Some((rect, total, visible, capacity))
}

fn inspector_regions(area: Rect, state: &AppState) -> Option<(Rect, Rect, Rect)> {
    if !matches!(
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
        return None;
    }
    let width = area.width.saturating_sub(6).min(88);
    let height = area.height.saturating_sub(4).min(26);
    let rect = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    let inner = Rect::new(
        rect.x.saturating_add(1),
        rect.y.saturating_add(1),
        rect.width.saturating_sub(2),
        rect.height.saturating_sub(2),
    );
    let actions = state.inspector_actions().len();
    let menu_height = (actions as u16 + 2).min(inner.height.saturating_sub(1));
    let detail_height = inner.height.saturating_sub(menu_height).max(1);
    let detail = Rect::new(inner.x, inner.y, inner.width, detail_height);
    let menu = Rect::new(
        inner.x,
        inner.y.saturating_add(detail_height),
        inner.width,
        inner.height.saturating_sub(detail_height),
    );
    Some((inner, menu, detail))
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x
        && y >= rect.y
        && x < rect.x.saturating_add(rect.width)
        && y < rect.y.saturating_add(rect.height)
}
