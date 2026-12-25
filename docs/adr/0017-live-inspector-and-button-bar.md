# ADR 0017 — One live Inspector and one visible keyboard contract

- **Status:** accepted; duplicate `a` alias removed by ADR 0018
- **Date:** 2026-12-25

## Context

Enter had different meanings in different tabs: navigation on Overview, static details on Processes, Network and Storage, no detail surface on Services, and a log-specific details/actions split. Shortcut `a` opened yet another menu only on selected tabs. Operators could not predict whether Enter would inspect, navigate or run something, and background refreshes could leave a static popup stale.

At the same time, key hints changed unpredictably between tabs and lived as plain footer prose. Shortcut discovery depended on recalling the complete Help window.

## Decision

Every tab uses Enter to open the same live Inspector shell for its selected object: Attention item, Process, Interface, Socket, Service, Filesystem or Log entry. The upper pane contains all bounded structured fields and scrolls with PgUp/PgDn. A proportional scrollbar appears when it overflows. The lower pane is a separated contextual `ACTIONS` menu. The duplicate `a` alias originally described here was removed by ADR 0018.

Each domain defines only truthful actions:

- Process: guarded Kill when capability is available, then Refresh.
- Interface: All sockets, then Refresh.
- Socket: Inspect owning process only when that owner exists in the current process snapshot, then Refresh.
- Service: state-dependent Start/Stop/Restart, known related logs when available, then Refresh.
- Filesystem: All mounts when not already there, then Refresh.
- Log: filter by structured provider/event ID when present, then Refresh.
- Attention: open its owning view/filter through the structured target, then Refresh.

Mutating actions never execute directly from the Inspector menu. They open the existing named confirmation workflow. Destructive labels are visually warning-styled. Returning from confirmation or Inspector closes the popup and preserves the parent row selection.

The Inspector stores its last accepted domain value plus identity. After each collector envelope the application re-resolves that identity in the latest snapshot and updates the popup in place. Menus are regenerated from current capabilities and state, removing unavailable mutations immediately. If identity disappears, the last value stays visible with `LAST KNOWN` and only Refresh remains.

The Inspector itself has one keyboard contract on every tab: h/j/k/l or arrows move actions, PgUp/PgDn scroll details, Enter runs, Esc returns, q exits, and ? opens complete Help. q/Ctrl+C quit from every non-text state; text editing retains literal q as input.

Below the status/notice footer, Opsis renders a persistent button bar. On all normal tabs its primary row is `[h/l] tabs [j/k] select [Enter] open [Esc] back [q] quit [?] keys`. A second contextual row adds only bindings that really exist for that tab. Text entry gets typing/apply/cancel controls instead. Inspector, confirmations, Help and selection overlays replace the bar with their own literal controls. Wide terminals may combine both normal rows into one.

`?`/F1 remains the complete reference. No unbound mnemonic is displayed in the button bar.

## Consequences

- Enter is predictable: it always opens the selected object's live Inspector.
- Direct navigation from Overview becomes one explicit menu action rather than an exception.
- Every popup remains current while open and cannot offer stale destructive actions.
- The keyboard contract is visible without opening Help, while Help remains complete.
- The button bar consumes one to two terminal rows; table view capacities adapt and scrolling continues to keep the selected row visible.
