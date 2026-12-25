# ADR 0009: macOS sockets through lsof

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

macOS does not expose Linux-style procfs socket tables or Windows IP Helper
owner tables. Kernel socket interfaces are private or version-dependent. The
system `/usr/sbin/lsof` provides numeric TCP and UDP endpoints, states, and PIDs
in a machine-readable mode.

## Decision

`MacNetworkProvider` wraps shared interface data and runs
`/usr/sbin/lsof -nP -iTCP -iUDP -FpcPnT` directly without a shell. It limits
output to 8 MiB and execution to 5 seconds, terminating and reaping the child on
timeout. The parser produces the shared protocol, endpoint, state, and process
fields.

Socket support is Supported and ownership is Partial. IPv6 scopes resolve to a
numeric ID when possible. UDP with no remote endpoint maps to Bound; connected
UDP keeps its connected state.

## Consequences

- macOS uses a public system tool instead of private kernel structures.
- Fixture tests cover endpoints, states, and ownership; native CI runs the real
  command.
- A missing, slow, or excessive `lsof` result is an explicit error, not an empty
  socket list.
