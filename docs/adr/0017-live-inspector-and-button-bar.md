# ADR 0017: Live Inspector and visible key contract

- **Status:** Accepted; duplicate `a` binding removed by ADR 0018
- **Date:** 2026-12-25

## Context

Enter had different meanings on different tabs. Some views opened static details,
some had separate action overlays, and others had no detail surface. A static
popup could describe an object that had changed. Key hints also moved between
footer prose and Help, so users could not predict the same key across views.

## Decision

Enter opens one live Inspector shell for Attention, Process, Interface, Socket,
Service, Filesystem, or Log entry. Its upper pane contains all available fields
and scrolls with `PgUp`/`PgDn`. A lower action pane contains only valid actions.
Every menu includes Refresh.

Domain actions are limited to those with a real target: guarded process
termination; interface-to-All sockets; socket-to-known-owner; state-dependent
service actions and known logs; filesystem-to-All mounts; log provider and event
filters; Attention-to-owning-view; and Refresh. Mutations open the normal
confirmation flow. Returning preserves the parent selection.

The Inspector stores accepted values and domain identity. Each new snapshot
re-resolves that identity and updates the popup in place. If the target vanishes,
its last fields remain with `LAST KNOWN` and mutating actions disappear.

The Inspector has the same keys on every tab: `h/j/k/l` or arrows move actions,
`PgUp`/`PgDn` scroll details, Enter runs, Esc returns, `q` quits, and `?` opens
Help. Text states keep literal letters as input. `q` and `Ctrl+C` quit from every
non-text state.

Below the status line, a persistent button bar shows the shared controls and
then real shortcuts for the current context. Overlays replace it with their own
controls. Complete Help remains the single reference for every binding.
ADR 0018 removes the duplicate `a` path.

## Consequences

- Enter has one meaning everywhere, and the Inspector cannot offer stale
  destructive actions.
- Users can see common controls without opening Help.
- Button rows use measured flow. The body reserves their full height and keeps
  the selected row visible.
