# ADR 0028: System and user service scopes

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

The first Linux systemd adapter covered only the System manager, and the first
macOS adapter covered only the current-user domain. The shared model already
distinguished System and User targets. Developers also use user services, while
root on macOS can inspect System launchd jobs.

## Decision

Linux enumerates the System manager and `systemctl --user` independently.
Readable managers are merged and sorted by scope then native name. One
unavailable manager leaves the other visible and makes the snapshot partial;
only failure of both is an error. Service-control requests pass `--user` only for
a User target and remain non-interactive and non-blocking. A target cannot switch
scope.

macOS selects one active manager from effective privilege. Root enumerates and
controls the System domain. An ordinary user uses the current-user domain.
Restart uses `system/<label>` or `gui/<uid>/<label>` for the selected domain. A
target from the inactive domain is refused.

## Consequences

- Linux exposes system and user services together with explicit scope.
- macOS exposes the jobs available in the active privilege domain without
  translating between domains.
- A missing manager is partial data. Cross-scope operations require a separate
  policy.

ADR 0029 adds the current-user journal link deferred by this decision.
