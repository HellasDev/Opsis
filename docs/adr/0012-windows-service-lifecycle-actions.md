# ADR 0012: Guarded Windows service actions

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

Service enumeration identifies stopped or active services but does not let the
user start, stop, or restart them. Start, stop, and restart are the service
actions required by version 1.

## Decision

Add a separate `ServiceControlProvider` and worker. Windows requests only the
SCM access needed for the operation. Restart waits for `STOPPED` before calling
`StartServiceW`. Native errors map to shared permission, missing-target, and
other domain errors; Windows policy remains authoritative.

The Service Inspector offers Restart and Stop for an active service, Start for
an inactive or failed service, and no mutation for transitional or unknown
states. The confirmation names the service, scope, current state, and action.
The worker reports acceptance. The application waits for a service snapshot
captured after that acceptance before reporting Confirmed, Failed, or Unknown.

## Consequences

- Windows users can act on a selected service without leaving Opsis.
- There is no automatic retry or elevation. Denied access is visible.
- Real mutation tests must use test services. Linux and macOS need separate
  native control adapters.
