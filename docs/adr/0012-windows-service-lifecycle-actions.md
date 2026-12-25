# ADR 0012 — Guarded Windows service lifecycle actions

- **Status:** accepted
- **Date:** 2026-12-24

## Context

Windows service enumeration diagnoses failures but cannot resolve them. V1 operational scope includes Start, Stop and Restart for explicit System-scope targets.

## Decision

Add a separate `ServiceControlProvider` and dedicated collector worker. Windows uses the native SCM with least access for each action: SERVICE_START, SERVICE_STOP and SERVICE_QUERY_STATUS. Restart confirms STOPPED before calling StartServiceW. Errors map Access Denied to permission failure, missing service to NotFound, and native policy remains authoritative.

Services `a` opens only actions valid for the current snapshot state (Active: Restart/Stop; Inactive or Failed: Start; transitional/unknown states: none). The next overlay previews target/native name/scope/state/consequence; Enter/y submits, Esc/n cancels. The worker returns only Requested. The application accepts confirmation only from a service snapshot captured after request acceptance, then reports Confirmed/Failed or Unknown outcome after its bounded deadline.

## Consequences

- Windows developers/sysadmins can resolve common service failures without leaving Opsis.
- No automatic retry and no self-elevation; denied policy/access is visible.
- Linux systemd and macOS launchd control remain separate native slices. Real mutation tests must use disposable test services owned by CI.

