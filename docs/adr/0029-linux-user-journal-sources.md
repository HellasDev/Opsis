# ADR 0029: Linux current-user journals and unit sources

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

ADR 0021 linked System services to journald, and ADR 0028 added user systemd
services. A user service could not reach its logs because the adapter offered
only system unit sources. System and user units can share the same name, so
treating their identifiers as interchangeable could select the wrong manager.

## Decision

The journal provider always offers All journal and Kernel journal. It separately
queries `journalctl --system` and `journalctl --user` for a bounded recent
metadata page. System units use `_SYSTEMD_UNIT`, with `UNIT` as a compatibility
fallback. User units use `_SYSTEMD_USER_UNIT`, with `USER_UNIT` as fallback. Each
query requests only the required fields and at most 2,000 records. Invalid or
unsafe names are rejected, and the combined source list is capped at 128.

When the current-user journal is readable, `journal:user-all` is offered before
per-unit user sources. User sources use `journal:user-unit:<unit>` and the label
`User unit · <unit>`. System sources keep `journal:unit:<unit>`. A cold
service-to-log link creates the same scoped label if discovery omitted the unit.

A System unit read uses `--unit=<unit>`. A User unit uses
`--user --user-unit=<unit>`. Each selector is one literal argument to the
trusted executable; no shell is involved. Access and persistence remain those of
the account running Opsis. A missing user journal does not remove the general
sources or fail system discovery.

## Consequences

- Current-user services can open their own logs before Logs has been visited.
- System and user units with the same name remain separate.
- Missing, restricted, or non-persistent user logs are explicit; Opsis does not
  elevate or substitute system logs.

## References

- [journalctl source and filtering options](https://www.freedesktop.org/software/systemd/man/latest/journalctl.html)
- [systemd journal fields](https://www.freedesktop.org/software/systemd/man/latest/systemd.journal-fields.html)
