# ADR 0029 — Linux current-user journals and scope-correct unit sources

- **Status:** accepted
- **Date:** 2026-12-25

## Context

ADR 0021 linked Linux System services to journald, and ADR 0028 added current-user systemd services. Reading a user service in Services could not reach its logs because `journal:unit:<unit>` addressed only the system unit and the journal provider did not offer user-journal sources. The official journal fields distinguish the trusted `_SYSTEMD_UNIT` and `_SYSTEMD_USER_UNIT` values; newer managers may also emit `UNIT` and `USER_UNIT`. Treating these namespaces as interchangeable could show an empty log or the wrong manager's unit.

## Decision

`LinuxJournalProvider` always offers `journal:all` and `journal:kernel`. It separately asks `journalctl --system` and `journalctl --user` for a bounded recent metadata page and discovers system units from `_SYSTEMD_UNIT` with `UNIT` as a compatibility fallback, and user units from `_SYSTEMD_USER_UNIT` with `USER_UNIT` as a compatibility fallback. Each query requests only those fields and at most 2,000 recent records. Invalid or unsafe names are rejected. The final source vector, including the two general sources, is capped at 128 entries.

When the current-user journal is readable, `journal:user-all` is offered as `User journal` before per-unit entries consume the remaining slots. User unit sources use `journal:user-unit:<unit>` and wrap in the native-format label `User unit · <unit>`. `journal:unit:<unit>` remains the System namespace. A cold service-to-log link uses the same labels if discovery omitted the unit.

A System unit read invokes `--unit=<unit>`; a User unit read invokes `--user --user-unit=<unit>`. These manager-supported selectors preserve the native unit matching semantics, including manager and coredump records that journalctl associates with the unit. All names still arrive as one literal argv entry from a trusted absolute executable; no shell is involved. The `--user` selector covers logs of the account running Opsis, and each read remains subject to that account's journal access and host persistence policy. A missing user journal does not remove the general sources or fail system discovery.

Provider attribution prefers the trusted native unit fields before the syslog identifier and command name. Read cursors, output fields, limits, timeouts and error handling remain those in ADR 0019.

## Consequences

- A current-user systemd service can open its own journal directly, including before Logs has been visited.
- System and user units with the same text name remain separate sources and use different native filters.
- A restricted, absent or non-persistent user journal is represented by missing/restricted sources or read errors; Opsis does not elevate or substitute system logs.
- Linux native CI checks source count, optional user-journal access and scope-prefixed service links on real hosts; compile-only checks do not claim runtime coverage.

## References

- [journalctl source and filtering options](https://www.freedesktop.org/software/systemd/man/latest/journalctl.html)
- [systemd special journal fields](https://www.freedesktop.org/software/systemd/man/latest/systemd.journal-fields.html)
