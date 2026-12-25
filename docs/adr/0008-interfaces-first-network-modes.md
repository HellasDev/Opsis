# ADR 0008: Interfaces-first Network mode

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

ADR 0003 opened on Interfaces only while socket adapters were missing. It
expected a later return to Listening/bound as the first view. Review of the
completed Network flow showed that interfaces are the better consistent entry
point on every platform: they establish host identity and connectivity before
the user narrows the view to sockets.

## Decision

Network always opens on Interfaces. `m` and `F2` cycle in this order:

`Interfaces -> Listening/bound -> All sockets -> Interfaces`

Capability changes never choose a different mode or overwrite the user's choice.

## Consequences

- Every platform presents addresses and link state first.
- Listening sockets are one keypress away; all sockets are two away.
- The shared interfaces and native socket decisions in ADRs 0003, 0004, and 0007
  remain separate.
