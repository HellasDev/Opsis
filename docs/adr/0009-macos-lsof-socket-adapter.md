# ADR 0009 — macOS socket adapter through system lsof

- **Status:** accepted
- **Date:** 2026-12-24

## Context

macOS does not expose Linux-style `/proc/net` tables or the Windows IP Helper owner tables. Its kernel socket PCB APIs are private/version-sensitive. The system `/usr/sbin/lsof` maps TCP/UDP endpoints, states and owning PIDs in a stable machine-readable field mode and is present on macOS.

## Decision

Implement `MacNetworkProvider` inside `platform/macos/network.rs`, wrapping shared interface data. Invoke `/usr/sbin/lsof` directly with `-nP -iTCP -iUDP -FpcPnT`, without a shell. Bound captured output to 8 MiB and terminate the child after a 5 second deadline. Parse protocol, numeric local/remote endpoints, TCP state and PID/command records into the common socket model.

Socket support is Supported; ownership is Partial because lsof can omit process identities without sufficient permission. IPv6 scopes resolve `%interface` to a numeric scope id when possible. UDP records without a remote endpoint map to Bound; connected records use explicit connected state.

## Consequences

- macOS now has the same socket domain contract as Windows and Linux without private kernel structures.
- Fixtures cover state/endpoint/owner parsing and a macOS-native CI test runs the real system command.
- If `/usr/sbin/lsof` is missing, times out or exceeds output bounds, the source reports an explicit error instead of pretending there are no sockets.

