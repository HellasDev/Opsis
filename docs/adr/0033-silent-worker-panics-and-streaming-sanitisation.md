# ADR 0033 — Silent collector panics and streaming presentation sanitisation

- **Status:** accepted
- **Date:** 2026-12-25
- **Related:** ADR 0027, ADR 0032

## Context

The Phase 5 stress pass audited two failure paths that ordinary happy-path tests did not exercise.

The collector worker wraps provider execution in `catch_unwind`, but Rust invokes the process panic hook before unwinding to that catch. The default hook writes the panic message and backtrace to stderr. While the alternate screen owns the terminal, that emits untrusted-looking diagnostics over the TUI before the application can convert the panic into a source error.

The presentation sanitiser was safe for small values, but it first collected all input into `Vec<char>` and only then applied the display-cell limit. A large command line or log record could therefore force memory proportional to the full hostile input before 80 visible cells were kept. It also did not recognise eight-bit C1 CSI/OSC/DCS controls or all ST-terminated ECMA-48 control strings.

## Decision

`CollectorRuntime::start` installs one chained panic hook through `Once`. Collector worker threads set a thread-local marker before provider execution. The chained hook sees that marker and suppresses only the default panic trace for those threads; `catch_unwind` still receives the payload and the worker sends `CollectorEvent::Panicked`. Main-thread and UI-thread panics have no marker, so Ratatui's outer hook still restores the terminal and the prior diagnostic hook still runs. A caught worker panic leaves the command loop alive; with known capabilities a later scheduled sample can reuse it.

`sanitize_for_cell` consumes a `Peekable<Chars>` directly into a string bounded by the requested cell width. It discards ESC/CSI and ESC-introduced OSC, DCS, SOS, PM and APC strings; also handles C1 CSI and C1 control-string introducers; recognises BEL, ESC-backslash and C1 ST terminators; replaces C0/C1 controls and Unicode bidi overrides; and emits the profile ellipsis only after removing enough trailing cells. The input itself is never copied into a full-size temporary allocation. Oversized input still costs a scan no larger than needed to fill the visible bound, unless an unterminated control string must be searched for its terminator.

## Consequences

- A provider panic becomes a persistent source error without corrupting the active screen; missing initial capabilities remain honestly non-retrying until learned.
- Full input size does not determine presentation memory; a megabyte string yields at most the requested cell-width result.
- Common terminal control strings and directional spoofing cannot reach Ratatui cells.
- The hook is process-global and installed once because Rust exposes no per-thread hook setter. Its behaviour is constrained by the thread-local marker and otherwise delegates to the previous hook.
- The streaming scan still has to locate terminators in pathological unterminated control strings; provider/storage bounds remain the first line of defence for that input-size case.
