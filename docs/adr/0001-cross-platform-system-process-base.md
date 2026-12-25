# ADR 0001 — Cross-platform system/process base before Linux deep details

- **Status:** accepted
- **Date:** 2026-12-24

## Context

Phase 1 in the foundation plan names Linux as the first deep implementation. The project also requires a manual checkpoint on the development machine, which runs Windows, and `sysinfo` is already fixed in the plan as the cross-platform data source. Keeping even the first real data invisible until every deeper Linux-specific field is finished would postpone usable UI feedback and duplicate basic mapping in three adapters.

## Decision

Land the shared `sysinfo`-backed System and Process providers under `src/platform/native.rs` for all three targets before adding Linux-specific details. The adapters remain entirely inside the platform boundary. Overview and Processes can therefore be checked with real data on Windows, Linux, and macOS using the same domain semantics.

This does not close Phase 1. Linux still receives a deep pass using native interfaces/procfs for fields that the shared base cannot reliably provide, including thread count, priority/nice where available, restricted command/user handling, and provider contract fixtures.

## Consequences

- The first real vertical slice is visible in local Windows checkpoints and remains portable.
- CPU values stay unavailable until a meaningful second sample; Windows load average stays unavailable instead of being synthesized.
- Process command/owner/detail fields are declared partial when the native source cannot distinguish an empty value from an unreadable one.
- Later OS refinements replace or augment shared mappings behind the same traits without changing core or UI contracts.

