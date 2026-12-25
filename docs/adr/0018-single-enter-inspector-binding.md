# ADR 0018: Enter is the only Inspector entry binding

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

ADR 0017 temporarily allowed both Enter and `a` to open the same Inspector. Two
keys for one action add clutter and can diverge as the interface changes. The
old service and log action overlays also remained reachable through `a`.

## Decision

Enter is the only normal-view binding that opens the Inspector or its action
menu. Remove `a` from key mapping, the button bar, Help, tests, and documentation.
Remove legacy service and log overlays and their actions instead of keeping
unreachable implementations.

Inspector controls do not change: `h/j/k/l` or arrows choose an action,
`PgUp`/`PgDn` scroll details, Enter runs it, Esc closes, `q` quits, and `?` opens
Help. `a` has no binding outside text entry.

## Consequences

- One visible control and one code path open an object and its actions.
- The primary button bar contains no duplicate entry.
- Future action changes apply only to the Inspector path.
