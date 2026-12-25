# ADR 0030: Immediate first Logs page after discovery

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Log source discovery is more expensive than reading a page, so ADR 0027 used the
slower service interval for discovery and one shared Logs due time. After a fast
source listing, that time could remain ten seconds in the future. Opening Logs
showed the source title and `Loading log page…` for 10.1 seconds. Switching
sources could inherit the previous source's cooldown.

## Decision

A failed source listing keeps its slow retry interval. Successful discovery
clears the Logs-domain cooldown so the selected or pending source can request its
page on the next scheduler tick. Page refreshes then use the configured Logs
interval.

Selecting a source or accepting Open related logs makes Logs due immediately and
invalidates the previous selection's cooldown. A pending service-to-log source
survives cold discovery and selects the exact System or User unit before the
first page read.

The Help layout fix made in the same audit keeps the mouse-drag instruction
inside the measured right column at 120 columns.

## Consequences

- The first page loads at provider speed rather than after a service-scale
  timer. On the audited Fedora session, entries appeared at the first 0.5-second
  sample instead of after 10.1 seconds.
- Failed discovery still avoids rapid unattended retries.
- Changing source cannot reuse the old source's cooldown.
