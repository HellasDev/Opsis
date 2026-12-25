# ADR 0011: Opsis as an operational console

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

The first scope was observational apart from confirmed process termination.
Inspecting a failed service or process is often the start of resolving a problem.
Developers and administrators need a small set of safe actions in the same tool
that found the target.

## Decision

Opsis combines observation, explanation, guarded action, and verification.
Version 1 adds graceful and forceful process termination and service start, stop,
and restart. Read providers stay read-only. Separate control providers perform
mutations with immutable target identity, a contextual menu, a confirmation
preview, a bounded outcome check, and enforcement by the OS or service manager.

Arbitrary shell execution, configuration editing, network or firewall changes,
and fleet actions remain outside scope.

## Consequences

- The product is measured by whether it helps complete common developer and
  administrator tasks.
- Safety comes from target validation, separate control boundaries, and explicit
  confirmation.
- Process and service views need complete action, outcome, and failure states.
