pub mod action;
pub mod refresh;
pub mod state;

use std::collections::HashMap;
use std::io;
use std::time::{Duration, Instant, SystemTime};

use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use ratatui::layout::Rect;

use crate::config::Config;
use crate::core::{
    ErrorKind, PlatformError, ProcessControlOutcome, ProcessKey, ServiceAction, ServiceState,
    Support,
};
use crate::terminal::{DisplayProfile, TerminalSession};

use crate::ui::layout::ButtonCommand;
use crate::ui::mouse::{RowHit, ScrollArea, ScrollbarHit};
use action::{Action, apply};
use refresh::{CollectorCommand, CollectorEvent, CollectorRuntime, Domain, PlatformFactory};
use state::{
    AppState, DataState, NetworkMode, Overlay, PendingGracefulTermination, PendingServiceAction,
    Tab,
};

pub struct App {
    pub state: AppState,
    runtime: CollectorRuntime,
    due: HashMap<Domain, Instant>,
    last_click: Option<(Instant, u16, u16)>,
    drag_scroll: Option<ScrollbarHit>,
    frame_area: Rect,
}

impl App {
    pub fn new(
        config: Config,
        profile: DisplayProfile,
        factory: PlatformFactory,
    ) -> io::Result<Self> {
        let runtime = CollectorRuntime::start(factory)?;
        let now = Instant::now();
        let due = Domain::ALL
            .into_iter()
            .map(|domain| (domain, now))
            .collect();
        Ok(Self {
            state: AppState::new(config.ui, config.refresh, profile),
            runtime,
            due,
            last_click: None,
            drag_scroll: None,
            frame_area: Rect::default(),
        })
    }

    pub fn run(&mut self, session: &mut TerminalSession) -> io::Result<()> {
        let mut dirty = true;
        loop {
            if dirty {
                let _ = self.tick(Instant::now());
                self.reconcile_active_viewport();
                let state = &self.state;
                let mut drawn_area = Rect::default();
                session.terminal_mut().draw(|frame| {
                    drawn_area = frame.area();
                    crate::ui::draw(frame, state);
                })?;
                self.frame_area = drawn_area;
                dirty = false;
            }
            if self.state.should_quit {
                break;
            }
            if event::poll(Duration::from_millis(100))? {
                match event::read()? {
                    Event::Key(key) => {
                        self.handle_key(key);
                        dirty = true;
                    }
                    Event::Mouse(mouse) => {
                        self.handle_mouse_at(mouse, self.frame_area, Instant::now());
                        dirty = true;
                    }
                    Event::Resize(_, _) => dirty = true,
                    _ => {}
                }
            } else {
                dirty |= self.tick(Instant::now());
            }
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        let action = map_key(&self.state, key);
        if let Some(action) = action {
            if let Action::InspectorScroll(delta) = &action
                && matches!(self.state.overlay, Some(Overlay::Help { .. }))
            {
                let max = crate::ui::help_max_scroll(self.frame_area);
                self.state.help_scroll(*delta, max);
                return;
            }
            if action == Action::RequestKill {
                self.request_kill();
                return;
            }
            if action == Action::ConfirmKill {
                self.confirm_kill();
                return;
            }
            if action == Action::ConfirmTerminate {
                self.confirm_terminate();
                return;
            }
            if action == Action::ConfirmServiceAction {
                self.confirm_service_action();
                return;
            }
            if action == Action::InspectorAccept {
                if self.state.accept_inspector_action() {
                    self.request_refresh(Instant::now());
                }
                return;
            }
            let refresh = action == Action::Refresh;
            let accepted_log_source = action == Action::LogSourceAccept;
            if !refresh {
                self.state.notice = None;
            }
            let rows = self.state.active_row_count();
            apply(&mut self.state, action, rows);
            if refresh {
                self.request_refresh(Instant::now());
            } else if accepted_log_source {
                // A source change invalidates the page and cursor. Do not keep
                // the previous source's refresh cooldown on the new selection.
                self.due.insert(Domain::Logs, Instant::now());
            }
        }
    }

    fn handle_mouse_at(&mut self, event: MouseEvent, area: Rect, now: Instant) {
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.mouse_down(event.column, event.row, area, now);
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(hit) = self.drag_scroll {
                    self.scroll_from_track(hit, event.row, area);
                }
            }
            MouseEventKind::Up(_) => self.drag_scroll = None,
            MouseEventKind::ScrollUp => self.mouse_wheel(-3, area),
            MouseEventKind::ScrollDown => self.mouse_wheel(3, area),
            _ => {}
        }
    }

    fn mouse_down(&mut self, x: u16, y: u16, area: Rect, now: Instant) {
        let Some(screen) = crate::ui::layout::screen_areas(area, &self.state) else {
            return;
        };
        if self.state.overlay.is_none()
            && let Some(index) = crate::ui::layout::tab_index_at(screen.tabs, &self.state, x, y)
            && let Some(tab) = Tab::from_index(index)
        {
            self.drag_scroll = None;
            self.last_click = None;
            apply(&mut self.state, Action::SelectTab(tab), 0);
            return;
        }
        if let Some(command) =
            crate::ui::layout::button_command_at(screen.buttons, &self.state, x, y)
        {
            self.drag_scroll = None;
            self.last_click = None;
            self.run_button(command);
            return;
        }
        if let Some(action) = crate::ui::mouse::inspector_action_at(area, &self.state, x, y) {
            let double = self.click_is_double(x, y, now);
            self.state.select_inspector_action(action);
            if double {
                self.last_click = None;
                self.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            }
            return;
        }
        if let Some(hit) = crate::ui::mouse::scrollbar_at(area, &self.state, x, y) {
            self.drag_scroll = Some(hit);
            self.last_click = None;
            self.scroll_from_track(hit, y, area);
            return;
        }
        self.drag_scroll = None;
        let Some(row) = crate::ui::mouse::row_at(area, &self.state, x, y) else {
            self.last_click = None;
            return;
        };
        let double = self.click_is_double(x, y, now);
        self.apply_row_hit(row);
        if double {
            self.last_click = None;
            self.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        }
    }

    fn click_is_double(&mut self, x: u16, y: u16, now: Instant) -> bool {
        let double = self.last_click.is_some_and(|(at, last_x, last_y)| {
            now.duration_since(at) <= Duration::from_millis(500)
                && last_x.abs_diff(x) <= 2
                && last_y.abs_diff(y) <= 2
        });
        self.last_click = Some((now, x, y));
        double
    }

    fn apply_row_hit(&mut self, row: RowHit) {
        // Persist the viewport that produced the frame before changing its
        // selected row, otherwise a click inside that frame could re-center.
        self.reconcile_active_viewport();
        match row {
            RowHit::Primary(index) | RowHit::Attention(index) => self.state.selected = index,
            RowHit::Log { index, view_start } => {
                self.state.logs.pause_here();
                self.state.logs.view_start = view_start;
                self.state.logs.selected_entry = Some(index);
            }
        }
        self.reconcile_active_viewport();
    }

    fn scroll_from_track(&mut self, hit: ScrollbarHit, row: u16, area: Rect) {
        let offset = row
            .saturating_sub(hit.track_y)
            .min(hit.track_height.saturating_sub(1));
        let denominator = hit.track_height.saturating_sub(1) as usize;
        let numerator = offset as usize;
        match hit.area {
            ScrollArea::Inspector => {
                self.state
                    .set_inspector_scroll_progress(numerator, denominator.saturating_add(1));
            }
            ScrollArea::Help => {
                let max = crate::ui::help_max_scroll(area);
                let position =
                    scaled_position(numerator, denominator, max.saturating_add(1)).min(max);
                self.state.set_help_scroll(position, max);
            }
            ScrollArea::Attention => {
                let total = self.state.attention_report().issues.len();
                let capacity = hit.track_height.max(1) as usize;
                let max_start = total.saturating_sub(capacity);
                let start = scaled_position(numerator, denominator, max_start.saturating_add(1))
                    .min(max_start);
                self.state.set_list_start(
                    crate::app::state::ListView::Attention,
                    start,
                    total,
                    capacity,
                );
                self.state.selected = start
                    .saturating_add(capacity / 2)
                    .min(total.saturating_sub(1));
            }
            ScrollArea::Logs => {
                let filtered = self.state.filtered_log_indices();
                let position = scaled_position(numerator, denominator, filtered.len());
                if let Some(index) = filtered.get(position).copied() {
                    self.state.logs.pause_here();
                    self.state.logs.view_start = position;
                    self.state.logs.selected_entry = Some(index);
                }
            }
            ScrollArea::Table => {
                let Some(screen) = crate::ui::layout::screen_areas(area, &self.state) else {
                    return;
                };
                let content = crate::ui::layout::content_area(screen, &self.state);
                let capacity = content.height.saturating_sub(4).max(1) as usize;
                let total = self.state.active_row_count();
                let max_start = total.saturating_sub(capacity);
                let start = scaled_position(numerator, denominator, max_start.saturating_add(1))
                    .min(max_start);
                if let Some(view) = self.state.active_list_view() {
                    self.state.set_list_start(view, start, total, capacity);
                }
                self.state.selected = if start == 0 {
                    0
                } else if start >= max_start {
                    total.saturating_sub(1)
                } else {
                    (start + capacity / 2).min(total.saturating_sub(1))
                };
            }
        }
    }

    fn mouse_wheel(&mut self, delta: isize, area: Rect) {
        if matches!(
            self.state.overlay,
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
            self.state.inspector_scroll(delta);
            return;
        }
        if self.state.overlay.is_none() {
            let rows = self.state.active_row_count();
            apply(&mut self.state, Action::Move(delta), rows);
            return;
        }
        let key = if delta < 0 {
            KeyCode::Up
        } else {
            KeyCode::Down
        };
        self.handle_key(KeyEvent::new(key, KeyModifiers::NONE));
        let _ = area;
    }

    fn run_button(&mut self, command: ButtonCommand) {
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        match command {
            ButtonCommand::NextTab => self.handle_key(key(KeyCode::Tab)),
            ButtonCommand::MoveDown => self.handle_key(key(KeyCode::Char('j'))),
            ButtonCommand::Open | ButtonCommand::Confirm => self.handle_key(key(KeyCode::Enter)),
            ButtonCommand::Back => self.handle_key(key(KeyCode::Esc)),
            ButtonCommand::Quit => self.state.should_quit = true,
            ButtonCommand::Help => self.handle_key(key(KeyCode::Char('?'))),
            ButtonCommand::Refresh => self.request_refresh(Instant::now()),
            ButtonCommand::Kill => self.request_kill(),
            ButtonCommand::Sort => self.handle_key(key(KeyCode::Char('s'))),
            ButtonCommand::Filter => {
                if !self.state.filter_editing
                    && !matches!(self.state.overlay, Some(Overlay::GoTo { .. }))
                {
                    self.handle_key(key(KeyCode::Char('/')));
                }
            }
            ButtonCommand::Mode => self.handle_key(key(KeyCode::Char('m'))),
            ButtonCommand::Follow => self.handle_key(key(KeyCode::Char('f'))),
            ButtonCommand::Wrap => self.handle_key(key(KeyCode::Char('w'))),
            ButtonCommand::GoTo => self.handle_key(key(KeyCode::Char('g'))),
            ButtonCommand::ScrollDown => self.handle_key(key(KeyCode::PageDown)),
            ButtonCommand::Backspace => self.handle_key(key(KeyCode::Backspace)),
        }
    }

    fn reconcile_active_viewport(&mut self) {
        let Some(areas) = crate::ui::layout::screen_areas(self.frame_area, &self.state) else {
            return;
        };
        if self.state.overlay.is_some() || self.state.tab == Tab::Logs {
            return;
        }
        let content = crate::ui::layout::content_area(areas, &self.state);
        let capacity = if self.state.tab == Tab::Overview {
            crate::ui::overview::attention_scrollbar_geometry(content, &self.state)
                .map(|(_, _, _, capacity)| capacity)
                .unwrap_or(1)
        } else {
            content.height.saturating_sub(4).max(1) as usize
        };
        if let Some(view) = self.state.active_list_view() {
            let total = self.state.active_row_count();
            self.state.reconcile_list_view(view, total, capacity);
        }
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        let changed = self.drain_events() > 0;
        self.schedule(now);
        let expired = self.expire_service_action(now);
        let graceful_expired = self.expire_graceful_termination(now);
        let slow = self.update_slow_request(now);
        changed || expired || graceful_expired || slow
    }

    fn drain_events(&mut self) -> usize {
        let mut count = 0;
        for event in self.runtime.drain() {
            self.apply_event(event, SystemTime::now());
            count += 1;
        }
        count
    }

    fn apply_event(&mut self, event: CollectorEvent, now: SystemTime) {
        match event {
            CollectorEvent::System {
                capabilities,
                result,
            } => {
                self.state.system_caps = capabilities;
                match result {
                    Ok(value) => self.state.system.accepted(value, now),
                    Err(error) => self.state.system.failed(error, now),
                }
            }
            CollectorEvent::Processes {
                capabilities,
                result,
            } => {
                self.state.process_caps = capabilities;
                let selected = self
                    .state
                    .selected_process_info()
                    .map(|process| ProcessKey::from_process(&process));
                match result {
                    Ok(value) => {
                        let captured_at = value.captured_at;
                        self.state.processes.accepted(value, now);
                        self.state.restore_process_selection(selected);
                        self.observe_graceful_termination(captured_at);
                    }
                    Err(error) => self.state.processes.failed(error, now),
                }
            }
            CollectorEvent::ProcessControlCapabilities { capabilities } => {
                self.state.process_control_caps = capabilities;
                self.state.process_control_checked = true;
            }
            CollectorEvent::ProcessKilled {
                capabilities,
                result,
            } => {
                self.state.process_control_caps = capabilities;
                let pending = self.state.process_control_pending.take();
                let label = pending
                    .as_ref()
                    .map(|target| format!("{} ({})", target.name, target.pid))
                    .unwrap_or_else(|| "selected process".to_owned());
                match result {
                    Ok(ProcessControlOutcome::KillSignalSent) => {
                        self.state.graceful_termination_pending = None;
                        self.state.notice = Some(format!("Kill signal sent to {label}"));
                        self.due.insert(Domain::Processes, Instant::now());
                    }
                    Ok(ProcessControlOutcome::TerminateSignalSent) => {
                        self.state.notice =
                            Some(format!("Unexpected graceful outcome for {label}"));
                    }
                    Err(error) => {
                        self.state.notice =
                            Some(format!("Kill failed for {label}: {}", error.message));
                    }
                }
            }
            CollectorEvent::ProcessTerminated {
                capabilities,
                result,
            } => {
                self.state.process_control_caps = capabilities;
                let pending = self.state.process_control_pending.take();
                let label = pending
                    .as_ref()
                    .map(|target| format!("{} ({})", target.name, target.pid))
                    .unwrap_or_else(|| "selected process".to_owned());
                match result {
                    Ok(ProcessControlOutcome::TerminateSignalSent) => {
                        if let Some(target) = pending {
                            self.state.graceful_termination_pending =
                                Some(PendingGracefulTermination {
                                    target,
                                    accepted_at: SystemTime::now(),
                                    accepted_mono: Instant::now(),
                                });
                        }
                        self.state.notice = Some(format!(
                            "Graceful termination sent to {label}; waiting for it to exit"
                        ));
                        self.due.insert(Domain::Processes, Instant::now());
                    }
                    Ok(ProcessControlOutcome::KillSignalSent) => {
                        self.state.notice = Some(format!("Unexpected forced outcome for {label}"));
                    }
                    Err(error) => {
                        self.state.notice = Some(format!(
                            "Graceful termination failed for {label}: {}",
                            error.message
                        ));
                    }
                }
            }
            CollectorEvent::Sockets {
                capabilities,
                result,
            } => {
                self.state.network_caps = capabilities;
                match result {
                    Ok(value) => self.state.sockets.accepted(value, now),
                    Err(error) => self.state.sockets.failed(error, now),
                }
            }
            CollectorEvent::Interfaces {
                capabilities,
                result,
            } => {
                self.state.network_caps = capabilities;
                let selected = self
                    .state
                    .selected_interface_info()
                    .map(|interface| interface.id);
                match result {
                    Ok(value) => {
                        self.state.interfaces.accepted(value, now);
                        self.state.restore_interface_selection(selected);
                    }
                    Err(error) => self.state.interfaces.failed(error, now),
                }
            }
            CollectorEvent::Services {
                capabilities,
                result,
            } => {
                self.state.service_caps = capabilities;
                let selected = self.state.selected_service_info().map(|service| service.id);
                match result {
                    Ok(value) => {
                        let snapshot_time = value.captured_at;
                        self.state.services.accepted(value, now);
                        self.state.restore_service_selection(selected);
                        self.confirm_pending_service(snapshot_time);
                    }
                    Err(error) => self.state.services.failed(error, now),
                }
            }
            CollectorEvent::ServiceControlCapabilities { capabilities } => {
                self.state.service_control_caps = capabilities;
                self.state.service_control_checked = true;
            }
            CollectorEvent::ServiceControlled {
                capabilities,
                result,
            } => {
                self.state.service_control_caps = capabilities;
                match result {
                    Ok(_) => {
                        if let Some(pending) = &mut self.state.service_action_pending {
                            pending.accepted_at = Some(SystemTime::now());
                            pending.accepted_mono = Some(Instant::now());
                            self.state.notice = Some(format!(
                                "{} requested for {}; waiting for confirmation",
                                pending.action.verb(),
                                pending.display_name
                            ));
                            self.due.insert(Domain::Services, Instant::now());
                        }
                    }
                    Err(error) => {
                        let label = self
                            .state
                            .service_action_pending
                            .take()
                            .map(|pending| pending.display_name)
                            .unwrap_or_else(|| "service".to_owned());
                        self.state.notice = Some(format!(
                            "Service action failed for {label}: {}",
                            error.message
                        ));
                    }
                }
            }
            CollectorEvent::Storage {
                capabilities,
                result,
            } => {
                self.state.storage_caps = capabilities;
                let selected = self
                    .state
                    .selected_storage_info()
                    .map(|filesystem| filesystem.id);
                match result {
                    Ok(value) => {
                        self.state.storage.accepted(value, now);
                        self.state.restore_storage_selection(selected);
                    }
                    Err(error) => self.state.storage.failed(error, now),
                }
            }
            CollectorEvent::LogSources {
                capabilities,
                result,
            } => {
                self.state.log_caps = capabilities;
                match result {
                    Ok(sources) => {
                        self.state.logs.accept_sources(sources, now);
                        // Source discovery has its own slow retry interval. Once
                        // it succeeds, the first page for the selected/pending
                        // source is ready immediately rather than inheriting
                        // the remaining source-listing cooldown.
                        self.due.remove(&Domain::Logs);
                    }
                    Err(error) => self.state.logs.sources.failed(error, now),
                }
            }
            CollectorEvent::LogPage {
                source,
                capabilities,
                result,
            } => {
                self.state.log_caps = capabilities;
                let selected_source = self
                    .state
                    .logs
                    .selected_source
                    .and_then(|index| self.state.logs.sources.value.as_ref()?.get(index))
                    .map(|source| &source.id);
                if selected_source != Some(&source) {
                    self.state.logs.page.in_flight_since = None;
                    return;
                }
                if let Err(error) = &result
                    && error.kind == ErrorKind::PermissionDenied
                    && let Some(index) = self.state.logs.selected_source
                {
                    self.state.logs.restricted_sources.insert(index);
                }
                match result {
                    Ok(page) => {
                        if let Some(index) = self.state.logs.selected_source {
                            self.state.logs.restricted_sources.remove(&index);
                        }
                        self.state.logs.accept_page(page, now);
                        if !self.state.filter.is_empty() && self.state.logs.following {
                            self.state.select_last_filtered_log();
                        }
                    }
                    Err(error) => self.state.logs.page.failed(error, now),
                }
            }
            CollectorEvent::Panicked { domain, message } => {
                let error = PlatformError::internal(
                    "collector",
                    format!("{domain:?} worker panicked: {message}"),
                );
                match domain {
                    Domain::System => self.state.system.failed(error, now),
                    Domain::Processes => self.state.processes.failed(error, now),
                    Domain::ProcessControl => {
                        self.state.process_control_pending = None;
                        self.state.process_control_checked = true;
                        self.state.notice = Some(format!("Process control failed: {message}"));
                    }
                    Domain::ServiceControl => {
                        self.state.service_action_pending = None;
                        self.state.service_control_checked = true;
                        self.state.notice = Some(format!("Service control failed: {message}"));
                    }
                    Domain::Network => {
                        if self.state.network_mode == NetworkMode::Interfaces {
                            self.state.interfaces.failed(error, now);
                        } else {
                            self.state.sockets.failed(error, now);
                        }
                    }
                    Domain::Services => self.state.services.failed(error, now),
                    Domain::Storage => self.state.storage.failed(error, now),
                    Domain::Logs => {
                        if self.state.logs.sources.value.is_none() {
                            self.state.logs.sources.failed(error, now);
                        } else {
                            self.state.logs.page.failed(error, now);
                        }
                    }
                }
            }
        }
        self.state.sync_inspector();
    }

    fn schedule(&mut self, now: Instant) {
        // System is always demanded for the header and Overview.
        let system_enabled = sample_allowed(&self.state.system, self.state.system_caps.cpu)
            || [
                self.state.system_caps.memory,
                self.state.system_caps.swap,
                self.state.system_caps.load_average,
            ]
            .into_iter()
            .any(Support::is_available);
        self.schedule_domain(
            Domain::System,
            now,
            self.state.refresh.system_ms,
            system_enabled,
            CollectorCommand::SampleSystem,
            |state, at| state.system.requested(at),
        );

        let overview = self.state.tab == Tab::Overview;
        self.schedule_domain(
            Domain::Processes,
            now,
            self.state.refresh.processes_ms,
            (overview || self.state.tab == Tab::Processes)
                && sample_allowed(&self.state.processes, self.state.process_caps.list),
            CollectorCommand::SampleProcesses,
            |state, at| state.processes.requested(at),
        );

        let want_sockets = (overview
            || (self.state.tab == Tab::Network
                && self.state.network_mode != NetworkMode::Interfaces))
            && sample_allowed(&self.state.sockets, self.state.network_caps.sockets);
        self.schedule_domain(
            Domain::Network,
            now,
            self.state.refresh.network_ms,
            want_sockets,
            CollectorCommand::SampleSockets,
            |state, at| state.sockets.requested(at),
        );
        let want_interfaces = (overview
            || (self.state.tab == Tab::Network
                && self.state.network_mode == NetworkMode::Interfaces))
            && sample_allowed(&self.state.interfaces, self.state.network_caps.interfaces);
        if want_interfaces && self.state.interfaces.in_flight_since.is_none() {
            // Only one Network worker exists. A second mode waits for the first request.
            let worker_free = self.state.sockets.in_flight_since.is_none() || !want_sockets;
            if worker_free && self.state.due_ready(Domain::Network, now, &self.due) {
                self.state.interfaces.requested(now);
                self.runtime
                    .request(Domain::Network, CollectorCommand::SampleInterfaces);
                self.due.insert(
                    Domain::Network,
                    now + Duration::from_millis(self.state.refresh.network_ms),
                );
            }
        }

        self.schedule_domain(
            Domain::Services,
            now,
            self.state.refresh.services_ms,
            (overview || self.state.tab == Tab::Services)
                && sample_allowed(&self.state.services, self.state.service_caps.list),
            CollectorCommand::SampleServices,
            |state, at| state.services.requested(at),
        );
        self.schedule_domain(
            Domain::Storage,
            now,
            self.state.refresh.storage_ms,
            (overview || self.state.tab == Tab::Storage)
                && sample_allowed(&self.state.storage, self.state.storage_caps.filesystems),
            CollectorCommand::SampleStorage,
            |state, at| state.storage.requested(at),
        );

        if !self.state.process_control_checked
            && self.runtime.request(
                Domain::ProcessControl,
                CollectorCommand::QueryProcessControl,
            )
        {
            self.state.process_control_checked = true;
        }
        if !self.state.service_control_checked
            && self.runtime.request(
                Domain::ServiceControl,
                CollectorCommand::QueryServiceControl,
            )
        {
            self.state.service_control_checked = true;
        }
        self.schedule_logs(now);
    }

    fn schedule_domain(
        &mut self,
        domain: Domain,
        now: Instant,
        interval_ms: u64,
        demanded: bool,
        command: CollectorCommand,
        mark: impl FnOnce(&mut AppState, Instant),
    ) {
        if !demanded || !self.state.due_ready(domain, now, &self.due) {
            return;
        }
        mark(&mut self.state, now);
        if self.runtime.request(domain, command) {
            self.due
                .insert(domain, now + Duration::from_millis(interval_ms));
        } else {
            // The worker still has one outstanding job. Clear the local marker;
            // the outstanding job remains represented by the other mode/state.
            self.state.clear_in_flight(domain);
        }
    }

    fn schedule_logs(&mut self, now: Instant) {
        if self.state.tab != Tab::Logs || self.state.logs.sources.in_flight_since.is_some() {
            return;
        }

        let sources_known_unavailable = self.state.logs.sources.last_attempt_at.is_some()
            && self.state.logs.sources.value.is_none()
            && self.state.log_caps.read == Support::Unavailable;
        if sources_known_unavailable {
            return;
        }

        let Some(sources) = &self.state.logs.sources.value else {
            if self.state.due_ready(Domain::Logs, now, &self.due) {
                self.state.logs.sources.requested(now);
                self.runtime
                    .request(Domain::Logs, CollectorCommand::ListLogSources);
                self.due.insert(
                    Domain::Logs,
                    now + Duration::from_millis(self.state.refresh.services_ms),
                );
            }
            return;
        };

        if sources.is_empty()
            || !self.state.logs.following
            || self.state.logs.page.in_flight_since.is_some()
        {
            return;
        }
        if self.state.logs.page.value.is_none()
            && self
                .state
                .logs
                .page
                .error
                .as_ref()
                .is_some_and(|error| error.kind == ErrorKind::PermissionDenied)
        {
            return;
        }
        let Some(index) = self.state.logs.selected_source else {
            return;
        };
        let Some(source) = sources.get(index) else {
            return;
        };
        if !self.state.due_ready(Domain::Logs, now, &self.due) {
            return;
        }
        let command = CollectorCommand::ReadLog {
            source: source.id.clone(),
            after: self.state.logs.cursor.clone(),
            max_lines: if self.state.logs.cursor.is_some() {
                500
            } else {
                200
            },
        };
        self.state.logs.page.requested(now);
        if self.runtime.request(Domain::Logs, command) {
            self.due.insert(
                Domain::Logs,
                now + Duration::from_millis(self.state.refresh.logs_ms),
            );
        } else {
            self.state.logs.page.in_flight_since = None;
        }
    }

    fn request_refresh(&mut self, now: Instant) {
        if self.state.tab == Tab::Logs && self.state.logs.page.value.is_none() {
            // An explicit refresh is the user's request to re-check a source
            // that previously failed. Permission policy still decides the
            // outcome and unattended polling remains stopped if it denies again.
            self.state.logs.page.error = None;
            self.state.logs.page.in_flight_since = None;
        }
        let demands: &[Domain] = match self.state.tab {
            Tab::Overview => &[
                Domain::System,
                Domain::Processes,
                Domain::Network,
                Domain::Services,
                Domain::Storage,
            ],
            Tab::Processes => &[Domain::Processes],
            Tab::Network => &[Domain::Network],
            Tab::Services => &[Domain::Services],
            Tab::Storage => &[Domain::Storage],
            Tab::Logs => &[Domain::Logs],
        };
        for domain in demands {
            self.due.insert(*domain, now);
        }
        self.state.notice = Some("Refresh requested".to_owned());
        self.schedule(now);
    }

    fn request_kill(&mut self) {
        if !self.state.process_control_caps.kill.is_available() {
            self.state.notice = Some("Process kill is unavailable on this host".to_owned());
            return;
        }
        let Some(target) = self.state.selected_process_target() else {
            self.state.notice = Some("No process is selected".to_owned());
            return;
        };
        if target.pid == std::process::id() {
            self.state.notice = Some("Opsis will not terminate its own process".to_owned());
            return;
        }
        self.state.overlay = Some(Overlay::ConfirmKill { target });
    }

    fn confirm_kill(&mut self) {
        let Some(Overlay::ConfirmKill { target }) = self.state.overlay.clone() else {
            return;
        };
        if self.state.process_control_pending.is_some() {
            self.state.notice = Some("Another kill request is still in progress".to_owned());
            return;
        }
        if target.pid == std::process::id() {
            self.state.overlay = None;
            self.state.notice = Some("Opsis will not terminate its own process".to_owned());
            return;
        }
        if !self.runtime.request(
            Domain::ProcessControl,
            CollectorCommand::KillProcess {
                target: target.clone(),
            },
        ) {
            self.state.notice = Some("Process control is busy; try again".to_owned());
            return;
        }
        self.state.overlay = None;
        self.state.process_control_pending = Some(target);
        self.state.notice = Some("Sending kill request...".to_owned());
    }

    fn confirm_terminate(&mut self) {
        let Some(Overlay::ConfirmTerminate { target }) = self.state.overlay.clone() else {
            return;
        };
        if self.state.process_control_pending.is_some() {
            self.state.notice =
                Some("Another process control request is still in progress".to_owned());
            return;
        }
        if target.pid == std::process::id() {
            self.state.overlay = None;
            self.state.notice = Some("Opsis will not terminate its own process".to_owned());
            return;
        }
        if !self.runtime.request(
            Domain::ProcessControl,
            CollectorCommand::TerminateProcess {
                target: target.clone(),
            },
        ) {
            self.state.notice = Some("Process control is busy; try again".to_owned());
            return;
        }
        self.state.overlay = None;
        self.state.process_control_pending = Some(target);
        self.state.notice = Some("Sending graceful termination request...".to_owned());
    }

    fn confirm_service_action(&mut self) {
        let Some(Overlay::ConfirmServiceAction { service, action }) = self.state.overlay.clone()
        else {
            return;
        };
        if self.state.service_action_pending.is_some() {
            self.state.notice = Some("Another service action is still in progress".to_owned());
            return;
        }
        if !self.runtime.request(
            Domain::ServiceControl,
            CollectorCommand::ControlService {
                target: service.id.clone(),
                action,
            },
        ) {
            self.state.notice = Some("Service control is busy; try again".to_owned());
            return;
        }
        self.state.overlay = None;
        self.state.service_action_pending = Some(PendingServiceAction {
            target: service.id,
            display_name: service.display_name.clone(),
            action,
            submitted_mono: Instant::now(),
            accepted_at: None,
            accepted_mono: None,
            left_prior_state: false,
        });
        self.state.notice = Some(format!(
            "Sending {} request for {}...",
            action.verb(),
            service.display_name
        ));
    }

    fn confirm_pending_service(&mut self, snapshot_time: SystemTime) {
        let Some(pending) = &mut self.state.service_action_pending else {
            return;
        };
        let Some(accepted_at) = pending.accepted_at else {
            return;
        };
        if snapshot_time < accepted_at {
            return;
        }
        let observed_state = self.state.services.value.as_ref().and_then(|snapshot| {
            snapshot
                .items
                .iter()
                .find(|service| service.id == pending.target)
                .map(|service| service.state)
        });
        let Some(observed_state) = observed_state else {
            return;
        };
        if pending.action == ServiceAction::Restart && observed_state != ServiceState::Active {
            pending.left_prior_state = true;
        }
        let expected = match pending.action {
            ServiceAction::Start | ServiceAction::Restart => ServiceState::Active,
            ServiceAction::Stop => ServiceState::Inactive,
        };
        let confirmed = observed_state == expected
            && (pending.action != ServiceAction::Restart || pending.left_prior_state);
        if confirmed {
            let done = self
                .state
                .service_action_pending
                .take()
                .expect("pending checked");
            self.state.notice = Some(format!(
                "{} confirmed: {} is now {:?}",
                done.action.verb(),
                done.display_name,
                expected
            ));
        }
    }

    fn observe_graceful_termination(&mut self, captured_at: SystemTime) {
        let Some(pending) = &self.state.graceful_termination_pending else {
            return;
        };
        if captured_at < pending.accepted_at {
            return;
        }
        let still_present = self.state.processes.value.as_ref().is_some_and(|snapshot| {
            snapshot.items.iter().any(|process| {
                process.pid == pending.target.pid
                    && pending
                        .target
                        .start_time
                        .is_none_or(|start| process.start_time == Some(start))
            })
        });
        if !still_present && let Some(done) = self.state.graceful_termination_pending.take() {
            self.state.notice = Some(format!(
                "Graceful termination confirmed: {} ({}) exited",
                done.target.name, done.target.pid
            ));
        }
    }

    fn expire_graceful_termination(&mut self, now: Instant) -> bool {
        let expired = self
            .state
            .graceful_termination_pending
            .as_ref()
            .is_some_and(|pending| {
                now.saturating_duration_since(pending.accepted_mono) >= Duration::from_secs(10)
            });
        if expired && let Some(pending) = self.state.graceful_termination_pending.take() {
            self.state.notice = Some(format!(
                "{} ({}) is still running after graceful termination; choose force kill only if appropriate",
                pending.target.name, pending.target.pid
            ));
        }
        expired
    }

    fn expire_service_action(&mut self, now: Instant) -> bool {
        let expired = self
            .state
            .service_action_pending
            .as_ref()
            .is_some_and(|pending| {
                let since = pending.accepted_mono.unwrap_or(pending.submitted_mono);
                now.duration_since(since) >= Duration::from_secs(45)
            });
        if expired && let Some(pending) = self.state.service_action_pending.take() {
            self.state.notice = Some(format!(
                "Outcome unknown for {} {}; refresh Services before retrying",
                pending.action.verb(),
                pending.display_name
            ));
        }
        expired
    }

    fn update_slow_request(&mut self, now: Instant) -> bool {
        let mut slowest: Option<(&'static str, Duration)> = None;
        let candidates = [
            ("system", self.state.system.in_flight_since),
            ("processes", self.state.processes.in_flight_since),
            ("sockets", self.state.sockets.in_flight_since),
            ("interfaces", self.state.interfaces.in_flight_since),
            ("services", self.state.services.in_flight_since),
            ("storage", self.state.storage.in_flight_since),
            ("log sources", self.state.logs.sources.in_flight_since),
            ("logs", self.state.logs.page.in_flight_since),
        ];
        for (label, started) in candidates {
            let Some(started) = started else {
                continue;
            };
            let elapsed = now.saturating_duration_since(started);
            if elapsed >= Duration::from_secs(3)
                && slowest.is_none_or(|(_, current)| elapsed > current)
            {
                slowest = Some((label, elapsed));
            }
        }
        let next = slowest.map(|(label, elapsed)| {
            format!("{label} slow request · {}s elapsed", elapsed.as_secs())
        });
        let changed = next != self.state.slow_notice;
        self.state.slow_notice = next;
        changed
    }
}

trait SchedulerState {
    fn due_ready(&self, domain: Domain, now: Instant, due: &HashMap<Domain, Instant>) -> bool;
    fn clear_in_flight(&mut self, domain: Domain);
}

impl SchedulerState for AppState {
    fn due_ready(&self, domain: Domain, now: Instant, due: &HashMap<Domain, Instant>) -> bool {
        let due_now = due.get(&domain).is_none_or(|at| now >= *at);
        let free = match domain {
            Domain::System => self.system.in_flight_since.is_none(),
            Domain::Processes => self.processes.in_flight_since.is_none(),
            Domain::ProcessControl => self.process_control_pending.is_none(),
            Domain::ServiceControl => self.service_action_pending.is_none(),
            Domain::Network => {
                self.sockets.in_flight_since.is_none() && self.interfaces.in_flight_since.is_none()
            }
            Domain::Services => self.services.in_flight_since.is_none(),
            Domain::Storage => self.storage.in_flight_since.is_none(),
            Domain::Logs => {
                self.logs.sources.in_flight_since.is_none()
                    && self.logs.page.in_flight_since.is_none()
            }
        };
        due_now && free
    }

    fn clear_in_flight(&mut self, domain: Domain) {
        match domain {
            Domain::System => self.system.in_flight_since = None,
            Domain::Processes => self.processes.in_flight_since = None,
            Domain::ProcessControl => {}
            Domain::ServiceControl => {}
            Domain::Network => {
                self.sockets.in_flight_since = None;
                self.interfaces.in_flight_since = None;
            }
            Domain::Services => self.services.in_flight_since = None,
            Domain::Storage => self.storage.in_flight_since = None,
            Domain::Logs => {
                self.logs.sources.in_flight_since = None;
                self.logs.page.in_flight_since = None;
            }
        }
    }
}

fn sample_allowed<T>(data: &DataState<T>, support: Support) -> bool {
    data.last_attempt_at.is_none() || data.value.is_some() || support.is_available()
}

fn scaled_position(numerator: usize, denominator: usize, count: usize) -> usize {
    if count <= 1 || denominator == 0 {
        0
    } else {
        numerator.min(denominator).saturating_mul(count - 1) / denominator
    }
}

fn map_key(state: &AppState, key: KeyEvent) -> Option<Action> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);
    if ctrl && matches!(key.code, KeyCode::Char('c' | 'C')) {
        return Some(Action::Quit);
    }
    if key.code == KeyCode::Char('q')
        && !state.filter_editing
        && !matches!(state.overlay, Some(Overlay::GoTo { .. }))
    {
        return Some(Action::Quit);
    }

    if state.filter_editing {
        return match key.code {
            KeyCode::Enter => Some(Action::FinishFilter),
            KeyCode::Esc => Some(Action::CancelFilter),
            KeyCode::Backspace => Some(Action::BackspaceFilter),
            KeyCode::Char(c) if !ctrl && !key.modifiers.contains(KeyModifiers::ALT) => {
                Some(Action::InputFilter(c))
            }
            _ => None,
        };
    }

    if matches!(key.code, KeyCode::F(1) | KeyCode::Char('?')) {
        return Some(Action::Help);
    }

    if matches!(state.overlay, Some(Overlay::Help { .. })) {
        return match key.code {
            KeyCode::Esc | KeyCode::F(1) | KeyCode::Char('?') => Some(Action::Help),
            KeyCode::Up | KeyCode::Char('k') => Some(Action::InspectorScroll(-1)),
            KeyCode::Down | KeyCode::Char('j') => Some(Action::InspectorScroll(1)),
            KeyCode::PageUp => Some(Action::InspectorScroll(-8)),
            KeyCode::PageDown => Some(Action::InspectorScroll(8)),
            KeyCode::Home => Some(Action::InspectorScroll(-128)),
            KeyCode::End => Some(Action::InspectorScroll(128)),
            _ => None,
        };
    }

    if matches!(state.overlay, Some(Overlay::ConfirmKill { .. })) {
        return match key.code {
            KeyCode::Enter | KeyCode::Char('y' | 'Y') => Some(Action::ConfirmKill),
            KeyCode::Esc | KeyCode::Char('n' | 'N') => Some(Action::CancelKill),
            _ => None,
        };
    }

    if matches!(state.overlay, Some(Overlay::ConfirmTerminate { .. })) {
        return match key.code {
            KeyCode::Enter | KeyCode::Char('y' | 'Y') => Some(Action::ConfirmTerminate),
            KeyCode::Esc | KeyCode::Char('n' | 'N') => Some(Action::CancelTerminate),
            _ => None,
        };
    }

    if matches!(state.overlay, Some(Overlay::ConfirmServiceAction { .. })) {
        return match key.code {
            KeyCode::Enter | KeyCode::Char('y' | 'Y') => Some(Action::ConfirmServiceAction),
            KeyCode::Esc | KeyCode::Char('n' | 'N') => Some(Action::CancelServiceAction),
            _ => None,
        };
    }

    if matches!(state.overlay, Some(Overlay::Sort { .. })) {
        return match key.code {
            KeyCode::Up | KeyCode::Char('k') => Some(Action::SortMove(-1)),
            KeyCode::Down | KeyCode::Char('j') => Some(Action::SortMove(1)),
            KeyCode::Enter => Some(Action::SortAccept),
            KeyCode::Esc => Some(Action::SortCancel),
            _ => None,
        };
    }

    if matches!(state.overlay, Some(Overlay::LogSources { .. })) {
        return match key.code {
            KeyCode::Up | KeyCode::Char('k') => Some(Action::LogSourceMove(-1)),
            KeyCode::Down | KeyCode::Char('j') => Some(Action::LogSourceMove(1)),
            KeyCode::Enter => Some(Action::LogSourceAccept),
            KeyCode::Esc => Some(Action::LogSourceCancel),
            _ => None,
        };
    }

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
        return match key.code {
            KeyCode::Esc => Some(Action::CloseOverlay),
            KeyCode::Enter => Some(Action::InspectorAccept),
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Left | KeyCode::Char('h') => {
                Some(Action::InspectorMove(-1))
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Right | KeyCode::Char('l') => {
                Some(Action::InspectorMove(1))
            }
            KeyCode::PageUp => Some(Action::InspectorScroll(-10)),
            KeyCode::PageDown => Some(Action::InspectorScroll(10)),
            KeyCode::Home => Some(Action::InspectorScroll(-128)),
            KeyCode::End => Some(Action::InspectorScroll(128)),
            _ => None,
        };
    }

    if matches!(state.overlay, Some(Overlay::GoTo { .. })) {
        return match key.code {
            KeyCode::Esc => Some(Action::GoTo),
            KeyCode::Enter => Some(Action::GoToAccept),
            KeyCode::Backspace => Some(Action::GoToBackspace),
            KeyCode::Up => Some(Action::Move(-1)),
            KeyCode::Down => Some(Action::Move(1)),
            KeyCode::Char('p' | 'P') if ctrl => Some(Action::GoTo),
            KeyCode::Char(c) if !ctrl && !key.modifiers.contains(KeyModifiers::ALT) => {
                Some(Action::GoToInput(c))
            }
            _ => None,
        };
    }

    match key.code {
        KeyCode::Char('q') => Some(Action::Quit),
        KeyCode::Char(c @ '1'..='6') => {
            let index = c.to_digit(10)? as usize - 1;
            Tab::from_index(index).map(Action::SelectTab)
        }
        KeyCode::Tab => Some(Action::NextTab),
        KeyCode::BackTab => Some(Action::PreviousTab),
        KeyCode::F(1) | KeyCode::Char('?') => Some(Action::Help),
        KeyCode::Char('p' | 'P') if ctrl => Some(Action::GoTo),
        KeyCode::Char('g') if !ctrl => Some(Action::GoTo),
        KeyCode::F(5) | KeyCode::Char('r') if !ctrl => Some(Action::Refresh),
        KeyCode::Left | KeyCode::Char('h') => Some(Action::PreviousTab),
        KeyCode::Right | KeyCode::Char('l') => Some(Action::NextTab),
        KeyCode::Up | KeyCode::Char('k') => Some(Action::Move(-1)),
        KeyCode::Down | KeyCode::Char('j') => Some(Action::Move(1)),
        KeyCode::PageUp => Some(Action::Page(-1)),
        KeyCode::PageDown => Some(Action::Page(1)),
        KeyCode::Home => Some(Action::First),
        KeyCode::End => Some(Action::Last),
        KeyCode::Char('f' | 'F') if ctrl => Some(Action::BeginFilter),
        KeyCode::Char('/') if is_list(state.tab) => Some(Action::BeginFilter),
        KeyCode::F(6) if is_sortable(state.tab) && shift => Some(Action::SortReverse),
        KeyCode::F(6) if is_sortable(state.tab) => Some(Action::OpenSort),
        KeyCode::Char('S') if is_sortable(state.tab) => Some(Action::SortReverse),
        KeyCode::Char('s') if is_sortable(state.tab) => Some(Action::OpenSort),
        KeyCode::Enter if state.tab == Tab::Overview && state.active_row_count() > 0 => {
            Some(Action::OpenAttentionDetails)
        }
        KeyCode::Enter if state.tab == Tab::Processes && state.active_row_count() > 0 => {
            Some(Action::OpenProcessDetails)
        }
        KeyCode::Enter
            if state.tab == Tab::Network
                && state.network_mode == NetworkMode::Interfaces
                && state.active_row_count() > 0 =>
        {
            Some(Action::OpenInterfaceDetails)
        }
        KeyCode::Enter
            if state.tab == Tab::Network
                && state.network_mode != NetworkMode::Interfaces
                && state.active_row_count() > 0 =>
        {
            Some(Action::OpenSocketDetails)
        }
        KeyCode::Char('c') if state.tab == Tab::Processes && state.active_row_count() > 0 => {
            Some(Action::RequestKill)
        }
        KeyCode::Enter if state.tab == Tab::Storage && state.active_row_count() > 0 => {
            Some(Action::OpenStorageDetails)
        }
        KeyCode::Enter if state.tab == Tab::Services && state.active_row_count() > 0 => {
            Some(Action::OpenServiceDetails)
        }
        KeyCode::Enter
            if state.tab == Tab::Logs
                && state.logs.selected_entry.is_some()
                && state.active_row_count() > 0 =>
        {
            Some(Action::OpenLogEntryDetails)
        }
        KeyCode::F(2) | KeyCode::Char('m') => match state.tab {
            Tab::Network => Some(Action::NetworkModeNext),
            Tab::Storage => Some(Action::StorageModeToggle),
            Tab::Logs => Some(Action::OpenLogSources),
            _ => None,
        },
        KeyCode::F(3) | KeyCode::Char('f') if state.tab == Tab::Logs => {
            Some(Action::LogFollowToggle)
        }
        KeyCode::F(4) | KeyCode::Char('w') if state.tab == Tab::Logs => Some(Action::LogWrapToggle),
        KeyCode::Esc if !state.filter.is_empty() => Some(Action::ClearFilter),
        _ => None,
    }
}

fn is_list(tab: Tab) -> bool {
    matches!(
        tab,
        Tab::Processes | Tab::Network | Tab::Services | Tab::Storage | Tab::Logs
    )
}

fn is_sortable(tab: Tab) -> bool {
    matches!(
        tab,
        Tab::Processes | Tab::Network | Tab::Services | Tab::Storage | Tab::Logs
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::{AttentionSeverity, ProcessSort};
    use crate::config::{RefreshConfig, StartupTab, UiConfig};
    use crate::core::{
        InterfaceId, InterfaceInfo, PlatformError, ProcessInfo, ProcessState, ServiceId,
        ServiceInfo, ServiceScope, ServiceState, Snapshot, Support,
    };
    use crate::terminal::{CharacterSet, ColorLevel, DisplayProfile};
    use std::time::SystemTime;

    fn app_state() -> AppState {
        let mut state = AppState::new(
            UiConfig {
                startup_tab: StartupTab::Processes,
                ..UiConfig::default()
            },
            RefreshConfig::default(),
            DisplayProfile {
                color: ColorLevel::None,
                characters: CharacterSet::Ascii,
            },
        );
        state.process_caps.list = Support::Supported;
        state.processes.accepted(
            Snapshot::new(
                vec![ProcessInfo {
                    pid: 4242,
                    ppid: None,
                    start_time: None,
                    name: "api".to_owned(),
                    executable: None,
                    command: Some(Vec::new()),
                    user: None,
                    cpu_percent: None,
                    memory_rss_bytes: None,
                    memory_vms_bytes: None,
                    state: ProcessState::Running,
                    threads: None,
                    nice: None,
                }],
                SystemTime::UNIX_EPOCH,
                0,
            ),
            SystemTime::UNIX_EPOCH,
        );
        state
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn c_requests_kill_and_hjkl_arrows_share_navigation_meaning() {
        let mut state = app_state();
        assert_eq!(
            map_key(&state, key(KeyCode::Char('c'))),
            Some(Action::RequestKill)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('j'))),
            Some(Action::Move(1))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('k'))),
            Some(Action::Move(-1))
        );
        assert_eq!(map_key(&state, key(KeyCode::Up)), Some(Action::Move(-1)));
        assert_eq!(map_key(&state, key(KeyCode::Down)), Some(Action::Move(1)));
        assert_eq!(
            map_key(&state, key(KeyCode::Char('h'))),
            Some(Action::PreviousTab)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Left)),
            Some(Action::PreviousTab)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('l'))),
            Some(Action::NextTab)
        );
        assert_eq!(map_key(&state, key(KeyCode::Right)), Some(Action::NextTab));
        assert_eq!(
            map_key(&state, key(KeyCode::Char('s'))),
            Some(Action::OpenSort)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('a'))),
            None,
            "the removed duplicate action-menu shortcut must have no binding"
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('S'))),
            Some(Action::SortReverse)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Enter)),
            Some(Action::OpenProcessDetails)
        );
        state.set_tab(Tab::Overview);
        assert_eq!(map_key(&state, key(KeyCode::Char('c'))), None);
    }

    #[test]
    fn non_latin_letters_keep_layout_independent_controls_available() {
        let mut state = app_state();
        for letter in ['α', 'λ', 'κ', 'σ'] {
            assert_eq!(map_key(&state, key(KeyCode::Char(letter))), None);
        }
        assert_eq!(map_key(&state, key(KeyCode::Tab)), Some(Action::NextTab));
        assert_eq!(
            map_key(&state, key(KeyCode::BackTab)),
            Some(Action::PreviousTab)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Enter)),
            Some(Action::OpenProcessDetails)
        );
        assert_eq!(map_key(&state, key(KeyCode::Esc)), None);
        assert_eq!(map_key(&state, key(KeyCode::F(1))), Some(Action::Help));
        assert_eq!(map_key(&state, key(KeyCode::F(5))), Some(Action::Refresh));
        assert_eq!(map_key(&state, key(KeyCode::F(6))), Some(Action::OpenSort));
        assert_eq!(
            map_key(&state, KeyEvent::new(KeyCode::F(6), KeyModifiers::SHIFT),),
            Some(Action::SortReverse)
        );
        assert_eq!(
            map_key(
                &state,
                KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL)
            ),
            Some(Action::BeginFilter)
        );
        assert_eq!(
            map_key(
                &state,
                KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL)
            ),
            Some(Action::GoTo)
        );
        state.set_tab(Tab::Network);
        assert_eq!(
            map_key(&state, key(KeyCode::F(2))),
            Some(Action::NetworkModeNext)
        );
        state.set_tab(Tab::Logs);
        assert_eq!(
            map_key(&state, key(KeyCode::F(3))),
            Some(Action::LogFollowToggle)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::F(4))),
            Some(Action::LogWrapToggle)
        );
        assert_eq!(
            map_key(
                &state,
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
            ),
            Some(Action::Quit)
        );
    }

    #[test]
    fn kill_confirmation_requires_an_explicit_choice() {
        let mut state = app_state();
        let target = state.selected_process_target().expect("target");
        state.overlay = Some(Overlay::ConfirmKill {
            target: target.clone(),
        });
        assert_eq!(
            map_key(&state, key(KeyCode::Char('y'))),
            Some(Action::ConfirmKill)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Enter)),
            Some(Action::ConfirmKill)
        );
        assert_eq!(map_key(&state, key(KeyCode::Esc)), Some(Action::CancelKill));
        assert_eq!(
            map_key(&state, key(KeyCode::Char('n'))),
            Some(Action::CancelKill)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('q'))),
            Some(Action::Quit),
            "q must exit consistently even from confirmation overlays"
        );
        assert_eq!(
            map_key(
                &state,
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
            ),
            Some(Action::Quit)
        );
        state.overlay = Some(Overlay::ConfirmTerminate { target });
        assert_eq!(
            map_key(&state, key(KeyCode::Char('y'))),
            Some(Action::ConfirmTerminate)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Esc)),
            Some(Action::CancelTerminate)
        );
    }

    #[test]
    fn logs_expose_source_picker_filter_and_follow_keys() {
        let mut state = app_state();
        state.set_tab(Tab::Logs);
        state.logs.sources.accepted(
            vec![crate::core::LogSource {
                id: crate::core::LogSourceId::new("System"),
                label: "System".to_owned(),
            }],
            SystemTime::UNIX_EPOCH,
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('m'))),
            Some(Action::OpenLogSources)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('/'))),
            Some(Action::BeginFilter)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::F(3))),
            Some(Action::LogFollowToggle)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('s'))),
            Some(Action::OpenSort)
        );
        state.logs.accept_page(
            crate::core::LogPage {
                source: crate::core::LogSourceId::new("System"),
                entries: vec![crate::core::LogEntry {
                    timestamp: Some(SystemTime::UNIX_EPOCH),
                    level: crate::core::LogLevel::Error,
                    provider: Some("Demo".to_owned()),
                    event_id: Some("42".to_owned()),
                    record_id: Some("7".to_owned()),
                    message: "failed".to_owned(),
                    truncated: false,
                }],
                captured_at: SystemTime::UNIX_EPOCH,
                next_cursor: Some(crate::core::LogCursor::new("7")),
                reset: false,
            },
            SystemTime::UNIX_EPOCH,
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Enter)),
            Some(Action::OpenLogEntryDetails)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('a'))),
            None,
            "Logs must use Enter as the only Inspector entry binding"
        );
        state.overlay = Some(Overlay::LogSources { selected: 0 });
        assert_eq!(
            map_key(&state, key(KeyCode::Char('j'))),
            Some(Action::LogSourceMove(1))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Enter)),
            Some(Action::LogSourceAccept)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Esc)),
            Some(Action::LogSourceCancel)
        );
    }

    #[test]
    fn inspector_keeps_one_keyboard_contract_across_tabs() {
        let mut state = app_state();
        let process = state
            .selected_process_info()
            .expect("selected process for inspector");
        state.overlay = Some(Overlay::ProcessDetails {
            process,
            ui: Default::default(),
        });
        assert_eq!(
            map_key(&state, key(KeyCode::Char('j'))),
            Some(Action::InspectorMove(1))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('h'))),
            Some(Action::InspectorMove(-1))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::PageDown)),
            Some(Action::InspectorScroll(10))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Enter)),
            Some(Action::InspectorAccept)
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseOverlay)
        );
        assert_eq!(map_key(&state, key(KeyCode::Char('q'))), Some(Action::Quit));
        assert_eq!(map_key(&state, key(KeyCode::Char('?'))), Some(Action::Help));
    }

    #[test]
    fn help_scrolls_with_navigation_keys_and_clamps_to_visible_content() {
        let mut state = app_state();
        state.overlay = Some(Overlay::Help { scroll: 0 });
        assert_eq!(
            map_key(&state, key(KeyCode::Char('j'))),
            Some(Action::InspectorScroll(1))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::Char('k'))),
            Some(Action::InspectorScroll(-1))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::PageDown)),
            Some(Action::InspectorScroll(8))
        );
        assert_eq!(
            map_key(&state, key(KeyCode::End)),
            Some(Action::InspectorScroll(128))
        );

        state.help_scroll(128, 12);
        assert!(matches!(state.overlay, Some(Overlay::Help { scroll: 12 })));
        state.help_scroll(-4, 12);
        assert!(matches!(state.overlay, Some(Overlay::Help { scroll: 8 })));
        state.help_scroll(-128, 12);
        assert!(matches!(state.overlay, Some(Overlay::Help { scroll: 0 })));
    }

    fn mouse_app(state: AppState) -> App {
        let runtime =
            CollectorRuntime::start(std::sync::Arc::new(crate::platform::create_platform))
                .expect("mouse test runtime");
        App {
            state,
            runtime,
            due: HashMap::new(),
            last_click: None,
            drag_scroll: None,
            frame_area: Rect::new(0, 0, 90, 24),
        }
    }

    fn mouse(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }
    }

    fn find_point(area: Rect, mut predicate: impl FnMut(u16, u16) -> bool) -> (u16, u16) {
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                if predicate(x, y) {
                    return (x, y);
                }
            }
        }
        panic!("mouse target not found");
    }

    #[test]
    fn mouse_click_activates_tabs_and_button_badges() {
        let area = Rect::new(0, 0, 90, 24);
        let now = Instant::now();
        let mut app = mouse_app(app_state());
        let screen = crate::ui::layout::screen_areas(area, &app.state).unwrap();
        let (x, y) = find_point(screen.tabs, |x, y| {
            crate::ui::layout::tab_index_at(screen.tabs, &app.state, x, y) == Some(3)
        });
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), x, y),
            area,
            now,
        );
        assert_eq!(app.state.tab, Tab::Services);

        let screen = crate::ui::layout::screen_areas(area, &app.state).unwrap();
        let (x, y) = find_point(screen.buttons, |x, y| {
            crate::ui::layout::button_command_at(screen.buttons, &app.state, x, y)
                == Some(ButtonCommand::Help)
        });
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), x, y),
            area,
            now,
        );
        assert!(matches!(app.state.overlay, Some(Overlay::Help { .. })));
    }

    #[test]
    fn restart_is_not_confirmed_until_service_leaves_and_returns_to_active() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
        let mut state = app_state();
        state.set_tab(Tab::Services);
        let service = crate::core::ServiceInfo {
            id: crate::core::ServiceId {
                scope: crate::core::ServiceScope::System,
                native_name: "demo.service".to_owned(),
            },
            display_name: "demo.service".to_owned(),
            description: None,
            state: ServiceState::Active,
            state_detail: None,
            log_source: None,
        };
        state.services.accepted(
            crate::core::Snapshot::new(vec![service.clone()], now, 0),
            now,
        );
        let mut app = mouse_app(state);
        app.state.service_action_pending = Some(PendingServiceAction {
            target: service.id.clone(),
            display_name: service.display_name.clone(),
            action: ServiceAction::Restart,
            submitted_mono: Instant::now(),
            accepted_at: Some(SystemTime::UNIX_EPOCH),
            accepted_mono: Some(Instant::now()),
            left_prior_state: false,
        });
        app.confirm_pending_service(now);
        assert!(app.state.service_action_pending.is_some());

        let mut stopped = service.clone();
        stopped.state = ServiceState::Deactivating;
        app.state
            .services
            .accepted(crate::core::Snapshot::new(vec![stopped], now, 0), now);
        app.confirm_pending_service(now);
        assert!(app.state.service_action_pending.is_some());

        app.state
            .services
            .accepted(crate::core::Snapshot::new(vec![service], now, 0), now);
        app.confirm_pending_service(now);
        assert!(app.state.service_action_pending.is_none());
        assert!(
            app.state
                .notice
                .as_deref()
                .is_some_and(|text| text.contains("confirmed"))
        );
    }

    #[test]
    fn slow_inflight_request_is_reported_without_blocking_other_sources() {
        let now = Instant::now();
        let mut state = app_state();
        state.system.requested(now - Duration::from_secs(4));
        let mut app = mouse_app(state);
        assert!(app.update_slow_request(now));
        assert_eq!(
            app.state.slow_notice.as_deref(),
            Some("system slow request · 4s elapsed")
        );
        app.state.system.in_flight_since = None;
        assert!(app.update_slow_request(now));
        assert!(app.state.slow_notice.is_none());
    }

    #[test]
    fn completed_log_source_discovery_makes_the_first_page_due_immediately() {
        let now = Instant::now();
        let mut state = app_state();
        state.set_tab(Tab::Logs);
        state.log_caps.read = Support::Supported;
        let mut app = mouse_app(state);
        app.due.insert(Domain::Logs, now + Duration::from_secs(10));

        app.apply_event(
            CollectorEvent::LogSources {
                capabilities: crate::core::LogCapabilities {
                    read: Support::Supported,
                    follow: Support::Supported,
                },
                result: Ok(vec![crate::core::LogSource {
                    id: crate::core::LogSourceId::new("journal:all"),
                    label: "All journal".to_owned(),
                }]),
            },
            SystemTime::UNIX_EPOCH,
        );

        assert!(
            app.state
                .due_ready(Domain::Logs, now + Duration::from_secs(1), &app.due)
        );
    }

    #[test]
    fn graceful_termination_confirms_only_when_identity_disappears() {
        let now = Instant::now();
        let mut state = app_state();
        let target = state.selected_process_target().expect("process target");
        state.graceful_termination_pending = Some(PendingGracefulTermination {
            target,
            accepted_at: SystemTime::UNIX_EPOCH,
            accepted_mono: now,
        });
        let mut app = mouse_app(state);
        app.state.processes.accepted(
            Snapshot::new(
                Vec::new(),
                SystemTime::UNIX_EPOCH + Duration::from_secs(1),
                0,
            ),
            SystemTime::UNIX_EPOCH + Duration::from_secs(1),
        );
        app.observe_graceful_termination(SystemTime::UNIX_EPOCH + Duration::from_secs(1));
        assert!(app.state.graceful_termination_pending.is_none());
        assert!(
            app.state
                .notice
                .as_deref()
                .is_some_and(|text| text.contains("confirmed"))
        );
    }

    #[test]
    fn single_click_selects_row_and_double_click_opens_live_inspector() {
        let area = Rect::new(0, 0, 90, 24);
        let now = Instant::now();
        let mut app = mouse_app(app_state());
        app.state.process_control_caps.kill = Support::Supported;
        let screen = crate::ui::layout::screen_areas(area, &app.state).unwrap();
        let content = crate::ui::layout::content_area(screen, &app.state);
        let x = content.x + 5;
        let y = content.y + 3;
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), x, y),
            area,
            now,
        );
        assert_eq!(app.state.selected, 0);
        assert!(app.state.overlay.is_none());
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), x, y),
            area,
            now + Duration::from_millis(120),
        );
        assert!(matches!(
            app.state.overlay,
            Some(Overlay::ProcessDetails { .. })
        ));

        let (action_x, action_y) = find_point(area, |x, y| {
            crate::ui::mouse::inspector_action_at(area, &app.state, x, y) == Some(0)
        });
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), action_x, action_y),
            area,
            now + Duration::from_millis(300),
        );
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), action_x, action_y),
            area,
            now + Duration::from_millis(450),
        );
        assert!(matches!(
            app.state.overlay,
            Some(Overlay::ConfirmKill { .. })
        ));
    }

    #[test]
    fn scrollbar_click_and_drag_move_the_real_list_viewport() {
        let area = Rect::new(0, 0, 90, 24);
        let now = Instant::now();
        let mut state = app_state();
        let template = state.selected_process_info().expect("process template");
        let processes = (0..40u32)
            .map(|index| {
                let mut process = template.clone();
                process.pid = 100 + index;
                process.name = format!("proc{index}");
                process
            })
            .collect();
        state.processes.accepted(
            Snapshot::new(processes, SystemTime::UNIX_EPOCH, 0),
            SystemTime::UNIX_EPOCH,
        );
        state.selected = 0;
        let mut app = mouse_app(state);
        let hit = (0..area.height)
            .find_map(|y| crate::ui::mouse::scrollbar_at(area, &app.state, 88, y))
            .expect("table scrollbar hit");
        let x = area.width - 2;
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), x, hit.track_y),
            area,
            now,
        );
        let low = app.state.selected;
        let bottom = hit.track_y + hit.track_height.saturating_sub(1);
        app.handle_mouse_at(
            mouse(MouseEventKind::Drag(MouseButton::Left), x, bottom),
            area,
            now + Duration::from_millis(20),
        );
        assert!(app.state.selected > low);
        assert!(app.state.selected >= 35);
        app.handle_mouse_at(
            mouse(MouseEventKind::Up(MouseButton::Left), x, bottom),
            area,
            now + Duration::from_millis(30),
        );
    }

    #[test]
    fn help_scrollbar_click_and_drag_reach_the_last_binding() {
        let area = Rect::new(0, 0, 80, 24);
        let now = Instant::now();
        let mut state = app_state();
        state.overlay = Some(Overlay::Help { scroll: 0 });
        let mut app = mouse_app(state);
        app.frame_area = area;
        let (rect, _, _) =
            crate::ui::help_scrollbar_geometry(area).expect("overflowing help scrollbar");
        let x = rect.x;
        let bottom = rect.y + rect.height.saturating_sub(1);
        app.handle_mouse_at(
            mouse(MouseEventKind::Down(MouseButton::Left), x, rect.y),
            area,
            now,
        );
        app.handle_mouse_at(
            mouse(MouseEventKind::Drag(MouseButton::Left), x, bottom),
            area,
            now + Duration::from_millis(20),
        );
        let max = crate::ui::help_max_scroll(area);
        assert!(max > 0);
        assert!(matches!(
            app.state.overlay,
            Some(Overlay::Help { scroll }) if scroll == max
        ));
        app.handle_mouse_at(
            mouse(MouseEventKind::Up(MouseButton::Left), x, bottom),
            area,
            now + Duration::from_millis(30),
        );
    }

    #[test]
    fn process_sort_changes_columns_direction_and_keeps_missing_cpu_last() {
        let mut state = app_state();
        let process = |pid, name: &str, cpu: Option<f32>, memory: Option<u64>| ProcessInfo {
            pid,
            ppid: None,
            start_time: None,
            name: name.to_owned(),
            executable: None,
            command: None,
            user: None,
            cpu_percent: cpu,
            memory_rss_bytes: memory,
            memory_vms_bytes: None,
            state: ProcessState::Running,
            threads: None,
            nice: None,
        };
        state.processes.accepted(
            Snapshot::new(
                vec![
                    process(1, "low", Some(10.0), Some(100)),
                    process(2, "high", Some(20.0), Some(50)),
                    process(3, "unknown", None, Some(200)),
                ],
                SystemTime::UNIX_EPOCH,
                0,
            ),
            SystemTime::UNIX_EPOCH,
        );
        let pids = |state: &AppState| {
            state
                .filtered_processes()
                .into_iter()
                .map(|process| process.pid)
                .collect::<Vec<_>>()
        };
        assert_eq!(pids(&state), vec![2, 1, 3]);
        apply(&mut state, Action::SortReverse, 3);
        assert_eq!(pids(&state), vec![1, 2, 3]);

        apply(&mut state, Action::OpenSort, 3);
        apply(&mut state, Action::SortMove(1), 3);
        apply(&mut state, Action::SortAccept, 3);
        assert_eq!(state.process_sort, ProcessSort::Memory);
        assert!(state.process_sort_descending);
        assert_eq!(pids(&state), vec![3, 1, 2]);
        apply(&mut state, Action::SortReverse, 3);
        assert_eq!(pids(&state), vec![2, 1, 3]);
    }

    #[test]
    fn selection_follows_process_identity_when_live_order_changes() {
        use std::time::{Duration, UNIX_EPOCH};

        let mut state = app_state();
        let make = |pid, started, cpu| ProcessInfo {
            pid,
            ppid: None,
            start_time: Some(UNIX_EPOCH + Duration::from_secs(started)),
            name: format!("p{pid}"),
            executable: None,
            command: None,
            user: None,
            cpu_percent: Some(cpu),
            memory_rss_bytes: None,
            memory_vms_bytes: None,
            state: ProcessState::Running,
            threads: None,
            nice: None,
        };
        state.processes.accepted(
            Snapshot::new(
                vec![make(1, 10, 10.0), make(2, 20, 20.0)],
                SystemTime::UNIX_EPOCH,
                0,
            ),
            SystemTime::UNIX_EPOCH,
        );
        state.selected = 0;
        let selected = ProcessKey::from_process(&state.selected_process_info().unwrap());
        state.processes.accepted(
            Snapshot::new(
                vec![make(1, 10, 30.0), make(2, 20, 20.0)],
                SystemTime::UNIX_EPOCH,
                0,
            ),
            SystemTime::UNIX_EPOCH,
        );
        state.restore_process_selection(Some(selected));
        assert_eq!(state.selected_process_info().unwrap().pid, 2);
        assert_eq!(state.selected, 1);
    }

    #[test]
    fn unsupported_or_failed_sources_are_not_reported_as_healthy() {
        let mut state = app_state();
        state.services.failed(
            PlatformError::unavailable("services", "service manager unavailable"),
            SystemTime::UNIX_EPOCH,
        );
        state.service_caps.list = Support::Unavailable;
        state.storage.last_attempt_at = Some(SystemTime::UNIX_EPOCH);
        state.storage.failed(
            PlatformError::unavailable("storage", "storage unavailable"),
            SystemTime::UNIX_EPOCH,
        );

        let report = state.attention_report();
        assert!(
            report.issues.is_empty(),
            "unsupported errors belong in capabilities"
        );
        assert!(report.not_inspected.contains(&"services"));
        assert!(report.not_inspected.contains(&"storage"));
    }

    #[test]
    fn attention_reports_real_failures_and_network_problems() {
        let mut state = app_state();
        state.processes.failed(
            PlatformError::unavailable("processes", "sample temporarily unavailable"),
            SystemTime::UNIX_EPOCH,
        );
        state.service_caps.list = Support::Supported;
        state.services.accepted(
            Snapshot::new(
                vec![ServiceInfo {
                    id: ServiceId {
                        scope: ServiceScope::System,
                        native_name: "api.service".to_owned(),
                    },
                    display_name: "api".to_owned(),
                    description: None,
                    state: ServiceState::Failed,
                    state_detail: None,
                    log_source: None,
                }],
                SystemTime::UNIX_EPOCH,
                0,
            ),
            SystemTime::UNIX_EPOCH,
        );
        state.network_caps.interfaces = Support::Partial;
        state.interfaces.accepted(
            Snapshot::new(
                vec![InterfaceInfo {
                    id: InterfaceId::new("uplink0"),
                    name: "uplink0".to_owned(),
                    display_name: None,
                    mac_address: None,
                    addresses: Vec::new(),
                    admin_up: None,
                    oper_up: Some(false),
                    is_loopback: Some(false),
                    mtu: None,
                    link_speed_bps: None,
                    rx_bytes_total: None,
                    tx_bytes_total: None,
                    rx_bytes_per_sec: None,
                    tx_bytes_per_sec: None,
                }],
                SystemTime::UNIX_EPOCH,
                0,
            ),
            SystemTime::UNIX_EPOCH,
        );

        let report = state.attention_report();
        assert!(report.issues.iter().any(|item| {
            item.severity == AttentionSeverity::Warning && item.text.contains("processes stale")
        }));
        assert!(report.issues.iter().any(|item| {
            item.severity == AttentionSeverity::Error && item.text.contains("service api failed")
        }));
        assert!(report.issues.iter().any(|item| {
            item.severity == AttentionSeverity::Warning
                && item.text.contains("interface uplink0 is down")
        }));
        state.set_tab(Tab::Overview);
        assert_eq!(
            map_key(&state, key(KeyCode::Enter)),
            Some(Action::OpenAttentionDetails)
        );
    }
}
