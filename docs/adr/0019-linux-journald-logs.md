# ADR 0019: Linux journald through bounded JSON reads

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Linux needs native logs on workstations, servers, and SSH hosts. journald has no
small stable in-process public client. `journalctl` provides JSON and native
cursors, but it can block, emit localized or unbounded output, and expose
different records based on the caller's journal access.

## Decision

`LinuxJournalProvider` resolves `journalctl` only from trusted absolute paths
and runs it directly without a shell. Locale is C; pager and color are disabled.
Source discovery offers All journal and Kernel journal, then uses a recent
2,000-record metadata query to find at most 128 valid unit sources.

Reads request only `__REALTIME_TIMESTAMP`, `__CURSOR`, `PRIORITY`,
`_SYSTEMD_UNIT`, `SYSLOG_IDENTIFIER`, `_COMM`, and `MESSAGE`. The parser maps
priority 0–7 to Opsis severity, timestamp microseconds to `SystemTime`, the
first available unit or identifier to provider, and the native cursor to record
identity. Byte-array and string messages become one bounded plain message.

An initial page requests the newest count up to a hard 500 in chronological
order. Follow uses one `--after-cursor=<cursor>` argument. A cursor failure
falls back once to a fresh tail marked `reset`; permission and timeout failures
do not retry. Empty output keeps the previous cursor.

Each child has isolated input, separately drained stdout and stderr, a 5-second
deadline, kill and reap on timeout, 8 MiB stdout cap, and 64 KiB stderr cap.
Permission denial is restricted access; missing systemd or journalctl is an
explicit absence. The application stops automatic polling after an unauthenticated
permission failure until the user changes source or requests it again.

## Consequences

- Linux gets native follow and structured sources without a daemon, agent, or
  shell.
- Container and restricted-user states are visible instead of looking empty.
- User and System unit sources are added separately in ADR 0029.
