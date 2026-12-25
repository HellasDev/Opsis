# ADR 0025 — Terminal mouse interaction with shared hit geometry

- **Status:** accepted
- **Date:** 2026-12-25

## Context

The TUI is fully usable through the keyboard, but operators naturally expect visible terminal controls to respond to a pointer. Crossterm does not enable mouse events by default and documents that some terminals omit the button identity on drag/up events. Ratatui owns raw mode, alternate screen, panic-hook restoration and drawing. Mouse support therefore needs an explicit lifecycle and a hit model shared with rendering.

## Decision

`TerminalSession` continues to use Ratatui `try_init` for raw mode, alternate screen, panic hook and drawing. After successful initialization it enables crossterm mouse capture on stdout; if that command fails it restores Ratatui state before returning the error. Drop disables mouse capture before calling `ratatui::restore`, matching reverse-order teardown. The event loop continues to use crossterm `poll`/`read` on the one UI thread and accepts `Event::Mouse` alongside key/resize events.

Layout geometry is shared between draw and hit-testing: screen bands, tab hit widths, button badge widths, Inspector menu rows and scrollbar tracks come from the same pure calculations. Hit coordinates never rely on string parsing of the rendered frame.

Pointer behavior is desktop-familiar:

- Left click on a tab selects it.
- Left click on a visible button badge invokes that same semantic action as its key (while shortcuts remain available).
- Single left click selects a row or Inspector action. A second click within 500 ms and within a two-cell pointer tolerance activates it: open the selected Inspector item or run the selected action. Confirmation dialogs still require their normal explicit Enter/y or pointer click on confirm.
- Mouse wheel moves the active list or scrolls Inspector details.
- Pressing on a scrollbar track jumps proportionally to that position. Left drag continuously updates the real selection/viewport. Up clears drag state regardless of whether the terminal reports a specific button, as recommended by crossterm's portability note.

Mouse reported coordinates are matched to the exact `Frame::area()` captured during the most recent Ratatui draw, rather than an independently queried terminal size. Resize changes that area on the next draw and subsequent events use the new captured rect. Render-to-buffer tests locate tabs and first/middle/last visible process rows from TestBackend output and verify that the same coordinates resolve to the displayed objects at both `100×24` and `60×16`. Text selection with the terminal's native Shift modifier remains a terminal concern.

## Consequences

- No mouse path mutates state directly; it maps to the same actions/confirmations/key contract as keyboard input.
- Tabs, buttons, rows, Inspector actions and scrollbars have deterministic tested hit geometry.
- Ctrl+C and `q` still quit; mouse capture is disabled and the terminal restored on normal exit, error exit and unwind.
- Terminals that do not offer mouse reporting retain the unchanged keyboard experience.

Persistent list viewports are part of the mouse contract: selecting an already-visible row preserves the rendered viewport start, so the row cannot slide away beneath the pointer before a double click. Keyboard movement adjusts the start only when selection leaves the visible window; scrollbar dragging updates the start directly. Tabs use fixed label-only widths and never insert a selected prefix that shifts neighbors. Button rows are flowed from measured badge widths, and the screen body height is derived from that same flow.
