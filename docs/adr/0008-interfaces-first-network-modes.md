# ADR 0008 — Interfaces-first Network mode

- **Status:** accepted
- **Date:** 2026-12-24

## Context

ADR 0003 temporarily opened Network on Interfaces only until socket tables existed, then planned to restore Listening/bound as the default. The project owner prefers Interfaces as the permanent first view, followed by Listening/bound and then All sockets.

## Decision

Network always starts in Interfaces, including on platforms with full socket support. `m`/`F2` cycles:

`Interfaces -> Listening/bound -> All sockets -> Interfaces`

Capabilities no longer change the selected mode automatically and the mode choice is never overwritten by a collector event.

## Consequences

- The landing view shows addresses, state and traffic immediately.
- Listening sockets are one keypress away; All sockets are two keypresses away.
- Shared-first and native socket decisions in ADR 0003/0004/0007 remain unchanged.

