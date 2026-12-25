# ADR 0033: Worker panics and streaming text sanitization

- **Status:** Accepted
- **Date:** 2026-12-25
- **Related:** ADR 0027, ADR 0032

## Context

Two failure paths needed stronger handling. Rust runs the process panic hook
before `catch_unwind`, so a collector's default panic trace could be written over
the alternate-screen TUI before the worker reported its source error.

The presentation sanitizer also collected all input into `Vec<char>` before
applying the terminal-cell limit. A large command line or log record could
allocate memory for the entire input before displaying a small width. It did not
handle all eight-bit C1 controls or control strings terminated by ST.

## Decision

`CollectorRuntime::start` installs one chained panic hook through `Once`.
Collector threads set a thread-local marker around provider execution. The hook
suppresses only the previous default trace for marked worker threads and lets
`catch_unwind` send `CollectorEvent::Panicked`. Main and UI thread panics still
run the Ratatui restoration hook and earlier diagnostics. A caught worker panic
does not stop its command loop; with known capabilities, a later due tick can
reuse the worker.

The cell sanitizer consumes a peekable character stream into an output bounded
by the requested display width. It removes ESC/CSI and ESC-introduced OSC, DCS,
SOS, PM, and APC strings; handles their C1 forms and BEL, ESC-backslash, or C1
ST terminators; replaces remaining C0/C1 controls and bidirectional overrides;
and appends the profile ellipsis only after enough trailing cells are removed.
It does not create a full-size copy of the input.

## Consequences

- A provider panic appears as a source error without corrupting the TUI.
- Presentation memory depends on the output width, not the full hostile input
  size.
- Terminal control strings and text-direction overrides cannot reach rendered
  cells.
- An unterminated control string may still require scanning input to determine
  whether a terminator exists. Provider and storage limits remain the first
  defense for that case.
