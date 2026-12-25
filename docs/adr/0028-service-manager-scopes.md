# ADR 0028 — System and user service manager scopes

- **Status:** accepted
- **Date:** 2026-12-25

## Context

ADR 0021 initially covered only the Linux System systemd manager and ADR 0022 only the macOS current-user launchd domain. That left developer-session user units and privileged macOS system jobs outside the common model even though `ServiceScope` already distinguishes System and User.

## Decision

Linux enumerates the System manager and `systemctl --user` manager independently. Successfully readable managers are merged and sorted by scope then native unit name. If one manager is unavailable, rows from the other remain visible and the snapshot records one skipped manager as partial; only failure of both returns an error. System units keep their journald link; User units do not claim a journal source until user-journal navigation is explicitly implemented. Start/Stop/Restart passes `--user` only for User-scope targets, remains non-interactive and non-blocking, and cannot migrate a target between managers.

macOS launchd selects one active manager according to effective privilege: root enumerates and controls the System domain; an ordinary user enumerates/controls the current-user domain. Restart kickstarts `system/<label>` for System and `gui/<uid>/<label>` for User. A target from the inactive domain is refused rather than translated.

## Consequences

- Linux developers can inspect and control their user services alongside system services.
- Root macOS sessions expose launchd System jobs; ordinary users keep safe current-user scope.
- Missing managers are partial data, not an invented empty service set.
- Cross-scope operations require an explicit future policy and remain refused in this adapter.

ADR 0029 later implements the deferred user-journal navigation: User units now
link to `journal:user-unit:<unit>` once the current-user journal provider is
available.
