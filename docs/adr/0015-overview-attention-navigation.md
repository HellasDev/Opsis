# ADR 0015: Overview Attention as an investigation queue

- **Status:** Accepted; direct Enter behavior superseded by ADR 0017
- **Date:** 2026-12-25

## Context

Overview should identify observed problems and help the user reach them. A
clipped summary loses items on short terminals, and an aggregate health score
would hide the source and evidence behind the number.

## Decision

Overview derives concrete Attention items from completed snapshots. An item has
severity, source, display text, and a structured target. Errors precede warnings;
equal severity keeps deterministic order.

Attention is a selectable table with `LEVEL`, `SOURCE`, and `DETAIL`, a viewport,
and a scrollbar. It does not replace remaining rows with a `+N more` sentence.
Enter opens the live Inspector described in ADR 0017. Its owning-view action
uses the structured target:

- Failed service to Services with manager identity and scope.
- Full filesystem to Storage Capacity with the mount filter.
- Down interface or collector issue to Network with the applicable mode and
  filter.
- Zombie process issue to Processes with the zombie filter.
- Stale or partial source to the owning view and mode.
- A system summary remains on Overview because no deeper host view exists.

The target cannot carry a command, signal, or mutation. Any action on the
destination still uses that domain's capability, preview, and confirmation.
Uninspected sources appear separately and are not counted as healthy.

## Consequences

- Overview helps find and investigate real issues without inventing a score.
- Navigation is deterministic and testable without parsing display text.
- New issue types must supply a valid target or remain on Overview.
