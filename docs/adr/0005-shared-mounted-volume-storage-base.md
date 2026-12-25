# ADR 0005 — Shared mounted-volume storage before exhaustive mount tables

- **Status:** superseded by ADR 0006 for mount coverage; sysinfo Disks is no longer the production adapter
- **Date:** 2026-12-24

## Context

The Storage page was planned around mounted filesystems. `sysinfo::Disks` provides mounted local disks/volumes, filesystem type, mount point, total and available space and read-only state across Windows, Linux and macOS, but does not enumerate every pseudo or remote mount as a filesystem table would.

## Decision

Implement `NativeStorageProvider` inside `platform/native.rs` on `sysinfo::Disks` for all targets. Report `storage.filesystems` as Partial. Total and available come from the native call; used is `total - available`; free space remains unavailable because sysinfo does not expose the free-versus-available distinction. All sysinfo entries map to Local.

The table and Enter details show the values with honest unknown markers. Overview pressure shows the tightest reported usage; Attention reports a filesystem as full only when used reaches total. Pseudo and remote mount coverage remains native per-OS work.

## Consequences

- Storage capacity and read-only state become inspectable on all three targets with one tested adapter.
- Reserved-block accounting means used follows total minus available; unknown free is never invented.
- Exhaustive mount tables remain necessary before claiming full Storage parity with every OS mount namespace.

