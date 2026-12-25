# ADR 0026 — Stable list viewports, tabs and measured button flow

- **Status:** accepted
- **Date:** 2026-12-25

## Context

The first mouse implementation recomputed table viewports by centering on the selected index. Clicking a visible middle row therefore selected it and the next frame re-centered the list, moving that row away from the pointer before a double click. Overview Attention and Logs had the same source of instability.

The tab strip inserted a two-cell selection glyph only into the active tab, shifting later labels whenever the active tab changed. Button rows also used fixed width thresholds, so strings could clip while hit-testing assumed different rows.

## Decision

Each selectable list owns a persistent viewport start: Attention, Processes, Interfaces, Sockets, Services and Storage. Rendering and hit-testing call the same `list_start` calculation. Moving selection only shifts the start when the new selection lies outside the current window; selecting a visible row preserves the start. Scrollbar dragging sets the start directly. Keyboard navigation, identity restoration and resize reconcile the stored start against current rows and capacity.

Logs retain an entry-position view start separately. A visible log click stores the effective start before selecting its raw entry; wrapped logs expand from that stored start and only move it when selection leaves the visible range.

Tabs draw no moving prefix. Each label has stable width and selected state is expressed by semantic style. At compact width a one-cell gap fits all six tabs; wider terminals use two cells.

Button badges are flowed into as many rows as their measured key+label widths require. `screen_areas` uses that measured flow to reserve the exact button height, and `button_command_at` reads the same layout. Processes also stays compact until its complete noncompact column/gutter minimum fits.

Render-to-buffer tests activate every tab and verify label x positions stay fixed. They click first/middle/last rendered process rows, redraw, and verify the same process remains under the same screen row at both 100×24 and 60×16.
