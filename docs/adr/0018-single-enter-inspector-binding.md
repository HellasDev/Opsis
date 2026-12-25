# ADR 0018 — Enter is the only Inspector entry binding

- **Status:** accepted
- **Date:** 2026-12-25

## Context

ADR 0017 made Enter and `a` open the same live Inspector on every tab. Two keys with identical behavior create redundant button clutter, invite the two paths to drift, and leave legacy service/log action overlays as dead alternatives.

## Decision

Enter is the only binding that opens the live Inspector or its embedded action menu. Remove `a` from normal-view key mapping, the button bar, Help, tests and documentation. Delete the legacy ServiceActions and LogActions overlays and their move/accept/cancel actions rather than leaving unreachable implementations.

The Inspector keyboard contract is unchanged: h/j/k/l or arrows move actions, PgUp/PgDn scroll details, Enter runs the highlighted action, Esc closes, q quits and ? opens Help. `a` has no binding outside literal text entry.

## Consequences

- One visible control and one code path represent opening and acting on a selected object.
- The primary button bar is shorter and has no duplicate action entry.
- Future action changes happen only in the Inspector path.
