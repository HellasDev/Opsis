# ADR 0004: Windows socket tables through IP Helper

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

The shared adapter provides interface data but no TCP or UDP table. Windows IP
Helper exposes typed IPv4 and IPv6 tables with owning PIDs. Parsing localized
`netstat` output would be less reliable and would couple the adapter to display
text.

## Decision

Implement `WindowsNetworkProvider` in `src/platform/windows/network.rs`. It wraps
the shared interface provider and uses `GetExtendedTcpTable` and
`GetExtendedUdpTable` with owner-PID classes for IPv4 and IPv6. Process names and
start times for returned PIDs come from a process cache kept inside the adapter.

## Consequences

- Windows reports TCP states, numeric IPv4 and IPv6 endpoints, bound UDP sockets,
  and best-effort process ownership without invoking a command.
- Protected or exited processes can leave ownership unknown without hiding the
  socket.
- Linux and macOS use their own adapters. Shared code receives the same socket
  model from all three.
