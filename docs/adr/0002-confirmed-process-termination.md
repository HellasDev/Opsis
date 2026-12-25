# ADR 0002 — Confirmed process termination in v1

- **Status:** accepted
- **Date:** 2026-12-24

## Context

The project owner requested a keyboard action on Processes to terminate the selected process across supported platforms, initially `k` and then moved to `c` so normal `hjkl` navigation can remain available. The foundation originally made v1 read-only. An unconfirmed destructive key would contradict the product's predictability and safety rules and could terminate the wrong process through accidental input or PID reuse.

## Decision

V1 includes one mutation: forceful termination of the explicitly selected process.

- `c` is accepted only on Processes with a selected row and opens a confirmation dialog naming PID and process.
- `Enter`/`y` confirms; `Esc`/`n` cancels. `Ctrl+C` still exits Opsis without issuing a kill.
- Termination uses a separate `ProcessControlProvider`, separate capability (`process.kill`) and dedicated control worker. It is never a method on `ProcessProvider`.
- The reviewed target is immutable `{ pid, start_time, name }`. Immediately before signalling, the provider refreshes the PID and refuses when start time is missing or changed. This prevents killing a different process after PID reuse.
- Opsis refuses to terminate its own PID. The OS remains the final authority: protected processes and insufficient privilege produce an explicit failure notice.
- Unix uses forceful kill (`SIGKILL` semantics); Windows uses forceful termination (`TerminateProcess` semantics). Success means the signal/termination request was accepted, not that the process has already exited. The next snapshot reports disappearance.
- Automated real termination tests may kill only a sacrificial child process owned by the test. All normal UI tests use fake control providers.

## Consequences

The first implementation briefly retired `j/k`, but owner feedback restored full `hjkl`: `h/l` and left/right arrows change view, while `j/k` and up/down arrows move selection. Confirmation remains mandatory so one `c` press cannot immediately terminate a process. Services, arbitrary signals, graceful-stop policy, process trees and remote-host control remain outside v1 and need their own contracts if requested.

