pub mod layout;
pub mod logs;
pub mod mouse;
pub mod network;
pub mod overview;
pub mod processes;
pub mod services;
pub mod storage;
pub mod theme;
pub mod widgets;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use crate::app::action::go_to_destinations;
use crate::app::state::{AppState, InspectorUi, Overlay, Tab};
use crate::terminal::CharacterSet;

use theme::{Glyphs, Theme};
use widgets::{panel_block, render_vertical_scrollbar, sanitize_for_cell};

pub fn draw(frame: &mut Frame, state: &AppState) {
    let area = frame.area();
    let theme = Theme::from_profile(state.profile);
    let glyphs = Glyphs::from_profile(state.profile);

    if area.width < 60 || area.height < 16 {
        let sep = theme.separator();
        let message = format!(
            "Terminal too small{sep}need 60x16{sep}current {}x{}\nResize the window or press Ctrl+C to quit.",
            area.width, area.height
        );
        frame.render_widget(
            Paragraph::new(message)
                .style(theme.normal)
                .alignment(ratatui::layout::Alignment::Center)
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }

    let Some(areas) = layout::screen_areas(area, state) else {
        return;
    };

    layout::draw_header(frame, areas.header, state, theme, glyphs);
    layout::draw_tabs(frame, areas.tabs, state, theme, glyphs);
    layout::draw_footer(frame, areas.footer, state, theme);
    layout::draw_button_bar(frame, areas.buttons, state, theme);

    let active_filter = state.filter_editing || !state.filter.is_empty();
    let content = if active_filter {
        let [filter_line, content] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(areas.body);
        layout::draw_filter_line(frame, filter_line, state, theme);
        content
    } else {
        areas.body
    };

    match state.tab {
        Tab::Overview => overview::draw(frame, content, state, theme, glyphs),
        Tab::Processes => processes::draw(frame, content, state, theme, glyphs),
        Tab::Network => network::draw(frame, content, state, theme, glyphs),
        Tab::Services => services::draw(frame, content, state, theme, glyphs),
        Tab::Storage => storage::draw(frame, content, state, theme, glyphs),
        Tab::Logs => logs::draw(frame, content, state, theme, glyphs),
    }

    match &state.overlay {
        Some(Overlay::Help { .. }) => draw_help(frame, area, state, theme, glyphs),
        Some(Overlay::GoTo { .. }) => draw_goto(frame, area, state, theme, glyphs),
        Some(Overlay::ConfirmKill { target }) => {
            draw_confirm_kill(frame, area, target, state, theme, glyphs)
        }
        Some(Overlay::ConfirmTerminate { target }) => {
            draw_confirm_terminate(frame, area, target, state, theme, glyphs)
        }
        Some(Overlay::Sort { selected }) => draw_sort(frame, area, *selected, state, theme, glyphs),
        Some(Overlay::ProcessDetails { process, .. }) => {
            draw_process_details(frame, area, process, state, theme, glyphs)
        }
        Some(Overlay::InterfaceDetails { interface, .. }) => {
            draw_interface_details(frame, area, interface, state, theme, glyphs)
        }
        Some(Overlay::SocketDetails { socket, .. }) => {
            draw_socket_details(frame, area, socket, state, theme, glyphs)
        }
        Some(Overlay::StorageDetails { filesystem, .. }) => {
            draw_storage_details(frame, area, filesystem, state, theme, glyphs)
        }
        Some(Overlay::ServiceDetails { service, .. }) => {
            draw_service_details(frame, area, service, state, (theme, glyphs))
        }
        Some(Overlay::AttentionDetails { item, .. }) => {
            draw_attention_details(frame, area, item, state, (theme, glyphs))
        }
        Some(Overlay::ConfirmServiceAction { service, action }) => {
            draw_confirm_service_action(frame, area, service, *action, state, theme, glyphs)
        }
        Some(Overlay::LogSources { selected }) => {
            draw_log_sources(frame, area, state, *selected, theme, glyphs)
        }
        Some(Overlay::LogEntryDetails {
            source_label,
            entry,
            ..
        }) => draw_log_entry_details(frame, area, source_label, entry, state, (theme, glyphs)),
        None => {}
    }
}

#[derive(Clone, Copy)]
enum HelpStyle {
    Heading,
    Normal,
    Warning,
}

#[derive(Clone, Copy)]
struct HelpEntry {
    text: &'static str,
    style: HelpStyle,
}

const fn help_heading(text: &'static str) -> HelpEntry {
    HelpEntry {
        text,
        style: HelpStyle::Heading,
    }
}

const fn help_normal(text: &'static str) -> HelpEntry {
    HelpEntry {
        text,
        style: HelpStyle::Normal,
    }
}

const fn help_warning(text: &'static str) -> HelpEntry {
    HelpEntry {
        text,
        style: HelpStyle::Warning,
    }
}

const HELP_NAVIGATION: &[HelpEntry] = &[
    help_heading("NAVIGATION"),
    help_normal("  1-6 or Tab/Shift+Tab  views"),
    help_normal("  h/l or Left/Right     tabs"),
    help_normal("  j/k or Up/Down        select"),
    help_normal("  PgUp/PgDn, Home/End   jump"),
    help_normal("  Ctrl+P or g           go-to"),
    help_normal("  F1 or ?               all keys"),
    help_normal("  F5 or r               refresh"),
    help_normal("  q                     quit"),
];

const HELP_MODALS: &[HelpEntry] = &[
    help_heading("MODALS & TEXT"),
    help_normal("  Filter: type | Enter apply | Esc cancel"),
    help_normal("  Go-to: type, Up/Down | Enter | Esc"),
    help_normal("  Sort: j/k | Enter apply | Esc cancel"),
    help_normal("  Inspector: hjkl actions | Enter runs"),
    help_normal("  Inspector: PgUp/PgDn scroll | Esc back"),
    help_normal("  Kill/Service: Enter or y | Esc or n"),
];

const HELP_LISTS: &[HelpEntry] = &[
    help_heading("LISTS & PROCESSES"),
    help_normal("  Ctrl+F or /           filter"),
    help_normal("  Esc                   clear filter"),
    help_normal("  F6 or s               sort picker"),
    help_normal("  Shift+F6 or S         reverse sort"),
    help_normal("  Enter                 open live inspector"),
    help_normal("  c                     kill process"),
];

const HELP_VIEWS: &[HelpEntry] = &[
    help_heading("VIEW KEYS"),
    help_normal("  Network: F2/m  socket/interface"),
    help_normal("  Storage: F2/m  capacity/all"),
    help_normal("  Logs: F2/m source, F3/f follow"),
    help_normal("  Logs: F4/w wrap, / filter"),
    help_normal("  Mouse: click tab, button, row or action"),
    help_normal("  Mouse: double-click opens; drag scrollbar"),
];

const HELP_QUIT: &[HelpEntry] = &[
    help_warning("  q or Ctrl+C quit app (not in text)"),
    help_normal("  Esc, F1 or ? close help"),
];

const HELP_SECTIONS: [&[HelpEntry]; 5] = [
    HELP_NAVIGATION,
    HELP_MODALS,
    HELP_LISTS,
    HELP_VIEWS,
    HELP_QUIT,
];

#[derive(Clone, Copy)]
struct HelpMetrics {
    rect: Rect,
    inner: Rect,
    text_width: u16,
    two_columns: bool,
    content_rows: usize,
    max_scroll: usize,
}

fn help_metrics(area: Rect) -> HelpMetrics {
    let rect = centered_rect(
        area,
        area.width.saturating_sub(4).min(90),
        area.height.saturating_sub(2).min(22),
    );
    let inner = Rect::new(
        rect.x.saturating_add(1),
        rect.y.saturating_add(1),
        rect.width.saturating_sub(2),
        rect.height.saturating_sub(2),
    );
    // Reserve the innermost column for the proportional scrollbar whenever
    // the content needs one. The same geometry is used for hit testing and
    // keyboard scrolling so every binding remains reachable at 60x16+.
    let text_width = inner.width.saturating_sub(1);
    let left_width = text_width / 2;
    let right_width = text_width.saturating_sub(left_width);
    let left_required = HELP_NAVIGATION
        .iter()
        .chain(HELP_LISTS)
        .map(|entry| UnicodeWidthStr::width(entry.text))
        .max()
        .unwrap_or(0);
    let right_required = HELP_MODALS
        .iter()
        .chain(HELP_VIEWS)
        .chain(HELP_QUIT)
        .map(|entry| UnicodeWidthStr::width(entry.text))
        .max()
        .unwrap_or(0);
    let two_columns =
        left_required <= left_width as usize && right_required <= right_width as usize;
    let left_rows = HELP_NAVIGATION.len() + 1 + HELP_LISTS.len();
    let right_rows = HELP_MODALS.len() + 1 + HELP_VIEWS.len() + 1 + HELP_QUIT.len();
    let single_rows = HELP_SECTIONS
        .iter()
        .map(|section| section.len())
        .sum::<usize>()
        + 4;
    let content_rows = if two_columns {
        left_rows.max(right_rows)
    } else {
        single_rows
    };
    HelpMetrics {
        rect,
        inner,
        text_width,
        two_columns,
        content_rows,
        max_scroll: content_rows.saturating_sub(inner.height as usize),
    }
}

pub fn help_max_scroll(area: Rect) -> usize {
    if area.width < 60 || area.height < 16 {
        return 0;
    }
    help_metrics(area).max_scroll
}

pub(crate) fn help_scrollbar_geometry(area: Rect) -> Option<(Rect, usize, usize)> {
    if area.width < 60 || area.height < 16 {
        return None;
    }
    let metrics = help_metrics(area);
    (metrics.max_scroll > 0).then(|| {
        (
            Rect::new(
                metrics.inner.x + metrics.inner.width.saturating_sub(1),
                metrics.inner.y,
                1,
                metrics.inner.height,
            ),
            metrics.content_rows,
            metrics.inner.height as usize,
        )
    })
}

fn help_entries(entries: &[HelpEntry], theme: Theme) -> Vec<Line<'static>> {
    entries
        .iter()
        .map(|entry| {
            let style = match entry.style {
                HelpStyle::Heading => theme.accent,
                HelpStyle::Normal => theme.normal,
                HelpStyle::Warning => theme.warning,
            };
            Line::styled(entry.text, style)
        })
        .collect()
}

fn help_columns(theme: Theme) -> (Vec<Line<'static>>, Vec<Line<'static>>) {
    let mut left = help_entries(HELP_NAVIGATION, theme);
    left.push(Line::raw(""));
    left.extend(help_entries(HELP_LISTS, theme));

    let mut right = help_entries(HELP_MODALS, theme);
    right.push(Line::raw(""));
    right.extend(help_entries(HELP_VIEWS, theme));
    right.push(Line::raw(""));
    right.extend(help_entries(HELP_QUIT, theme));
    (left, right)
}

fn help_single_column(theme: Theme) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (index, section) in HELP_SECTIONS.iter().enumerate() {
        if index > 0 {
            lines.push(Line::raw(""));
        }
        lines.extend(help_entries(section, theme));
    }
    lines
}

fn draw_help(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let metrics = help_metrics(area);
    let scroll = match state.overlay {
        Some(Overlay::Help { scroll }) => scroll.min(metrics.max_scroll),
        _ => 0,
    };
    frame.render_widget(Clear, metrics.rect);
    let title = if metrics.max_scroll > 0 {
        "All keybinds | j/k scroll | Esc or F1 closes"
    } else {
        "All keybinds | Esc or F1 closes"
    };
    let block = panel_block(title, theme, glyphs).border_style(theme.accent);
    frame.render_widget(block, metrics.rect);

    let text_height = metrics.inner.height as usize;
    let text_area = Rect::new(
        metrics.inner.x,
        metrics.inner.y,
        metrics.text_width,
        metrics.inner.height,
    );
    if metrics.two_columns {
        let [left_area, right_area] = Layout::horizontal([
            Constraint::Length(metrics.text_width / 2),
            Constraint::Length(metrics.text_width.saturating_sub(metrics.text_width / 2)),
        ])
        .areas(text_area);
        let (left, right) = help_columns(theme);
        let left = left
            .into_iter()
            .skip(scroll)
            .take(text_height)
            .collect::<Vec<_>>();
        let right = right
            .into_iter()
            .skip(scroll)
            .take(text_height)
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(left).style(theme.normal), left_area);
        frame.render_widget(Paragraph::new(right).style(theme.normal), right_area);
    } else {
        let lines = help_single_column(theme)
            .into_iter()
            .skip(scroll)
            .take(text_height)
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(lines).style(theme.normal), text_area);
    }
    if metrics.max_scroll > 0 {
        let scrollbar = Rect::new(
            metrics.inner.x + metrics.inner.width.saturating_sub(1),
            metrics.inner.y,
            1,
            metrics.inner.height,
        );
        render_vertical_scrollbar(
            frame,
            scrollbar,
            metrics.content_rows,
            scroll,
            text_height,
            theme,
        );
    }
}
fn draw_confirm_kill(
    frame: &mut Frame,
    area: Rect,
    target: &crate::core::ProcessTarget,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    let ascii = state.profile.is_ascii();
    let rect = centered_rect(area, area.width.saturating_sub(10).min(64), 12);
    frame.render_widget(Clear, rect);
    let name = sanitize_for_cell(&target.name, 42, ascii);
    let lines = vec![
        Line::styled(
            format!("Kill PID {}{}{name}?", target.pid, theme.separator()),
            theme.error,
        ),
        Line::raw(""),
        Line::raw("This sends an immediate, forceful termination request."),
        Line::raw("Unsaved work will be lost. Child processes may survive."),
        Line::raw("Your terminal or SSH session may also close if you kill"),
        Line::raw("its shell or connection process."),
        Line::raw(""),
        Line::styled("Enter / y   confirm kill", theme.error),
        Line::styled("Esc / n     cancel", theme.success),
    ];
    let block = panel_block("Confirm process termination", theme, glyphs).border_style(theme.error);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .style(theme.normal)
            .wrap(Wrap { trim: false }),
        rect,
    );
}

fn draw_confirm_terminate(
    frame: &mut Frame,
    area: Rect,
    target: &crate::core::ProcessTarget,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    let ascii = state.profile.is_ascii();
    let rect = centered_rect(area, area.width.saturating_sub(10).min(66), 13);
    frame.render_widget(Clear, rect);
    let name = sanitize_for_cell(&target.name, 42, ascii);
    let lines = vec![
        Line::styled(
            format!(
                "Gracefully terminate PID {}{}{name}?",
                target.pid,
                theme.separator()
            ),
            theme.warning,
        ),
        Line::raw(""),
        Line::raw("This sends SIGTERM on Unix so the process can clean up."),
        Line::raw("It may save work or publish a clean exit, but it can ignore"),
        Line::raw("the request. If it stays alive, a separate force kill is needed."),
        Line::raw(""),
        Line::styled("Enter / y   send graceful termination", theme.warning),
        Line::styled("Esc / n     cancel", theme.success),
    ];
    let block =
        panel_block("Confirm graceful termination", theme, glyphs).border_style(theme.warning);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .style(theme.normal)
            .wrap(Wrap { trim: false }),
        rect,
    );
}

fn draw_sort(
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    let rect = centered_rect(area, area.width.saturating_sub(12).min(44), 10);
    frame.render_widget(Clear, rect);
    let options = state.sort_options();
    let mut lines = vec![
        Line::styled("Choose the sort column", theme.muted),
        Line::raw(""),
    ];
    for (index, sort) in options.iter().enumerate() {
        let active = index == selected.min(options.len().saturating_sub(1));
        let prefix = if active { glyphs.selected } else { "  " };
        let direction = if active {
            if state.current_sort_descending() {
                format!("active{}descending", theme.separator())
            } else {
                format!("active{}ascending", theme.separator())
            }
        } else if state.tab == Tab::Processes {
            use crate::app::state::ProcessSort;
            if ProcessSort::ALL
                .iter()
                .find(|candidate| candidate.label() == *sort)
                .is_some_and(|sort| sort.default_descending())
            {
                "default descending".to_owned()
            } else {
                "default ascending".to_owned()
            }
        } else {
            "default order".to_owned()
        };
        lines.push(Line::styled(
            format!("{prefix}{:<20} {direction}", sort),
            if active { theme.selected } else { theme.normal },
        ));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled("Enter apply | Esc cancel", theme.muted));
    let block = panel_block("Sort processes", theme, glyphs).border_style(theme.accent);
    frame.render_widget(Paragraph::new(lines).block(block).style(theme.normal), rect);
}

fn draw_confirm_service_action(
    frame: &mut Frame,
    area: Rect,
    service: &crate::core::ServiceInfo,
    action: crate::core::ServiceAction,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    let ascii = state.profile.is_ascii();
    let rect = centered_rect(area, area.width.saturating_sub(10).min(66), 14);
    frame.render_widget(Clear, rect);
    let consequence = match action {
        crate::core::ServiceAction::Start => {
            "Starts this service using the native service manager."
        }
        crate::core::ServiceAction::Stop => {
            "Stops this service. Its workload and dependent services may become unavailable."
        }
        crate::core::ServiceAction::Restart => {
            "Stops and starts this service. Expect a short service interruption."
        }
    };
    let lines = vec![
        Line::styled(
            format!(
                "{}{}{}",
                action.verb(),
                theme.separator(),
                sanitize_for_cell(&service.display_name, 44, ascii)
            ),
            theme.warning,
        ),
        Line::raw(format!("Native name: {}", service.id.native_name)),
        Line::raw(format!("Scope: {:?}", service.id.scope)),
        Line::raw(format!("Current state: {:?}", service.state)),
        Line::raw(""),
        Line::raw(consequence),
        Line::raw("The operating system enforces access and service policy."),
        Line::raw(""),
        Line::styled("Enter / y   confirm", theme.warning),
        Line::styled("Esc / n     cancel", theme.success),
    ];
    let block = panel_block(
        format!("Confirm service {}", action.verb().to_lowercase()),
        theme,
        glyphs,
    )
    .border_style(theme.warning);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .style(theme.normal)
            .wrap(Wrap { trim: false }),
        rect,
    );
}

fn inspector_ui_ref(state: &AppState) -> Option<&InspectorUi> {
    match &state.overlay {
        Some(
            Overlay::ProcessDetails { ui, .. }
            | Overlay::InterfaceDetails { ui, .. }
            | Overlay::SocketDetails { ui, .. }
            | Overlay::StorageDetails { ui, .. }
            | Overlay::ServiceDetails { ui, .. }
            | Overlay::AttentionDetails { ui, .. }
            | Overlay::LogEntryDetails { ui, .. },
        ) => Some(ui),
        _ => None,
    }
}

fn draw_inspector(
    frame: &mut Frame,
    area: Rect,
    title: String,
    details: Vec<Line<'static>>,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    let Some(ui) = inspector_ui_ref(state) else {
        return;
    };
    let actions = state.inspector_actions();
    let selected_action = ui.selected_action.min(actions.len().saturating_sub(1));
    let rect = centered_rect(
        area,
        area.width.saturating_sub(6).min(88),
        area.height.saturating_sub(4).min(26),
    );
    frame.render_widget(Clear, rect);
    let status = if ui.present { "LIVE" } else { "LAST KNOWN" };
    let block = panel_block(
        format!("{title}{}{status}", theme.separator()),
        theme,
        glyphs,
    )
    .border_style(if ui.present {
        theme.accent
    } else {
        theme.warning
    });
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let menu_height = (actions.len() as u16 + 2).min(inner.height.saturating_sub(1));
    let detail_height = inner.height.saturating_sub(menu_height).max(1);
    let detail_area = Rect::new(inner.x, inner.y, inner.width, detail_height);
    let menu_area = Rect::new(
        inner.x,
        inner.y.saturating_add(detail_height),
        inner.width,
        inner.height.saturating_sub(detail_height),
    );

    let viewport = detail_height as usize;
    let max_scroll = details.len().saturating_sub(viewport);
    let scroll = ui.scroll.min(max_scroll);
    let detail_count = details.len();
    let text_area = Rect::new(
        detail_area.x,
        detail_area.y,
        detail_area.width.saturating_sub(1),
        detail_area.height,
    );
    frame.render_widget(
        Paragraph::new(details)
            .scroll((scroll as u16, 0))
            .style(theme.normal),
        text_area,
    );
    render_vertical_scrollbar(
        frame,
        Rect::new(
            detail_area.x + detail_area.width.saturating_sub(1),
            detail_area.y,
            1,
            detail_area.height,
        ),
        detail_count,
        scroll,
        viewport,
        theme,
    );

    let mut menu = vec![Line::styled(
        if theme.is_ascii {
            "-".repeat(menu_area.width as usize)
        } else {
            "─".repeat(menu_area.width as usize)
        },
        theme.border,
    )];
    menu.push(Line::styled(
        format!("ACTIONS  j/k select{}Enter run", theme.separator()),
        theme.accent,
    ));
    for (index, action) in actions
        .iter()
        .enumerate()
        .take(menu_height.saturating_sub(2) as usize)
    {
        let active = index == selected_action;
        let prefix = if active { glyphs.selected } else { "  " };
        let style = if active {
            theme.selected
        } else if action.is_destructive() {
            theme.warning
        } else {
            theme.normal
        };
        menu.push(Line::styled(
            format!(
                "{prefix}{}",
                sanitize_for_cell(
                    &action.label(),
                    menu_area.width.saturating_sub(2) as usize,
                    theme.is_ascii
                )
            ),
            style,
        ));
    }
    frame.render_widget(Paragraph::new(menu).style(theme.normal), menu_area);
}

fn draw_process_details(
    frame: &mut Frame,
    area: Rect,
    process: &crate::core::ProcessInfo,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    use crate::ui::widgets::bytes_human;

    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let opt = |value: Option<&str>| {
        value
            .map(|text| sanitize_for_cell(text, 55, ascii))
            .unwrap_or_else(|| dash.to_owned())
    };
    let cpu = process
        .cpu_percent
        .map(|value| format!("{value:.1}%"))
        .unwrap_or_else(|| dash.to_owned());
    let rss = process
        .memory_rss_bytes
        .map(bytes_human)
        .unwrap_or_else(|| dash.to_owned());
    let vms = process
        .memory_vms_bytes
        .map(bytes_human)
        .unwrap_or_else(|| dash.to_owned());
    let executable = process
        .executable
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    let command = match &process.command {
        Some(argv) if argv.is_empty() => "(empty argv)".to_owned(),
        Some(argv) => sanitize_for_cell(&argv.join(" "), 16_384, ascii),
        None => "unreadable or unavailable".to_owned(),
    };
    let mut lines = vec![
        detail_line("Name", &sanitize_for_cell(&process.name, 55, ascii), theme),
        detail_line(
            "PID / parent",
            &format!(
                "{} / {}",
                process.pid,
                process
                    .ppid
                    .map(|p| p.to_string())
                    .as_deref()
                    .unwrap_or(dash)
            ),
            theme,
        ),
        detail_line("User", &opt(process.user.as_deref()), theme),
        detail_line(
            "State",
            &format!("{:?}", process.state).to_lowercase(),
            theme,
        ),
        detail_line("CPU", &cpu, theme),
        detail_line("Resident memory", &rss, theme),
        detail_line("Virtual memory", &vms, theme),
        detail_line(
            "Threads",
            &process
                .threads
                .map(|v| v.to_string())
                .unwrap_or_else(|| dash.to_owned()),
            theme,
        ),
        detail_line(
            "Nice",
            &process
                .nice
                .map(|v| v.to_string())
                .unwrap_or_else(|| dash.to_owned()),
            theme,
        ),
        Line::styled("EXECUTABLE", theme.accent),
    ];
    let executable = sanitize_for_cell(
        executable.as_deref().unwrap_or("unreadable or unavailable"),
        4096,
        ascii,
    );
    lines.extend(wrap_cells(&executable, 80).into_iter().map(Line::raw));
    lines.extend([Line::raw(""), Line::styled("COMMAND", theme.accent)]);
    lines.extend(wrap_cells(&command, 80).into_iter().map(Line::raw));
    draw_inspector(
        frame,
        area,
        format!(
            "Process {}{}{}",
            process.pid,
            theme.separator(),
            sanitize_for_cell(&process.name, 40, ascii)
        ),
        lines,
        state,
        theme,
        glyphs,
    );
}

fn draw_interface_details(
    frame: &mut Frame,
    area: Rect,
    interface: &crate::core::InterfaceInfo,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    use crate::ui::widgets::{bytes_human, bytes_per_sec};

    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let bool_text = |value: Option<bool>, yes: &'static str, no: &'static str| match value {
        Some(true) => yes.to_owned(),
        Some(false) => no.to_owned(),
        None => format!("{dash} (not reported)"),
    };
    let mtu = interface
        .mtu
        .map(|value| value.to_string())
        .unwrap_or_else(|| dash.to_owned());
    let speed = interface
        .link_speed_bps
        .map(format_link_speed)
        .unwrap_or_else(|| dash.to_owned());
    let rate = |value: Option<f64>| value.map(bytes_per_sec).unwrap_or_else(|| dash.to_owned());
    let total = |value: Option<u64>| value.map(bytes_human).unwrap_or_else(|| dash.to_owned());
    let mut lines = vec![
        detail_line(
            "Name",
            &sanitize_for_cell(&interface.name, 50, ascii),
            theme,
        ),
        detail_line(
            "Internal id",
            &sanitize_for_cell(interface.id.as_str(), 50, ascii),
            theme,
        ),
        detail_line(
            "Operational",
            &bool_text(interface.oper_up, "up", "down"),
            theme,
        ),
        detail_line(
            "Admin state",
            &bool_text(interface.admin_up, "enabled", "disabled"),
            theme,
        ),
        detail_line(
            "Loopback",
            &bool_text(interface.is_loopback, "yes", "no"),
            theme,
        ),
        detail_line(
            "MAC address",
            &sanitize_for_cell(interface.mac_address.as_deref().unwrap_or(dash), 50, ascii),
            theme,
        ),
        detail_line("MTU", &mtu, theme),
        detail_line("Link speed", &speed, theme),
        detail_line("RX rate", &rate(interface.rx_bytes_per_sec), theme),
        detail_line("TX rate", &rate(interface.tx_bytes_per_sec), theme),
        detail_line("RX total", &total(interface.rx_bytes_total), theme),
        detail_line("TX total", &total(interface.tx_bytes_total), theme),
        Line::styled("ADDRESSES", theme.accent),
    ];
    if interface.addresses.is_empty() {
        lines.push(Line::raw(format!("  {dash}")));
    } else {
        for address in &interface.addresses {
            let family = if address.address.is_ipv4() {
                "IPv4"
            } else {
                "IPv6"
            };
            lines.push(Line::raw(format!(
                "  {family:<5} {}/{}",
                address.address, address.prefix_len
            )));
        }
    }
    draw_inspector(
        frame,
        area,
        format!(
            "Interface {}{}{}",
            sanitize_for_cell(&interface.name, 36, ascii),
            theme.separator(),
            interface.id.as_str()
        ),
        lines,
        state,
        theme,
        glyphs,
    );
}

fn format_link_speed(bits_per_second: u64) -> String {
    let value = bits_per_second as f64;
    if value >= 1_000_000_000.0 {
        format!("{:.1} Gb/s", value / 1_000_000_000.0)
    } else if value >= 1_000_000.0 {
        format!("{:.1} Mb/s", value / 1_000_000.0)
    } else if value >= 1_000.0 {
        format!("{:.1} Kb/s", value / 1_000.0)
    } else {
        format!("{bits_per_second} b/s")
    }
}

fn draw_socket_details(
    frame: &mut Frame,
    area: Rect,
    socket: &crate::core::SocketInfo,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let protocol = match socket.protocol {
        crate::core::TransportProtocol::Tcp => "TCP",
        crate::core::TransportProtocol::Udp => "UDP",
    };
    let remote = socket
        .remote
        .map(|address| address.to_string())
        .unwrap_or_else(|| dash.to_owned());
    let (owner, pid) = socket
        .owner
        .as_ref()
        .map(|owner| {
            (
                owner
                    .name
                    .clone()
                    .unwrap_or_else(|| "name unavailable".to_owned()),
                owner.pid.to_string(),
            )
        })
        .unwrap_or_else(|| ("unavailable".to_owned(), dash.to_owned()));
    let lines = vec![
        detail_line("Protocol", protocol, theme),
        detail_line("State", network::socket_state_label(&socket.state), theme),
        detail_line("Local endpoint", &socket.local.to_string(), theme),
        detail_line("Remote endpoint", &remote, theme),
        detail_line("Process", &sanitize_for_cell(&owner, 52, ascii), theme),
        detail_line("PID", &pid, theme),
    ];
    draw_inspector(
        frame,
        area,
        format!(
            "Socket{}{protocol}{}{}",
            theme.separator(),
            theme.separator(),
            network::socket_state_label(&socket.state)
        ),
        lines,
        state,
        theme,
        glyphs,
    );
}

fn draw_storage_details(
    frame: &mut Frame,
    area: Rect,
    filesystem: &crate::core::FileSystemInfo,
    state: &AppState,
    theme: Theme,
    glyphs: Glyphs,
) {
    use crate::ui::widgets::bytes_human;

    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let bytes = |value: Option<u64>| value.map(bytes_human).unwrap_or_else(|| dash.to_owned());
    let usage = match (filesystem.total_bytes, filesystem.used_bytes) {
        (Some(total), Some(used)) if total > 0 => {
            format!("{:.1}%", used as f64 / total as f64 * 100.0)
        }
        _ => dash.to_owned(),
    };
    let kind = match filesystem.kind {
        crate::core::FileSystemKind::Local => "local",
        crate::core::FileSystemKind::Remote => "remote",
        crate::core::FileSystemKind::Pseudo => "pseudo",
        crate::core::FileSystemKind::Unknown => "unknown",
    };
    let readonly = match filesystem.is_read_only {
        Some(true) => "yes",
        Some(false) => "no",
        None => dash,
    };
    let mount = filesystem.mount_point.to_string_lossy();
    let lines = vec![
        detail_line("Mount point", &sanitize_for_cell(&mount, 52, ascii), theme),
        detail_line(
            "Source",
            &sanitize_for_cell(filesystem.source.as_deref().unwrap_or(dash), 52, ascii),
            theme,
        ),
        detail_line(
            "Filesystem",
            &sanitize_for_cell(filesystem.fs_type.as_deref().unwrap_or(dash), 52, ascii),
            theme,
        ),
        detail_line("Class", kind, theme),
        detail_line("Read-only", readonly, theme),
        detail_line("Usage", &usage, theme),
        detail_line("Total", &bytes(filesystem.total_bytes), theme),
        detail_line("Used", &bytes(filesystem.used_bytes), theme),
        detail_line("Available", &bytes(filesystem.available_bytes), theme),
        detail_line("Free", &bytes(filesystem.free_bytes), theme),
    ];
    draw_inspector(
        frame,
        area,
        format!(
            "Filesystem{}{}",
            theme.separator(),
            sanitize_for_cell(&mount, 48, ascii)
        ),
        lines,
        state,
        theme,
        glyphs,
    );
}

fn draw_service_details(
    frame: &mut Frame,
    area: Rect,
    service: &crate::core::ServiceInfo,
    state: &AppState,
    chrome: (Theme, Glyphs),
) {
    let (theme, glyphs) = chrome;
    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let state_word = format!("{:?}", service.state).to_lowercase();
    let mut lines = vec![
        detail_line(
            "Display name",
            &sanitize_for_cell(&service.display_name, 66, ascii),
            theme,
        ),
        detail_line(
            "Native name",
            &sanitize_for_cell(&service.id.native_name, 66, ascii),
            theme,
        ),
        detail_line("Scope", &format!("{:?}", service.id.scope), theme),
        detail_line("State", &state_word, theme),
        detail_line(
            "Native detail",
            &sanitize_for_cell(service.state_detail.as_deref().unwrap_or(dash), 66, ascii),
            theme,
        ),
        detail_line(
            "Log source",
            &sanitize_for_cell(
                service
                    .log_source
                    .as_ref()
                    .map(|source| source.as_str())
                    .unwrap_or(dash),
                66,
                ascii,
            ),
            theme,
        ),
        Line::styled("DESCRIPTION", theme.accent),
    ];
    let description =
        sanitize_for_cell(service.description.as_deref().unwrap_or(dash), 4096, ascii);
    lines.extend(
        wrap_cells(&description, 78)
            .into_iter()
            .map(|line| Line::raw(format!("  {line}"))),
    );
    draw_inspector(
        frame,
        area,
        format!(
            "Service{}{}",
            theme.separator(),
            sanitize_for_cell(&service.display_name, 54, ascii)
        ),
        lines,
        state,
        theme,
        glyphs,
    );
}

fn draw_attention_details(
    frame: &mut Frame,
    area: Rect,
    item: &crate::app::state::AttentionItem,
    state: &AppState,
    chrome: (Theme, Glyphs),
) {
    let (theme, glyphs) = chrome;
    let ascii = state.profile.is_ascii();
    let level = match item.severity {
        crate::app::state::AttentionSeverity::Error => "ERROR",
        crate::app::state::AttentionSeverity::Warning => "WARNING",
    };
    let owning_view = match &item.target {
        crate::app::state::AttentionTarget::Overview => "Overview".to_owned(),
        crate::app::state::AttentionTarget::Processes { .. } => "Processes".to_owned(),
        crate::app::state::AttentionTarget::Network { mode, .. } => {
            format!("Network{}{mode:?}", theme.separator())
        }
        crate::app::state::AttentionTarget::Services { .. } => "Services".to_owned(),
        crate::app::state::AttentionTarget::Storage { mode, .. } => {
            format!("Storage{}{mode:?}", theme.separator())
        }
        crate::app::state::AttentionTarget::Logs => "Logs".to_owned(),
    };
    let mut lines = vec![
        detail_line("Severity", level, theme),
        detail_line("Source", item.source, theme),
        detail_line("Owning view", &owning_view, theme),
        Line::styled("OBSERVED CONDITION", theme.accent),
    ];
    lines.extend(
        wrap_cells(&sanitize_for_cell(&item.text, 4096, ascii), 78)
            .into_iter()
            .map(|line| Line::raw(format!("  {line}"))),
    );
    draw_inspector(
        frame,
        area,
        format!("Attention{}{level}", theme.separator()),
        lines,
        state,
        theme,
        glyphs,
    );
}

fn detail_line<'a>(label: &'static str, value: &str, theme: Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("  {label:<16} "), theme.muted),
        Span::raw(value.to_owned()),
    ])
}

fn draw_log_entry_details(
    frame: &mut Frame,
    area: Rect,
    source_label: &str,
    entry: &crate::core::LogEntry,
    state: &AppState,
    chrome: (Theme, Glyphs),
) {
    let (theme, glyphs) = chrome;
    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let inner_width = area.width.saturating_sub(11).clamp(12, 83) as usize;
    let timestamp = entry
        .timestamp
        .map(logs::format_utc)
        .unwrap_or_else(|| dash.to_owned());
    let level_style = match entry.level {
        crate::core::LogLevel::Critical | crate::core::LogLevel::Error => theme.error,
        crate::core::LogLevel::Warning => theme.warning,
        crate::core::LogLevel::Information => theme.normal,
        crate::core::LogLevel::Verbose | crate::core::LogLevel::Unknown => theme.muted,
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled("  Level            ", theme.muted),
            Span::styled(entry.level.label(), level_style),
        ]),
        detail_line(
            "Timestamp (UTC)",
            &sanitize_for_cell(&timestamp, inner_width.saturating_sub(18), ascii),
            theme,
        ),
        detail_line(
            "Source",
            &sanitize_for_cell(source_label, inner_width.saturating_sub(18), ascii),
            theme,
        ),
        detail_line(
            "Provider",
            &sanitize_for_cell(
                entry.provider.as_deref().unwrap_or(dash),
                inner_width.saturating_sub(18),
                ascii,
            ),
            theme,
        ),
        detail_line(
            "Event / record",
            &sanitize_for_cell(
                &format!(
                    "{} / {}",
                    entry.event_id.as_deref().unwrap_or(dash),
                    entry.record_id.as_deref().unwrap_or(dash)
                ),
                inner_width.saturating_sub(18),
                ascii,
            ),
            theme,
        ),
        Line::styled("  MESSAGE", theme.accent),
    ];
    let full = sanitize_for_cell(&logs::log_display_message(entry), 16_384, ascii);
    lines.extend(
        wrap_cells(&full, inner_width.saturating_sub(2))
            .into_iter()
            .map(|line| Line::raw(format!("  {line}"))),
    );
    draw_inspector(
        frame,
        area,
        format!("Log entry{}{}", theme.separator(), entry.level.label()),
        lines,
        state,
        theme,
        glyphs,
    );
}

fn wrap_cells(text: &str, max_width: usize) -> Vec<String> {
    let max_width = max_width.max(1);
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut width = 0usize;
    for ch in text.chars() {
        let cells = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1);
        if width > 0 && width + cells > max_width {
            lines.push(std::mem::take(&mut current));
            width = 0;
        }
        current.push(ch);
        width += cells;
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

fn draw_goto(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let Some(Overlay::GoTo { query, selected }) = &state.overlay else {
        return;
    };
    let destinations = go_to_destinations(state);
    let width = area.width.saturating_sub(10).min(46);
    let height = (destinations.len().max(1) as u16 + 6).min(area.height.saturating_sub(4));
    let rect = centered_rect(area, width, height);
    frame.render_widget(Clear, rect);
    let block = panel_block("Navigate", theme, glyphs).border_style(theme.accent);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let viewport = inner.height.saturating_sub(4) as usize;
    let selected = (*selected).min(destinations.len().saturating_sub(1));
    let start = if viewport == 0 {
        0
    } else {
        selected
            .saturating_sub(viewport / 2)
            .min(destinations.len().saturating_sub(viewport))
    };

    let ascii = state.profile.characters == CharacterSet::Ascii;
    let mut lines = vec![
        Line::from(vec![
            Span::styled("Go to  ", theme.accent),
            Span::raw(sanitize_for_cell(
                query,
                width.saturating_sub(9) as usize,
                ascii,
            )),
            Span::styled("_", theme.accent),
        ]),
        Line::raw(""),
    ];
    if destinations.is_empty() {
        lines.push(Line::styled("  No matching destinations", theme.muted));
    } else {
        for (index, tab) in destinations.iter().enumerate().skip(start).take(viewport) {
            let active = index == selected;
            let prefix = if active { glyphs.selected } else { "  " };
            lines.push(Line::styled(
                format!("{prefix}{}", tab.label(state)),
                if active { theme.selected } else { theme.normal },
            ));
        }
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled("Enter go | Esc close", theme.muted));
    let list_area = Rect::new(
        inner.x,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    frame.render_widget(Paragraph::new(lines).style(theme.normal), list_area);
    render_vertical_scrollbar(
        frame,
        Rect::new(
            inner.x + inner.width.saturating_sub(1),
            inner.y.saturating_add(2),
            1,
            viewport as u16,
        ),
        destinations.len(),
        start,
        viewport,
        theme,
    );
}

fn draw_log_sources(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    selected: usize,
    theme: Theme,
    glyphs: Glyphs,
) {
    let Some(sources) = &state.logs.sources.value else {
        return;
    };
    if sources.is_empty() {
        return;
    }
    let selected = selected.min(sources.len() - 1);
    let width = area.width.saturating_sub(6).min(96);
    let height = area.height.saturating_sub(4).min(24);
    let rect = centered_rect(area, width, height);
    frame.render_widget(Clear, rect);
    let block = panel_block("Log sources | Enter opens | Esc cancels", theme, glyphs)
        .border_style(theme.accent);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let viewport = inner.height.saturating_sub(2) as usize;
    let ascii = state.profile.is_ascii();
    let list_width = inner.width.saturating_sub(2) as usize;
    let text_width = list_width.saturating_sub(2).max(1);
    let mut visual_lines: Vec<(String, bool)> = Vec::new();
    let mut selected_line = 0usize;
    for (index, source) in sources.iter().enumerate() {
        let active = index == selected;
        let suffix = if state.logs.restricted_sources.contains(&index) {
            "  [restricted - current account]"
        } else {
            ""
        };
        let label = sanitize_for_cell(&format!("{}{suffix}", source.label), 512, ascii);
        if active {
            selected_line = visual_lines.len();
        }
        for (part, chunk) in wrap_cells(&label, text_width).into_iter().enumerate() {
            let prefix = if part == 0 {
                if active { glyphs.selected } else { "  " }
            } else {
                "  "
            };
            visual_lines.push((format!("{prefix}{chunk}"), active));
        }
    }
    let total_lines = visual_lines.len();
    let start = if viewport == 0 {
        0
    } else {
        selected_line
            .saturating_sub(viewport / 2)
            .min(total_lines.saturating_sub(viewport))
    };
    let mut lines: Vec<Line<'static>> = visual_lines
        .into_iter()
        .skip(start)
        .take(viewport)
        .map(|(text, active)| {
            Line::styled(text, if active { theme.selected } else { theme.normal })
        })
        .collect();
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        format!(
            "{} of {} sources{}restricted channels never request credentials",
            selected + 1,
            sources.len(),
            theme.separator()
        ),
        theme.muted,
    ));
    let list_area = Rect::new(inner.x, inner.y, list_width as u16, inner.height);
    frame.render_widget(Paragraph::new(lines).style(theme.normal), list_area);
    render_vertical_scrollbar(
        frame,
        Rect::new(
            inner.x + inner.width.saturating_sub(1),
            inner.y,
            1,
            viewport as u16,
        ),
        total_lines,
        start,
        viewport,
        theme,
    );
}

fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width, height)
}
