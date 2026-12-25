# ADR 0003 — Shared interface data before native socket tables

- **Status:** accepted; temporary default/cycle superseded by ADR 0008
- **Date:** 2026-12-24

## Context

Phase 2 groups sockets and interfaces under Network, but their native sources differ. `sysinfo::Networks` exposes interface names, IP networks, MAC, MTU, link speed, operational state and byte counters on Windows, Linux and macOS. Socket tables and PID ownership require separate per-OS implementations and permissions.

## Decision

Land the shared interface adapter first inside `platform/native.rs`. It reports `network.interfaces` and `network.traffic` as Partial: admin-up intent is not inferred, link speed may be absent, and rates stay unavailable until two monotonic counter samples exist. Socket capabilities remain Unavailable until native tables are implemented.

While socket tables are unavailable, Network opens in Interfaces mode. `m` cycles Interfaces -> Listening/bound -> All sockets -> Interfaces. When socket tables become available, the documented Listening/bound default returns.

## Consequences

- Real addresses, operational state, MTU/link speed and RX/TX rates are visible on all three targets without pretending sockets exist.
- Counter resets and interface recreation yield an unavailable rate for that sample, never a spike.
- Socket/provider ownership work stays isolated in later OS-specific slices; core and UI do not change.

