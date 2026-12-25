# ADR 0002: Confirmed process termination

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

The initial scope was read-only. Process inspection is less useful when the user
cannot stop the process they just identified. Termination needs a deliberate
key because `k` is also movement in the `hjkl` layout, and a PID alone is not a
safe target after reuse.

## Decision

Processes uses `c` to open a confirmation dialog. `Enter` or `y` confirms;
`Esc` or `n` cancels. `Ctrl+C` still exits Opsis without sending a signal.

Control is a separate `ProcessControlProvider` capability and worker. The
reviewed target contains PID, start time, and name. Immediately before acting,
the provider refreshes the PID and refuses a missing or changed start time.
Opsis refuses to terminate itself. The operating system remains authoritative
for permissions and protected processes.

Unix uses forceful `SIGKILL` semantics and Windows uses `TerminateProcess`.
Acceptance means the OS accepted the request. A later snapshot establishes
whether the process exited. Tests may terminate only a sacrificial child created
by the test.

## Consequences

- Process termination cannot occur from one keypress, by stale PID, or through
  execution of a command string.
- `h`/`l` and `j`/`k`, together with arrows, retain their navigation meanings.
- Service actions and graceful process termination need separate contracts.
