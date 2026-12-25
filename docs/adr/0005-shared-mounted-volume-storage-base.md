# ADR 0005: Initial shared storage adapter

- **Status:** Superseded by ADR 0006; removed from production
- **Date:** 2026-12-24

## Context

Storage began with mounted volumes. `sysinfo::Disks` provided local capacity,
filesystem type, mount point, and read-only state on all three targets. It could
not enumerate every pseudo or remote mount, and it did not distinguish free space
from space available to the caller.

## Decision

The initial `NativeStorageProvider` used `sysinfo::Disks`. It reported storage
as Partial, used `total - available` for used space, and left free space unknown.
All entries were classified as local. Pseudo and remote mounts remained native
work.

ADR 0006 replaced this adapter. This record explains the original measurements
and why the shared disk list was insufficient.

## Consequences

- The first version could display capacity and read-only state on every target.
- It did not claim coverage of SMB, NFS, SSHFS, FUSE, pseudo, or mapped network
  mounts.
- Free and available remained distinct in the domain model, even when one was
  unavailable.
