# ADR 0001: Shared system and process base

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

Linux is the first platform for deeper native work, but development and manual
checks also happen on Windows. The project already uses `sysinfo` as its shared
source for basic system and process data. Waiting for every Linux-specific field
before showing real data would delay the first usable slice and duplicate the
same mapping in three adapters.

## Decision

Implement the `sysinfo`-backed System and Process providers in
`src/platform/native.rs` for Linux, macOS, and Windows. A later native pass may
add fields that need platform interfaces or procfs, but this base does not claim
them. All native code stays behind the platform boundary.

## Consequences

- Overview and Processes show real data on all three targets through one domain
  contract.
- CPU remains unavailable until a valid second sample. Windows reports load
  average as unavailable.
- Fields whose absence cannot be distinguished from unreadability remain
  optional. Native Linux refinement is separate work and can improve them
  without changing core or UI.
