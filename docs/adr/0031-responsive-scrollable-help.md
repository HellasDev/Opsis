# ADR 0031 — Responsive, scrollable complete Help

- **Status:** accepted
- **Date:** 2026-12-25
- **Related:** ADR 0017, ADR 0030

## Context

ADR 0017 made `?`/`F1` the single authority for every binding, but the Help renderer always split an 88-column modal into two columns. A real Fedora PTY audit showed that at `80×24` many rows were cut at the column boundary and at `60×16` both horizontal and vertical clipping removed most of the key reference. The complete Help contract therefore failed on the primary SSH and compact profiles.

## Decision

The Help window uses measured content geometry. Its maximum outer width is 90 columns, leaving an inner text area and one reserved scrollbar column. It selects two columns only when the measured widths of both left and right groups fit; otherwise it presents the same headings and bindings in one logical column. The single-column order is Navigation, Modals and Text, Lists and Processes, View Keys, then Quit/Close.

When content rows exceed the modal viewport, the overlay shows a proportional scrollbar and the title includes `j/k scroll`. `j/k` or Up/Down scroll one row, PgUp/PgDn scroll eight, and Home/End reach the first/last content row. The mouse wheel uses the same path. Click and drag on the Help scrollbar share the normal proportional `ScrollArea` geometry and hit testing. The footer and button bar publish the literal scroll, close and quit controls. When all content fits, the title omits the scroll hint and no scrollbar is drawn.

At `120×36` the complete reference is visible in two columns. At `80×24` and `60×16` it is a scrollable single column; all segments, including the final Quit/Close rows, are reachable without truncation.

## Consequences

- The same complete reference remains one window; there are no size-specific hidden bindings or separate help pages.
- Compact and standard layouts favor readable complete lines over squeezing two columns.
- Keyboard and mouse expose equivalent scrolling, and no drawn scrollbar is inert.
- Rendered-buffer tests cover overflow geometry and all regions; the Fedora PTY matrix covers keyboard, real SGR mouse drag and resize.
