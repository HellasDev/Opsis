# ADR 0014 — Log investigation and truthful list scrollbars

- **Status:** accepted
- **Date:** 2026-12-25

## Context

A readable but non-selectable log stream leaves an operator unable to inspect one failure or narrow the view to its source. Pausing by changing to a relative end offset also lets an already in-flight page move what the reader sees. Separately, long lists kept selection visible but gave no proportional overview of position, and source labels with access restrictions were only explained after selection.

## Decision

`LogEntry` carries structured severity, provider, event ID, native record ID and the bounded message payload. The table shows a word-form level column and applies semantic severity style as reinforcement. Processors preserve message text as untrusted display data. Windows maps its native level, provider, Event ID and Event Record ID into these fields.

Logs selection is an index into the retained source entries. Follow mode selects the newest entry. Moving away freezes an exclusive viewport end at the current retained length. New pages may still arrive from an in-flight request, and bounded retention may drop the oldest rows, but appended rows are outside the frozen window. Selection shifts only by rows dropped from the ring. `f` resumes and returns to the newest visible entry; `End` reveals and selects the retained tail without enabling follow.

`Enter` opens the selected entry as a scrollable details overlay containing source, UTC timestamp, level, provider, event ID, native record ID and the full bounded payload. `a` opens a contextual menu containing only investigation actions that the structured data can justify: open details, filter by provider, and filter by event ID. Choosing a filter pauses at the current retained tail and selects the newest matching row. Opsis does not infer a process or service target from log prose.

A permission failure on one channel marks that source as `restricted` in shared state. The main pane states that the current account cannot read it and that Opsis will not elevate or request credentials. The picker shows the marker beside the full wrapped native label and keeps other sources available.

All overflowing tabular views render a proportional vertical scrollbar in reserved right padding, with its track aligned to body rows. Its position is the first visible row and its viewport extent is the body capacity. The thumb follows selection and viewport movement. Lists that fit show no scrollbar. Logs calculate position and extent in visual rows when wrapping is enabled. The source picker calculates wrapped label height explicitly so a selected long label remains visible; the go-to overlay subsets its list around the selection and shows the same bar.

## Consequences

- Operators can isolate one entry, read its complete bounded details and pivot to provider or event ID without leaving Opsis.
- Log actions remain diagnosis and navigation. Mutating actions require an explicit service/process domain target and its own confirmation contract.
- Scrollbars verify position rather than replacing keyboard selection or changing the table content width.
- No access prompt or elevation flow is added; native account policy remains authoritative.
