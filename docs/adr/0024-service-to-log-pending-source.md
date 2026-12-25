# ADR 0024 — Service-to-log links carry a pending native source

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Linux systemd services identify their journal source as `journal:unit:<unit>`. A user can open Services and its Service Inspector before ever visiting Logs, so the Logs source listing and collector have not run. Offering `Open related logs` only when that listing happened to be populated made a known relationship disappear. Selecting the first listed source would be incorrect.

## Decision

A Service Inspector offers `Open related logs` whenever the authoritative service snapshot contains a non-empty `LogSourceId`; availability of the current UI listing is irrelevant. Accepting the action closes the Inspector, switches to Logs and calls `LogsState::select_source_id`.

If source listing exists, the exact ID is selected; if absent, it is appended with a native-derived label and selected. If listing has not yet arrived, `pending_source` retains the ID, clears stale page/cursor/selection and waits. When the Logs collector returns sources, the exact pending ID is selected; if a fast-changing discovery window omitted the unit, it is appended because the service manager supplied a known native identity. Otherwise a normal cold Logs visit still defaults to the first source (All journal on Linux/journald).

## Consequences

- Known service relationships remain reliable across first-use order and background timing.
- Opsis does not guess a source and does not fall back to All journal when a specific unit is known.
- The pending ID is domain-neutral, so future launchd/SCM providers can use the same navigation contract once they expose a verified source.
