# ADR 0024: Service-to-log navigation with a pending source

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

A Linux service can identify its journal source as `journal:unit:<unit>` before
the user has opened Logs. The Logs source list may not yet be populated. Hiding
the relationship until that list arrives makes navigation depend on visit order;
choosing the first listed source would open the wrong logs.

## Decision

The Service Inspector offers related logs whenever the service snapshot contains
a non-empty source ID. Accepting closes the Inspector, switches to Logs, and
selects that ID. If the source list already exists, the entry is selected. If
not, it is added with a native-derived label. If discovery is in progress,
`pending_source` keeps the ID, clears the old page, cursor, and selection, then
resolves the source when discovery finishes.

If source discovery omitted the known unit, Opsis adds the exact provider-derived
source because the service manager is authoritative for its identity. It never
falls back to All journal for a known unit. A normal cold Logs visit still
chooses the first available source.

## Consequences

- Service-to-log navigation works on first use and across background timing.
- Opsis selects the known source without guessing from display text.
- Future service managers can use the same domain-neutral navigation path.
