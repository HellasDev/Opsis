use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::widgets::{Cell, Row, Table};

use crate::app::state::NetworkSort;
use crate::app::state::{AppState, ListView, NetworkMode};

use super::theme::{Glyphs, Theme};
use super::widgets::{
    Availability, age_human, availability, bytes_per_sec, bytes_per_sec_compact, message_panel,
    right_cell, sanitize_for_cell, sort_header, state_panel, table_content_width,
    table_panel_block, table_row_capacity, table_scrollbar,
};

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    if state.network_mode == NetworkMode::Interfaces {
        draw_interfaces(frame, area, state, theme, glyphs);
    } else {
        draw_sockets(frame, area, state, theme, glyphs);
    }
}

fn draw_sockets(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let sep = glyphs.separator;
    let availability = availability(&state.sockets, state.network_caps.sockets);
    if !matches!(availability, Availability::Value(_, _)) {
        state_panel(
            frame,
            area,
            format!("Network{sep}sockets"),
            availability,
            theme,
            glyphs,
        );
        return;
    }
    let Availability::Value(snapshot, stale) = availability else {
        return;
    };
    let rows_data = state.filtered_sockets();
    if rows_data.is_empty() {
        let (label, message) = if snapshot.items.is_empty() {
            ("EMPTY", "The source reported no sockets of this kind.")
        } else {
            ("NO MATCH", "No sockets match the current filter.")
        };
        message_panel(
            frame,
            area,
            format!("Network{sep}sockets"),
            label,
            message,
            theme.muted,
            (theme, glyphs),
        );
        return;
    }

    let ascii = state.profile.is_ascii();
    let capacity = table_row_capacity(area);
    let start = state.list_start(ListView::Sockets, rows_data.len(), capacity);
    let visible = start..start.saturating_add(capacity).min(rows_data.len());
    let columns = socket_columns(table_content_width(area));
    let rows: Vec<Row<'_>> = rows_data
        .iter()
        .enumerate()
        .skip(visible.start)
        .take(visible.len())
        .map(|(index, socket)| {
            let selected = index == state.selected.min(rows_data.len() - 1);
            let protocol = match socket.protocol {
                crate::core::TransportProtocol::Tcp => "tcp",
                crate::core::TransportProtocol::Udp => "udp",
            };
            let local = compact_socket_endpoint(socket.local, columns.local as usize, ascii);
            let remote = socket
                .remote
                .map(|address| compact_socket_endpoint(address, columns.remote as usize, ascii))
                .unwrap_or_else(|| if ascii { "-" } else { "—" }.to_owned());
            let state_word = sanitize_for_cell(
                socket_state_label(&socket.state),
                columns.state as usize,
                ascii,
            );
            let owner = socket
                .owner
                .as_ref()
                .map(|owner| {
                    let name = owner.name.as_deref().unwrap_or("?");
                    format!("{} {name}", owner.pid)
                })
                .map(|value| sanitize_for_cell(&value, columns.process as usize, ascii))
                .unwrap_or_else(|| if ascii { "-" } else { "—" }.to_owned());
            let prefix = if selected { glyphs.selected } else { "  " };
            let mut cells = vec![
                Cell::from(format!("{prefix}{protocol}")),
                Cell::from(local),
                Cell::from(remote),
                Cell::from(state_word),
            ];
            if columns.show_process {
                cells.push(Cell::from(owner));
            }
            Row::new(cells).style(if selected {
                theme.selected
            } else {
                theme.normal
            })
        })
        .collect();
    let descending = state.network_sort_descending;
    let mut header_cells = vec![
        sort_header(
            "PROTO",
            state.network_sort == NetworkSort::Protocol,
            descending,
            ascii,
        ),
        sort_header(
            "LOCAL",
            state.network_sort == NetworkSort::Local,
            descending,
            ascii,
        ),
        sort_header(
            "REMOTE",
            state.network_sort == NetworkSort::Remote,
            descending,
            ascii,
        ),
        sort_header(
            "STATE",
            state.network_sort == NetworkSort::State,
            descending,
            ascii,
        ),
    ];
    if columns.show_process {
        header_cells.push(sort_header(
            "PROCESS",
            state.network_sort == NetworkSort::Process,
            descending,
            ascii,
        ));
    }
    let header = Row::new(header_cells.into_iter().map(Cell::from)).style(theme.title);
    let mut widths = vec![
        Constraint::Length(columns.proto),
        Constraint::Length(columns.local),
        Constraint::Length(columns.remote),
        Constraint::Length(columns.state),
    ];
    if columns.show_process {
        widths.push(Constraint::Length(columns.process));
    }
    let mode = match state.network_mode {
        NetworkMode::ListeningBound => "listening / bound",
        NetworkMode::AllSockets => "all sockets",
        NetworkMode::Interfaces => "interfaces",
    };
    let mut block = table_panel_block(
        format!(
            "Network{sep}{mode}{sep}rows {}-{} of {}",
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
                age_human(state.sockets.last_success_mono)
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

struct SocketColumns {
    proto: u16,
    local: u16,
    remote: u16,
    state: u16,
    process: u16,
    show_process: bool,
}

fn socket_columns(content_width: usize) -> SocketColumns {
    let inner = u16::try_from(content_width).unwrap_or(u16::MAX);
    let spacing = 4u16;
    let proto = 5u16;
    let state = 11u16;
    let show_process = content_width >= 68;
    let process = if content_width >= 94 { 18 } else { 17 };
    let spacing = if show_process { spacing } else { 3 };
    let fixed = proto + state + spacing + if show_process { process } else { 0 };
    let endpoints = inner.saturating_sub(fixed).max(10);
    let local = endpoints / 2;
    let remote = endpoints - local;
    SocketColumns {
        proto,
        local,
        remote,
        state,
        process,
        show_process,
    }
}

pub(super) fn socket_state_label(state: &crate::core::SocketState) -> &str {
    match state {
        crate::core::SocketState::Bound => "BOUND",
        crate::core::SocketState::Listen => "LISTEN",
        crate::core::SocketState::Established => "ESTABLISHED",
        crate::core::SocketState::TimeWait => "TIME_WAIT",
        crate::core::SocketState::CloseWait => "CLOSE_WAIT",
        crate::core::SocketState::SynSent => "SYN_SENT",
        crate::core::SocketState::SynRecv => "SYN_RECV",
        crate::core::SocketState::Other(value) => value.as_str(),
        crate::core::SocketState::Unknown => "UNKNOWN",
    }
}

pub(super) fn compact_socket_endpoint(
    address: std::net::SocketAddr,
    max_width: usize,
    ascii: bool,
) -> String {
    let full = address.to_string();
    if full.len() <= max_width {
        return full;
    }
    if let std::net::SocketAddr::V6(address) = address {
        let port = address.port().to_string();
        let brackets_and_colon = 3usize;
        let Some(inner_budget) = max_width.checked_sub(brackets_and_colon + port.len()) else {
            return sanitize_for_cell(&full, max_width, ascii);
        };
        let mut ip = address.ip().to_string();
        if address.scope_id() != 0 {
            ip.push('%');
            ip.push_str(&address.scope_id().to_string());
        }
        let compact_ip = middle_truncate(&ip, inner_budget, ascii);
        format!("[{compact_ip}]:{port}")
    } else {
        middle_truncate(&full, max_width, ascii)
    }
}

fn middle_truncate(text: &str, max_width: usize, ascii: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_width {
        return text.to_owned();
    }
    let marker = if ascii { "..." } else { "…" };
    let marker_width = if ascii { 3 } else { 1 };
    if max_width <= marker_width {
        return middle_truncate_without_marker(&chars, max_width);
    }
    let keep = max_width - marker_width;
    let tail = (keep * 3 + 2) / 5;
    let head = keep - tail;
    let mut output: String = chars.iter().take(head).collect();
    output.push_str(marker);
    output.extend(chars.iter().skip(chars.len() - tail));
    output
}

fn middle_truncate_without_marker(chars: &[char], max_width: usize) -> String {
    let tail = (max_width * 3 + 2) / 5;
    let head = max_width - tail;
    let mut output: String = chars.iter().take(head).collect();
    output.extend(chars.iter().skip(chars.len().saturating_sub(tail)));
    output
}

fn draw_interfaces(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme, glyphs: Glyphs) {
    let sep = glyphs.separator;
    let availability = availability(&state.interfaces, state.network_caps.interfaces);
    if !matches!(availability, Availability::Value(_, _)) {
        state_panel(
            frame,
            area,
            format!("Network{sep}interfaces"),
            availability,
            theme,
            glyphs,
        );
        return;
    }
    let Availability::Value(snapshot, stale) = availability else {
        return;
    };
    let rows_data = state.filtered_interfaces();
    if rows_data.is_empty() {
        let (label, message) = if snapshot.items.is_empty() {
            ("EMPTY", "The source reported no network interfaces.")
        } else {
            ("NO MATCH", "No interfaces match the current filter.")
        };
        message_panel(
            frame,
            area,
            format!("Network{sep}interfaces"),
            label,
            message,
            theme.muted,
            (theme, glyphs),
        );
        return;
    }
    let ascii = state.profile.is_ascii();
    let dash = if ascii { "-" } else { "—" };
    let capacity = table_row_capacity(area);
    let start = state.list_start(ListView::Interfaces, rows_data.len(), capacity);
    let visible = start..start.saturating_add(capacity).min(rows_data.len());
    let content_width = table_content_width(area);
    let compact = content_width < 68;
    let address_width = if compact {
        content_width.saturating_sub(31).max(10)
    } else {
        content_width.saturating_sub(50).max(12)
    };
    let rows: Vec<Row<'_>> = rows_data
        .iter()
        .enumerate()
        .skip(visible.start)
        .take(visible.len())
        .map(|(index, interface)| {
            let selected = index == state.selected.min(rows_data.len() - 1);
            let link_state = match (interface.admin_up, interface.oper_up) {
                (Some(true), Some(true)) => "up".to_owned(),
                (Some(false), _) => "disabled".to_owned(),
                (Some(true), Some(false)) => "no link".to_owned(),
                (None, Some(true)) => "up".to_owned(),
                (None, Some(false)) => "down".to_owned(),
                _ => if ascii { "-" } else { "—" }.to_owned(),
            };
            let addresses = interface_address_summary(interface, address_width, ascii);
            let rx = interface
                .rx_bytes_per_sec
                .map(if compact {
                    bytes_per_sec_compact
                } else {
                    bytes_per_sec
                })
                .unwrap_or_else(|| dash.to_owned());
            let tx = interface
                .tx_bytes_per_sec
                .map(if compact {
                    bytes_per_sec_compact
                } else {
                    bytes_per_sec
                })
                .unwrap_or_else(|| dash.to_owned());
            let prefix = if selected { glyphs.selected } else { "  " };
            let mut cells = vec![Cell::from(format!(
                "{prefix}{}",
                sanitize_for_cell(&interface.name, if compact { 12 } else { 13 }, ascii)
            ))];
            if !compact {
                cells.push(Cell::from(link_state));
            }
            cells.push(Cell::from(addresses));
            cells.push(right_cell(rx));
            cells.push(right_cell(tx));
            Row::new(cells).style(if selected {
                theme.selected
            } else {
                theme.normal
            })
        })
        .collect();
    let descending = state.network_sort_descending;
    let mut header_cells = vec![sort_header(
        "INTERFACE",
        state.network_sort == NetworkSort::Name,
        descending,
        ascii,
    )];
    if !compact {
        header_cells.push(sort_header(
            "LINK",
            state.network_sort == NetworkSort::Link,
            descending,
            ascii,
        ));
    }
    header_cells.extend([
        sort_header(
            "ADDRESS",
            state.network_sort == NetworkSort::Address,
            descending,
            ascii,
        ),
        sort_header(
            "RX/s",
            state.network_sort == NetworkSort::RxRate,
            descending,
            ascii,
        ),
        sort_header(
            "TX/s",
            state.network_sort == NetworkSort::TxRate,
            descending,
            ascii,
        ),
    ]);
    let header = Row::new(header_cells.into_iter().map(Cell::from)).style(theme.title);
    let rate_width = if compact { 7 } else { 11 };
    let mut widths = vec![Constraint::Length(if compact { 14 } else { 15 })];
    if !compact {
        widths.push(Constraint::Length(9));
    }
    widths.extend([
        Constraint::Length(address_width as u16),
        Constraint::Length(rate_width),
        Constraint::Length(rate_width),
    ]);
    let mut block = table_panel_block(
        format!(
            "Network{sep}interfaces{sep}rows {}-{} of {}",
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
                age_human(state.interfaces.last_success_mono)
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

fn interface_address_summary(
    interface: &crate::core::InterfaceInfo,
    max_width: usize,
    ascii: bool,
) -> String {
    let primary = interface
        .addresses
        .iter()
        .find(|address| address.address.is_ipv4())
        .or_else(|| interface.addresses.first());
    let Some(primary) = primary else {
        return if ascii { "-" } else { "—" }.to_owned();
    };
    let extra = interface.addresses.len().saturating_sub(1);
    let text = if extra > 0 {
        format!("{}/{} +{extra}", primary.address, primary.prefix_len)
    } else {
        format!("{}/{}", primary.address, primary.prefix_len)
    };
    sanitize_for_cell(&text, max_width, ascii)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_ipv6_keeps_both_ends_and_the_port() {
        let address: std::net::SocketAddr = "[2a14:6700:108:d600:30a4:1234:5678:90ab]:54321"
            .parse()
            .expect("IPv6 socket");
        let unicode = compact_socket_endpoint(address, 21, false);
        assert!(unicode.starts_with("[2a14"));
        assert!(unicode.ends_with("]:54321"));
        assert!(unicode.contains('…'));
        assert_eq!(unicode.chars().count(), 21);

        let ascii = compact_socket_endpoint(address, 21, true);
        assert!(ascii.starts_with("[2a14"));
        assert!(ascii.ends_with("]:54321"));
        assert!(ascii.contains("..."));
        assert!(ascii.is_ascii());
    }

    #[test]
    fn short_ipv4_endpoint_is_not_changed() {
        let address: std::net::SocketAddr = "172.20.0.101:54321".parse().expect("IPv4 socket");
        assert_eq!(
            compact_socket_endpoint(address, 21, false),
            "172.20.0.101:54321"
        );
    }
}
