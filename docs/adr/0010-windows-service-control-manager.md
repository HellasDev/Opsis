# ADR 0010: Windows services through SCM

- **Status:** Accepted; stopped-service classification superseded by ADR 0016
- **Date:** 2026-12-24

## Context

Windows services are managed by the Service Control Manager. They are not
systemd units and do not have a permanent one-to-one relationship with a
process. SCM exposes installed service identity, display name, current state,
and a primary PID for many running services.

## Decision

`WindowsServiceProvider` uses `OpenSCManagerW` and
`EnumServicesStatusExW` with process information. It maps native states into the
shared service states, keeps the native state and primary PID in detail, and
sorts by display name. The original rule that treated every retained nonzero
exit code as failure was replaced by ADR 0016.

This slice only enumerates services. Lifecycle actions were added by ADR 0012.

## Consequences

- Services and Overview Attention use real Windows service data.
- A primary PID is best effort and does not imply that the process belongs only
  to that service.
- Linux and macOS need separate manager adapters; SCM details do not enter the
  shared domain model.
