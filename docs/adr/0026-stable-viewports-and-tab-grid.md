# ADR 0026: Stable viewports, tabs, and button flow

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Centering a table on every selected row caused a visible row to move after a
click, before the second click could activate it. Attention and Logs had the same
problem. The tab strip also inserted a selection prefix only into the active tab,
moving later labels, while fixed button thresholds could clip text and disagree
with hit-testing.

## Decision

Attention, Processes, Interfaces, Sockets, Services, and Storage store a
persistent viewport start. Rendering and hit-testing use the same calculation.
Selection changes move the start only when the new row is outside the visible
range. Selecting a visible row preserves the start. Scrollbar dragging sets it
directly; keyboard navigation, identity restoration, and resize reconcile it
against current rows and capacity.

Logs keeps a separate entry-position start. A click stores the effective start
before selecting the raw entry. Wrapped rows expand from that start and move it
only when the selected row leaves the viewport.

Tabs use stable label widths and semantic selected styling. They do not insert or
remove a moving marker. Button badges flow into rows according to measured key
and label widths. Layout uses that same flow to reserve body space and resolve
pointer targets. Processes remains compact until its full noncompact columns fit.

## Consequences

- A first click cannot move its row away before a second click.
- Activating a tab does not shift neighboring tab targets.
- Button text, reserved height, and clickable cells come from one measurement.
