# ADR 0022: macOS launchd services

- **Status:** Accepted; scope selection updated by ADR 0028
- **Date:** 2026-12-25

## Context

launchd manages jobs in separate domains. `launchctl list` shows PID, last exit
status, and label in the caller's namespace. A nonzero last status is history,
not proof that a stopped job is currently failing. System jobs and user jobs
also have different privilege and session requirements.

## Decision

The macOS adapter runs `/bin/launchctl list` directly, parses PID, status, and
label, and sorts by label. A numeric PID maps to Active with its PID in detail.
A dash PID maps to Inactive; nonzero status remains `not running · last exit N`.

Start and Stop use the documented `launchctl start|stop` commands in the active
namespace. Restart uses `kickstart -k` in the selected domain: `system` for a
root System job or `gui/<uid>` for a current-user GUI job. Labels are bounded
and passed as direct arguments. Commands have a 5-second deadline, bounded
output, isolated stdin, and no prompt or elevation.

The provider returns acceptance. Services confirmation checks fresh launchctl
state. Disabled-job changes and domains not selected by ADR 0028 remain outside
this adapter.

## Consequences

- Ordinary users can inspect and control current-user launchd jobs. A root
  session can inspect and control the System domain.
- A non-GUI SSH session may honestly lack a `gui/<uid>` domain for restart.
- Native tests enumerate only; real mutation tests use test-owned jobs.
