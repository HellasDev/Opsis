# ADR 0023: Graceful Unix process termination

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Forceful termination ends a process immediately and offers no cleanup. Unix
provides SIGTERM as a cooperative termination request. Windows
`TerminateProcess` has no equivalent graceful signal in this contract.

## Decision

Add a `terminate` control capability separate from `kill`. On Unix it sends
SIGTERM after the same self-termination refusal and PID plus start-time check
as forceful termination. ESRCH maps to NotFound and EPERM to PermissionDenied.
Windows reports the capability unavailable and does not substitute its forceful
API.

The Process Inspector orders actions by severity: Terminate gracefully when
available, Kill when available, then Refresh. Graceful confirmation explains
that the process can clean up or ignore the request and that forceful
termination is a separate later action. The direct `c` shortcut remains the
forceful path. The worker reports that the signal was sent.

No automatic escalation occurs. A later process snapshot determines whether the
process exited; an ignored request requires a new user choice.

## Consequences

- Unix users can request cleanup while retaining an explicit forceful fallback.
- Windows and Unix share one capability model without emulated signals.
- Only sacrificial children are used in native termination tests.
