# ADR 0031: Responsive, scrollable Help

- **Status:** Accepted
- **Date:** 2026-12-25
- **Related:** ADR 0017, ADR 0030

## Context

ADR 0017 made `?` and `F1` the complete key reference, but Help always split its
88-column body into two columns. At `80×24`, rows were clipped at the boundary;
at `60×16`, horizontal and vertical clipping hid most bindings.

## Decision

Help measures its contents. Its outer width is at most 90 columns, including an
inner scrollbar column. It uses two columns only when both measured groups fit;
otherwise it uses one. Single-column order is Navigation, Modals and Text, Lists
and Processes, View Keys, then Quit/Close.

When rows overflow, the title shows `j/k scroll` and a proportional scrollbar
appears. `j`/`k` and Up/Down scroll one row, `PgUp`/`PgDn` scroll eight,
`Home`/`End` reach the ends, and the wheel uses the same path. The Help scrollbar
uses the shared track geometry and drag hit-testing. If everything fits, the
scroll hint and bar are omitted.

At `120×36`, the whole reference fits in two columns. At `80×24` and `60×16` it
is one scrollable column and every line remains reachable.

## Consequences

- One Help window contains every binding on every supported size.
- Compact layouts favor complete readable lines over two narrow columns.
- Keyboard and pointer input expose the same scrolling behavior.
