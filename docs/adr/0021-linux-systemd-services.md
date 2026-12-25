# ADR 0021: Linux services through systemd

- **Status:** Accepted; user-manager scope and links added by ADR 0028/0029
- **Date:** 2026-12-25

## Context

Linux needs service visibility and basic lifecycle actions without shell
interpolation, credential prompts, or a hang when systemd is absent in a
container.

## Decision

`LinuxServiceProvider` resolves `systemctl` from trusted absolute paths and runs
`list-units --type=service --all` with non-interactive, non-paged, plain output.
Locale is C. The parser accepts unit, load, active, sub-state, and description
columns, including descriptions with spaces. Native systemd states map to the
shared model; active, sub-state, and load details stay in state detail. Unit names
receive the scoped journal source ID described in ADR 0029.

`LinuxServiceControlProvider` accepts a bounded native unit and a known manager
scope. It runs `systemctl --no-ask-password --no-block start|stop|restart <unit>`
directly. The provider reports acceptance; the application refreshes and checks
for the expected state or reports failure or timeout. Missing units map to
NotFound and policy or privilege errors remain PermissionDenied. Mutations are
not retried.

The shared Unix command runner isolates stdin, drains stdout and stderr, enforces
a 5-second deadline, kills and reaps a timed-out child, caps stdout at 4 MiB, and
bounds diagnostics.

## Consequences

- Linux has selectable services and guarded lifecycle actions through the same
  flow as Windows.
- Missing systemd or denied policy is visible and never bypassed with sudo,
  `pkexec`, or a shell.
- Tests may enumerate services; destructive tests require a disposable unit
  owned by the test.
