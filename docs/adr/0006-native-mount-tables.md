# ADR 0006 — Native mount tables for Storage

- **Status:** accepted
- **Date:** 2026-12-24

## Context

`sysinfo::Disks` omits many mounted filesystems, notably Linux CIFS/SMB, NFS and SSHFS/FUSE, macOS network/FUSE mounts, and Windows mapped network or WinFsp drives. An administrator needs those mounts in Capacity mode, not only physical disks.

## Decision

Replace the shared production Storage provider with three native adapters behind the same trait:

- Linux reads `/proc/self/mountinfo`, decodes escaped mount paths, classifies local/remote/pseudo mounts and uses `statvfs` for total/free/available/used/read-only data.
- macOS reads the `getfsstat` mount table and uses its filesystem type/source/flags/counters, including SMB, NFS, AFP, WebDAV and FUSE/SSHFS-style mounts.
- Windows enumerates logical drives, drive type, DOS device mapping, volume/fs type, capacity and free/available bytes through Win32 APIs. Mapped network drives and WinFsp/Dokan/SSHFS-style drive mappings are classified Remote; SUBST/RAM disks are Pseudo.

Capacity mode includes non-pseudo mounts with capacity, including remote mounts. All mounts includes pseudo/virtual and entries whose capacity query failed. Free and available remain distinct.

## Consequences

- SMB/CIFS, SSHFS/FUSE, NFS and mapped drives are visible where the OS exposes them as mounts or drive letters.
- Linux/macOS mount parsing is fixture-tested and compiled cross-target; runtime parity is confirmed by the native CI matrix before claim.
- Windows enumerates drive-letter mappings. Arbitrary disconnected UNC connections and mounts not represented as drive letters require separate WNet/mount-provider work and remain outside this adapter.

