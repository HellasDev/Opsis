# ADR 0007: Linux socket tables through procfs

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

Linux exposes TCP and UDP state in `/proc/net`. Those tables contain inode
numbers rather than process IDs. Mapping an inode to a PID requires reading
process descriptors under `/proc/<pid>/fd`, which can be denied by ownership or
permissions.

## Decision

`LinuxNetworkProvider` wraps shared interface data and reads `/proc/net/tcp`,
`tcp6`, `udp`, and `udp6`. It decodes addresses and TCP states into the shared
model and associates socket inodes with the first readable process descriptor.
Process names come from `/proc/<pid>/comm` when available.

Socket data is supported. Ownership is partial because restricted processes can
be omitted. Results cover the current PID and network namespace.

## Consequences

- Linux shares the same TCP, UDP, endpoint, and state model as the other
  platforms without parsing localized command output.
- Fixture tests cover byte order and state mapping; native Linux tests read the
  live tables.
- A socket remains useful when its owner cannot be determined.
