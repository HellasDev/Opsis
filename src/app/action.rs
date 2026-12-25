use super::state::{AppState, Overlay, Tab};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    SelectTab(Tab),
    NextTab,
    PreviousTab,
    Move(isize),
    Page(i8),
    First,
    Last,
    Refresh,
    Help,
    GoTo,
    BeginFilter,
    InputFilter(char),
    BackspaceFilter,
    FinishFilter,
    CancelFilter,
    ClearFilter,
    NetworkModeNext,
    StorageModeToggle,
    LogFollowToggle,
    LogWrapToggle,
    OpenLogSources,
    LogSourceMove(isize),
    LogSourceAccept,
    LogSourceCancel,
    OpenLogEntryDetails,
    OpenAttentionItem,
    OpenAttentionDetails,
    InspectorMove(isize),
    InspectorScroll(isize),
    InspectorAccept,
    RequestKill,
    RequestTerminate,
    ConfirmKill,
    ConfirmTerminate,
    CancelKill,
    CancelTerminate,
    OpenSort,
    SortMove(isize),
    SortAccept,
    SortReverse,
    SortCancel,
    OpenProcessDetails,
    OpenInterfaceDetails,
    OpenSocketDetails,
    OpenStorageDetails,
    OpenServiceDetails,
    CloseOverlay,
    ConfirmServiceAction,
    CancelServiceAction,
    GoToInput(char),
    GoToBackspace,
    GoToMove(isize),
    GoToAccept,
}

pub fn apply(state: &mut AppState, action: Action, row_count: usize) {
    match action {
        Action::Quit => state.should_quit = true,
        Action::SelectTab(tab) => {
            state.overlay = None;
            state.set_tab(tab);
        }
        Action::NextTab => cycle_tab(state, 1),
        Action::PreviousTab => cycle_tab(state, -1),
        Action::Move(delta) => {
            let goto_count = match &state.overlay {
                Some(Overlay::GoTo { .. }) => Some(go_to_destinations(state).len()),
                _ => None,
            };
            if let Some(count) = goto_count {
                let Some(Overlay::GoTo { selected, .. }) = &mut state.overlay else {
                    return;
                };
                *selected = move_index(*selected, delta, count);
            } else if is_inspector_overlay(&state.overlay) {
                state.inspector_move(delta);
            } else if state.tab == Tab::Logs {
                let filtered = state.filtered_log_indices();
                state.logs.move_selection(delta, &filtered);
            } else {
                state.move_selection(delta, row_count);
            }
        }
        Action::Page(direction) => {
            let step = if direction.is_negative() { -10 } else { 10 };
            let goto_count = match &state.overlay {
                Some(Overlay::GoTo { .. }) => Some(go_to_destinations(state).len()),
                _ => None,
            };
            if let Some(count) = goto_count {
                let Some(Overlay::GoTo { selected, .. }) = &mut state.overlay else {
                    return;
                };
                *selected = move_index(*selected, step, count);
            } else if is_inspector_overlay(&state.overlay) {
                state.inspector_move(if direction.is_negative() { -10 } else { 10 });
            } else if state.tab == Tab::Logs {
                let step = if direction.is_negative() { -10 } else { 10 };
                let filtered = state.filtered_log_indices();
                state.logs.move_selection(step, &filtered);
            } else {
                state.move_selection(step, row_count);
            }
        }
        Action::First => {
            if let Some(Overlay::GoTo { selected, .. }) = &mut state.overlay {
                *selected = 0;
            } else if is_inspector_overlay(&state.overlay) {
                state.inspector_move(-128);
            } else if state.tab == Tab::Logs {
                let filtered = state.filtered_log_indices();
                state.logs.jump_to_oldest(&filtered);
            } else {
                state.selected = 0;
            }
        }
        Action::Last => {
            let goto_count = match &state.overlay {
                Some(Overlay::GoTo { .. }) => Some(go_to_destinations(state).len()),
                _ => None,
            };
            if let Some(count) = goto_count {
                let Some(Overlay::GoTo { selected, .. }) = &mut state.overlay else {
                    return;
                };
                *selected = count.saturating_sub(1);
            } else if is_inspector_overlay(&state.overlay) {
                state.inspector_move(128);
            } else if state.tab == Tab::Logs {
                if !state.logs.following {
                    state.logs.paused_view_end =
                        state.logs.page.value.as_ref().map(|entries| entries.len());
                }
                let filtered = state.filtered_log_indices();
                state.logs.jump_to_tail(&filtered);
            } else {
                state.selected = row_count.saturating_sub(1);
            }
        }
        Action::Refresh => {
            state.notice = Some("Refresh requested".to_owned());
        }
        Action::Help => toggle_help(state),
        Action::GoTo => {
            if matches!(state.overlay, Some(Overlay::GoTo { .. })) {
                state.overlay = None;
            } else {
                state.overlay = Some(Overlay::GoTo {
                    query: String::new(),
                    selected: 0,
                });
            }
        }
        Action::BeginFilter => state.begin_filter(),
        Action::InputFilter(c) => {
            state.filter.push(c);
            state.selected = 0;
            if state.tab == Tab::Logs {
                state.select_last_filtered_log();
            }
        }
        Action::BackspaceFilter => {
            state.filter.pop();
            state.selected = 0;
            if state.tab == Tab::Logs {
                state.select_last_filtered_log();
            }
        }
        Action::FinishFilter => state.finish_filter(),
        Action::CancelFilter => {
            state.cancel_filter();
            if state.tab == Tab::Logs {
                state.select_last_filtered_log();
            }
        }
        Action::ClearFilter => {
            state.clear_filter();
            if state.tab == Tab::Logs {
                state.select_last_filtered_log();
            }
        }
        Action::NetworkModeNext => {
            state.network_mode = state.network_mode.next();
            state.network_sort = if state.network_mode == super::state::NetworkMode::Interfaces {
                super::state::NetworkSort::Name
            } else {
                super::state::NetworkSort::Protocol
            };
            state.network_sort_descending = false;
            state.selected = 0;
        }
        Action::StorageModeToggle => {
            state.storage_mode = state.storage_mode.toggle();
            state.selected = 0;
        }
        Action::LogFollowToggle => {
            if state.logs.following {
                state.logs.pause_here();
            } else {
                state.log_sort = super::state::LogSort::NativeOrder;
                state.log_sort_descending = false;
                state.logs.resume();
                state.logs.view_start = usize::MAX;
                state.select_last_filtered_log();
            }
        }
        Action::LogWrapToggle => state.logs.wrap = !state.logs.wrap,
        Action::OpenLogSources => {
            if state.tab == Tab::Logs
                && let Some(sources) = &state.logs.sources.value
                && !sources.is_empty()
            {
                state.overlay = Some(Overlay::LogSources {
                    selected: state
                        .logs
                        .selected_source
                        .unwrap_or(0)
                        .min(sources.len() - 1),
                });
            }
        }
        Action::LogSourceMove(delta) => {
            let count = state.logs.sources.value.as_ref().map_or(0, Vec::len);
            if count > 0
                && let Some(Overlay::LogSources { selected }) = &mut state.overlay
            {
                *selected = (*selected as isize + delta).clamp(0, count as isize - 1) as usize;
            }
        }
        Action::LogSourceAccept => {
            if let Some(Overlay::LogSources { selected }) = state.overlay.take() {
                state.logs.select_source(selected);
            }
        }
        Action::LogSourceCancel => {
            if matches!(state.overlay, Some(Overlay::LogSources { .. })) {
                state.overlay = None;
            }
        }
        Action::OpenLogEntryDetails => {
            if state.tab == Tab::Logs
                && let Some(entry) = state.selected_log_entry()
            {
                state.overlay = Some(Overlay::LogEntryDetails {
                    source_label: state.selected_log_source_label(),
                    entry,
                    ui: Default::default(),
                });
            }
        }
        Action::OpenAttentionItem => {
            if state.tab == Tab::Overview {
                state.open_attention_item(state.selected);
            }
        }
        Action::OpenAttentionDetails => {
            if state.tab == Tab::Overview
                && let Some(item) = state.attention_report().issues.get(state.selected).cloned()
            {
                state.overlay = Some(Overlay::AttentionDetails {
                    item,
                    ui: Default::default(),
                });
            }
        }
        Action::InspectorMove(delta) => state.inspector_move(delta),
        Action::InspectorScroll(delta) => state.inspector_scroll(delta),
        Action::InspectorAccept => {}
        Action::RequestKill
        | Action::RequestTerminate
        | Action::ConfirmKill
        | Action::ConfirmTerminate => {}
        Action::CancelKill => {
            if matches!(state.overlay, Some(Overlay::ConfirmKill { .. })) {
                state.overlay = None;
                state.notice = Some("Kill cancelled".to_owned());
            }
        }
        Action::CancelTerminate => {
            if matches!(state.overlay, Some(Overlay::ConfirmTerminate { .. })) {
                state.overlay = None;
                state.notice = Some("Graceful termination cancelled".to_owned());
            }
        }
        Action::OpenSort => {
            if !state.sort_options().is_empty() {
                state.overlay = Some(Overlay::Sort {
                    selected: state.sort_option_index(),
                });
            }
        }
        Action::SortMove(delta) => {
            let count = state.sort_options().len();
            if let Some(Overlay::Sort { selected }) = &mut state.overlay {
                *selected = (*selected as isize + delta).clamp(0, count.saturating_sub(1) as isize)
                    as usize;
            }
        }
        Action::SortAccept => {
            let choice = match &state.overlay {
                Some(Overlay::Sort { selected }) => Some(*selected),
                _ => None,
            };
            if let Some(choice) = choice {
                state.apply_sort_choice(choice);
                state.overlay = None;
            }
        }
        Action::SortReverse => {
            state.reverse_sort_direction();
        }
        Action::SortCancel => {
            if matches!(state.overlay, Some(Overlay::Sort { .. })) {
                state.overlay = None;
            }
        }
        Action::OpenProcessDetails => {
            if state.tab == Tab::Processes
                && let Some(process) = state.selected_process_info()
            {
                state.overlay = Some(Overlay::ProcessDetails {
                    process,
                    ui: Default::default(),
                });
            }
        }
        Action::OpenInterfaceDetails => {
            if state.tab == Tab::Network
                && state.network_mode == super::state::NetworkMode::Interfaces
                && let Some(interface) = state.selected_interface_info()
            {
                state.overlay = Some(Overlay::InterfaceDetails {
                    interface,
                    ui: Default::default(),
                });
            }
        }
        Action::OpenSocketDetails => {
            if state.tab == Tab::Network
                && state.network_mode != super::state::NetworkMode::Interfaces
                && let Some(socket) = state.selected_socket_info()
            {
                state.overlay = Some(Overlay::SocketDetails {
                    socket,
                    ui: Default::default(),
                });
            }
        }
        Action::OpenStorageDetails => {
            if state.tab == Tab::Storage
                && let Some(filesystem) = state.selected_storage_info()
            {
                state.overlay = Some(Overlay::StorageDetails {
                    filesystem,
                    ui: Default::default(),
                });
            }
        }
        Action::OpenServiceDetails => {
            if state.tab == Tab::Services
                && let Some(service) = state.selected_service_info()
            {
                state.overlay = Some(Overlay::ServiceDetails {
                    service,
                    ui: Default::default(),
                });
            }
        }
        Action::CloseOverlay => {
            if matches!(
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
                state.overlay = None;
            }
        }
        Action::ConfirmServiceAction => {}
        Action::CancelServiceAction => {
            if matches!(state.overlay, Some(Overlay::ConfirmServiceAction { .. })) {
                state.overlay = None;
                state.notice = Some("Service action cancelled".to_owned());
            }
        }
        Action::GoToInput(c) => {
            if let Some(Overlay::GoTo { query, selected }) = &mut state.overlay {
                query.push(c);
                *selected = 0;
            }
        }
        Action::GoToBackspace => {
            if let Some(Overlay::GoTo { query, selected }) = &mut state.overlay {
                query.pop();
                *selected = 0;
            }
        }
        Action::GoToMove(delta) => {
            let count = go_to_destinations(state).len();
            if let Some(Overlay::GoTo { selected, .. }) = &mut state.overlay {
                *selected = move_index(*selected, delta, count);
            }
        }
        Action::GoToAccept => accept_go_to(state),
    }
}

fn cycle_tab(state: &mut AppState, direction: isize) {
    let current = Tab::ALL
        .iter()
        .position(|tab| *tab == state.tab)
        .unwrap_or(0) as isize;
    let count = Tab::ALL.len() as isize;
    let next = (current + direction).rem_euclid(count) as usize;
    state.overlay = None;
    state.set_tab(Tab::ALL[next]);
}

fn toggle_help(state: &mut AppState) {
    state.overlay = match state.overlay {
        Some(Overlay::Help { .. }) => None,
        _ => Some(Overlay::Help { scroll: 0 }),
    };
}

fn move_index(selected: usize, delta: isize, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        (selected as isize + delta).clamp(0, count.saturating_sub(1) as isize) as usize
    }
}

fn is_inspector_overlay(overlay: &Option<Overlay>) -> bool {
    matches!(
        overlay,
        Some(
            Overlay::ProcessDetails { .. }
                | Overlay::InterfaceDetails { .. }
                | Overlay::SocketDetails { .. }
                | Overlay::StorageDetails { .. }
                | Overlay::ServiceDetails { .. }
                | Overlay::AttentionDetails { .. }
                | Overlay::LogEntryDetails { .. }
        )
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToDestination {
    Tab(Tab),
    LogSource(usize),
}

impl GoToDestination {
    pub fn label(&self, state: &AppState) -> String {
        match self {
            Self::Tab(tab) => tab.label().to_owned(),
            Self::LogSource(index) => state
                .logs
                .sources
                .value
                .as_ref()
                .and_then(|sources| sources.get(*index))
                .map(|source| format!("Logs / {}", source.label))
                .unwrap_or_else(|| "Logs".to_owned()),
        }
    }
}

pub fn go_to_destinations(state: &AppState) -> Vec<GoToDestination> {
    let query = match &state.overlay {
        Some(Overlay::GoTo { query, .. }) => query,
        _ => return Vec::new(),
    };
    let needle = query.to_lowercase();
    let mut items: Vec<_> = Tab::ALL
        .into_iter()
        .filter(|tab| needle.is_empty() || tab.label().to_lowercase().contains(&needle))
        .map(GoToDestination::Tab)
        .collect();
    if let Some(sources) = &state.logs.sources.value {
        items.extend(
            sources
                .iter()
                .enumerate()
                .filter(|(_, source)| {
                    needle.is_empty() || source.label.to_lowercase().contains(&needle)
                })
                .map(|(index, _)| GoToDestination::LogSource(index)),
        );
    }
    items
}

fn accept_go_to(state: &mut AppState) {
    let destination = go_to_destinations(state);
    let selected = match &state.overlay {
        Some(Overlay::GoTo { selected, .. }) => *selected,
        _ => return,
    };
    if let Some(destination) = destination.get(selected).cloned() {
        state.overlay = None;
        match destination {
            GoToDestination::Tab(tab) => state.set_tab(tab),
            GoToDestination::LogSource(index) => {
                state.set_tab(Tab::Logs);
                state.logs.select_source(index);
            }
        }
    }
}
