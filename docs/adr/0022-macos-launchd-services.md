# ADR 0022 — macOS launchd current-user services

- **Status:** accepted
- **Date:** 2026-12-25

## Context

launchd is a per-domain manager, not a global service database like systemd. `launchctl list` exposes PID, last exit status and labels in the caller's bootstrap namespace. A nonzero last exit status is historical evidence and does not prove that a stopped job is currently failed. The system domain and full GUI/user domain enumeration have different privilege and session rules.

## Decision

The first native macOS adapter covers the current user domain. It runs `/bin/launchctl list` directly, parses the documented PID/Status/Label columns, and sorts by label. A numeric PID maps to Active with `running · PID N`. A dash PID maps to Inactive; nonzero Status is retained only as `not running · last exit N`, following ADR 0016's no-synthetic-failure rule. IDs use User scope.

Start and Stop call the documented `launchctl start|stop <label>` subcommands in the current namespace. Restart calls `launchctl kickstart -k gui/<uid>/<label>`; this targets the current GUI login domain and reports an honest NotFound/Unavailable error when a non-GUI SSH context has no such domain. Labels are bounded, reject leading options/path characters, and are passed as direct argv elements. stdin is isolated, commands have a 5 second deadline and 4 MiB output cap, and privilege diagnostics never prompt or elevate.

The provider returns Requested only. Shared Services confirmation verifies Active/Inactive from fresh launchctl output. System-scope launchd jobs, disabled-job enablement and non-GUI `user/<uid>` restart domains remain separate future work.

## Consequences

- macOS local users get real current-domain launchd services with safe Start/Stop/Restart attempts and honest session/domain failures.
- System daemons are not mislabeled User scope and are not silently controlled through sudo.
- Real mutation tests remain fake-only; native CI may enumerate the current domain without altering production jobs.
