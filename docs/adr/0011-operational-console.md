# ADR 0011 — Opsis is an operational host console

- **Status:** accepted
- **Date:** 2026-12-24

## Context

The original v1 was observational/read-only apart from confirmed process kill. Owner feedback: diagnosis without action is not enough for developers or sysadmins. They need to resolve the common failures they just found without leaving the console.

## Decision

Position Opsis as an operational console: observe, understand, act safely, verify. V1 adds guarded service start/stop/restart and graceful/force process termination. Read providers remain read-only; separate control capabilities/providers own mutations. Every action has immutable target identity, contextual action menu, confirmation preview, separate control worker, OS policy enforcement, bounded observation deadline and snapshot-confirmed outcome per section 4.10.

Arbitrary shell execution, configuration editing, firewall/network reconfiguration and fleet actions remain out of scope.

## Consequences

- Product usefulness is judged by resolving common developer/sysadmin tasks, not only displaying data.
- Safety comes from separate control boundaries and explicit confirmation, not from forbidding all actions.
- Services/Processes UI and phases must include action flows, outcome states and disposable-fixture tests.

