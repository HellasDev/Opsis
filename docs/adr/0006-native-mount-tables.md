# ADR 0006: Native mount tables for storage

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

Administrators need network and virtual mounts, not only physical disks. The
initial `sysinfo::Disks` adapter omitted common SMB/CIFS, NFS, SSHFS, FUSE, and
mapped network filesystems.

## Decision

Each platform has a native storage adapter behind the same provider trait:

- Linux reads `/proc/self/mountinfo`, decodes escaped paths, classifies Local,
  Remote, and Pseudo mounts, and obtains capacity and read-only state through
  `statvfs`.
- macOS reads `getfsstat` and uses its filesystem type, source, flags, and
  counters, including network and FUSE mounts.
- Windows enumerates drives, device mappings, volume and filesystem types, and
  capacity. Mapped network drives and comparable network filesystems are Remote;
  SUBST and RAM drives are Pseudo.

Capacity includes local and remote filesystems with capacity. All mounts also
includes pseudo and entries without usable capacity. Free and available remain
separate.

## Consequences

- SMB/CIFS, SSHFS/FUSE, NFS, and mapped drives appear when the OS exposes them as
  mounts or drive mappings.
- Parsing has fixture tests, and native CI confirms runtime behavior before a
  platform claim.
- Disconnected UNC connections and provider mounts without a drive letter need a
  separate WNet or mount-provider adapter.
