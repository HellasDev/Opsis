# ADR 0030 — Immediate first Logs page after source discovery

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Log source listing is deliberately slower and more expensive than page refresh, so ADR 0027's Logs scheduler used the Services retry interval for source discovery and one Logs-domain due timestamp for both listing and reading. A live Fedora PTY audit found that the timestamp remained ten seconds in the future after a fast source listing completed. Entering Logs showed the selected source title but stayed on `Loading log page…` for 10.1 seconds before reading a command that normally completes in milliseconds. Choosing another source could also inherit the previous page's cooldown.

## Decision

Source-listing failures keep their existing slow retry interval. When a source-list result succeeds, its Logs-domain cooldown is removed so the selected or pending source can issue its first page request on the next scheduler tick. The page then uses the configured Logs cadence.

Selecting a source or accepting `Open related logs` makes Logs due immediately. A pending service-to-log source still survives a cold source listing; successful discovery resolves it to the exact System or User unit before the immediate page read. Opening related logs signals that a refresh is required, and accepting a source from the picker explicitly invalidates the prior selection's cooldown.

The complete Help overlay also keeps its standard-width lines inside the measured right column. The mouse drag instruction uses a shorter separator and has a rendered-buffer assertion at 120×36.

## Consequences

- The first useful page becomes visible at the normal provider speed instead of waiting for a Services-scale retry timer; the Fedora audit changed from 10.1 seconds to entries present at the first 0.5-second sample.
- Failed source discovery does not become an unattended rapid retry loop.
- Page refreshes retain their configured cadence after the first immediate read.
- A source change never shows entries from the newly selected source with the old source's cooldown state.
- The Linux PTY audit and regression test run alongside the existing fake-provider scheduler tests; the real-time proof is recorded in `docs/verification/2026-12-25-fedora-45-linux-pty.md`.
