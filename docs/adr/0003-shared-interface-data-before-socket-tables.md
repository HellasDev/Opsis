# ADR 0003: Shared interface data before socket tables

- **Status:** Accepted; mode behavior superseded by ADR 0008
- **Date:** 2026-12-24

## Context

Network combines interfaces and sockets, but the data comes from different
native sources. `sysinfo::Networks` provides basic interface data on all three
targets. Socket tables and process ownership require separate implementations
and have different permission limits.

## Decision

Implement the shared interface provider first. Capabilities mark link speed,
administrative state, and traffic rates as partial or unavailable until the data
exists. Keep sockets unavailable until their native adapters are implemented.
While sockets are absent, open Network on Interfaces. ADR 0008 later makes
Interfaces the permanent default and cycle order.

## Consequences

- Addresses, link state, MTU, link speed, and byte rates can ship before socket
  tables are complete.
- Missing speed is optional. A counter reset or recreated interface produces no
  rate for that sample rather than a large spike.
- Socket implementations remain isolated by OS and do not change shared UI.
