# ADR 0007 — Linux socket tables through /proc/net and descriptor ownership

- **Status:** accepted
- **Date:** 2026-12-24

## Context

Linux exposes TCP/UDP socket state as kernel text tables under `/proc/net`, with socket inode numbers rather than PIDs. Mapping an inode to a process requires inspecting `/proc/<pid>/fd`, whose readability depends on ownership/privileges.

## Decision

Implement `LinuxNetworkProvider` inside `platform/linux/network.rs`. It wraps shared interface data and reads `tcp`, `tcp6`, `udp`, `udp6` from `/proc/net`, decodes IPv4/IPv6 host-order hex endpoints and canonical TCP states, and associates inode numbers with the first PID found through socket descriptor links. Process names come from `/proc/<pid>/comm` when readable.

Socket support is Supported; ownership is Partial because restricted processes may be omitted. Results cover only the current PID/network namespace. A socket remains useful even when its owner is unavailable.

## Consequences

- Linux exposes the same listener/connection/UDP model as Windows without invoking localized commands.
- Unit fixtures cover byte order, state mapping and ownership; a Linux-native CI test verifies live `/proc` parsing.
- macOS received its separate native adapter in ADR 0009.

