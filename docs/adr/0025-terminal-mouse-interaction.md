# ADR 0025: Terminal mouse interaction

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Keyboard input remains mandatory, but visible tabs, rows, buttons, and scrollbars
should respond to a pointer. Crossterm does not enable mouse reporting by
default, and some terminals omit button identity on drag or release. Drawing and
hit-testing also need the same geometry or a click can target the wrong cell.

## Decision

`TerminalSession` keeps Ratatui's guarded initialization and restoration. After
successful initialization it enables Crossterm mouse capture. If capture fails,
it restores terminal state before returning the error. Drop disables capture
before restoring Ratatui, matching reverse teardown order. The existing event
loop reads mouse events with keys and resize events.

Layout functions produce the screen bands, fixed tab cells, measured button
badges, Inspector action rows, and scrollbar tracks for both rendering and hit
testing. Pointer targets do not depend on parsing the rendered frame.

- A left click selects a tab, row, button, or Inspector action.
- A second click within 500 ms and two terminal cells activates a row or action.
  Buttons activate on their labeled click. Confirmations still need an explicit
  confirm action.
- The wheel scrolls an active list or Inspector details.
- Pressing a scrollbar track jumps to that proportion. A left drag updates the
  real selection and viewport. Any release clears drag state.

Hit-testing uses the frame area captured during the most recent draw. A resize
changes that area on the next frame. Tests locate rendered tabs and rows and
verify the same coordinates across `100×24` and `60×16`.

## Consequences

- Mouse input maps to the same actions and confirmations as keyboard input.
- Tabs, buttons, rows, actions, and scrollbars share one tested layout model.
- Keyboard-only use and terminals without mouse reporting remain complete.
