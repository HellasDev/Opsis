# ADR 0015 — Overview Attention as an investigation queue

- **Status:** accepted; direct-Enter navigation superseded by ADR 0017
- **Date:** 2026-12-25

## Context

The Overview is the default landing screen. A passive summary ending in a few clipped sentences does not tell an operator what changed or where to go next. Printing a short list at the bottom also loses information when the terminal is short, while inventing a health score would misrepresent independent observations.

## Decision

Every concrete issue already derived from snapshots becomes an `AttentionItem` with severity, owning source, display text and a structured `AttentionTarget`. The report sorts errors before warnings and retains deterministic generation order inside each severity.

Overview renders Attention as a data table with a selection gutter and `LEVEL`, `SOURCE`, and `DETAIL` columns. The shared selection movement supports `j/k`, arrows, page keys and Home/End. The table has a bounded viewport with proportional scrollbar; no truncating `+N more` line replaces the remaining entries. The healthy message remains `No issues in inspected sources`; unsupported sources stay under `Not inspected`.

The original direct-Enter navigation below is superseded by ADR 0017: Enter opens the live Attention Inspector and the embedded `Open owning view` menu action applies this same structured target. Navigation never parses display text:

- Failed service: Services with a filter for its manager-native identity; the existing selected-service `a` workflow is then available.
- Full filesystem: Storage Capacity mode with the mount-point filter.
- Down non-loopback interface and interface-related collector issues: Network in the appropriate mode with the interface filter when applicable.
- Zombie or process-related issue: Processes with the zombie filter when the row describes zombies.
- Stale/partial resource collectors: their owning Processes, Network, Services, Storage or Logs view and appropriate mode.
- System summary: remains selected on Overview because there is no deeper host tab.

An `AttentionTarget` is application-owned navigation state. It cannot carry arbitrary commands, signals or service mutations. Any mutation remains on the destination domain's own capability check, explicit preview and confirmation path.

The Overview prioritizes Attention under height pressure. Host identity is one compact line. Load appears only when defined and enough height exists. Activity is omitted below its readable threshold before Attention loses its rows. At minimum supported terminal dimensions the list still shows a header and at least one actionable row when an issue exists.

## Consequences

- The landing screen becomes an active investigation queue while retaining a calm summary.
- Navigation is deterministic and testable without screen scraping or native side effects.
- The same target export can later support alerts or CLI links without coupling them to display text.
- New issue types must provide a truthful target and source or explicitly stay on Overview.
