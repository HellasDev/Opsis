# ADR 0010 — Windows Services through the native Service Control Manager

- **Status:** accepted; stopped-service classification superseded by ADR 0016
- **Date:** 2026-12-24

## Context

Windows services are not systemd units or processes with a one-to-one identity. The Service Control Manager exposes installed Win32 services, display names, current state and, when running, a primary process ID.

## Decision

Implement `WindowsServiceProvider` inside `platform/windows/service.rs` using `OpenSCManagerW` and `EnumServicesStatusExW` with process info. Map SCM states to common Active/Inactive/Activating/Deactivating/Failed/Unknown semantics, preserve native state text plus primary PID in `state_detail`, and sort by display name. The original stopped-service failure classification is superseded by ADR 0016.

Read-only enumeration is in this slice. Starting/stopping services remains outside scope.

## Consequences

- Services and Overview attention receive real Windows service data.
- Primary PIDs are best-effort and do not imply ownership of every service in a shared process.
- Linux systemd and macOS launchd adapters remain separate required work.

