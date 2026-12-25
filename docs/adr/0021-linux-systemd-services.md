# ADR 0021 — Linux systemd service enumeration and guarded lifecycle requests

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Windows Services already use the native SCM. Linux needs equivalent service visibility and lifecycle requests without invoking a shell, prompting for authentication or hanging on a manager that is absent in containers.

## Decision

`LinuxServiceProvider` resolves `systemctl` only from trusted absolute paths and runs `list-units --type=service --all` with `--no-pager --no-legend --plain`. Locale is fixed to C. The parser accepts the documented UNIT/LOAD/ACTIVE/SUB/DESCRIPTION columns, including descriptions with spaces, and maps systemd active states directly: failed to Failed, active/reloading/refreshing to Active, activating/deactivating and inactive/maintenance to their canonical meanings. Display name is the native unit; state detail retains sub/active/load values. Unit names receive a `journal:unit:<unit>` log link, matching the journald source namespace.

`LinuxServiceControlProvider` accepts only System scope and validates a bounded native unit name. It runs `systemctl --no-ask-password --no-block start|stop|restart <unit>` directly. `--no-ask-password` disables terminal password and authentication prompts; `--no-block` returns the accepted job without waiting. The provider returns Requested; the application refreshes Services and confirms the expected state or reports timeout/failure. Missing unit errors map NotFound, privilege/policy errors remain PermissionDenied, and no mutation is automatically retried.

Both operations share the Unix direct-command runner: isolated stdin, separate drained stdout/stderr readers, 5 second deadline, kill/reap on timeout, 4 MiB stdout ceiling and bounded diagnostics.

## Consequences

- Linux gets selectable services and guarded Start/Stop/Restart with the same confirmation and post-action verification as Windows.
- systemd absence or policy failure is visible and never bypassed with sudo, pkexec or shell interpolation.
- Native tests may enumerate services; destructive tests remain fake-only unless a disposable test unit is created by CI explicitly.
