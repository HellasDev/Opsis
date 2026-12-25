# ADR 0019 — Linux journald through bounded journalctl JSON

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Linux needs a real Logs provider for bare-metal hosts, servers and SSH sessions. journald has no small stable in-process public client library. The `journalctl` binary provides machine-readable JSON and native cursors, but invoking it carelessly can block, localize output, allocate unbounded memory or admit argument confusion.

## Decision

`LinuxJournalProvider` resolves journalctl only from trusted absolute system paths: `/usr/bin/journalctl`, `/bin/journalctl`, `/usr/local/bin/journalctl` and `/run/current-system/sw/bin/journalctl`. It invokes the executable directly with an argument vector, never a shell. Locale is fixed to C and pager/color output are disabled.

Source discovery is bounded. It always offers All journal and Kernel journal, then runs a recent 2,000-record metadata query to discover up to 128 valid `_SYSTEMD_UNIT` names. Unit IDs use `journal:unit:<name>` and accept only bounded systemd unit-name characters. No user-supplied service name becomes a raw command string.

Each read requests JSON with the fixed output fields `__REALTIME_TIMESTAMP`, `__CURSOR`, `PRIORITY`, `_SYSTEMD_UNIT`, `SYSLOG_IDENTIFIER`, `_COMM` and `MESSAGE`. This avoids pulling oversized binary or structured journal payloads into memory. A separately tested parser maps:

- `__REALTIME_TIMESTAMP` microseconds to `SystemTime`.
- Syslog priority 0–7 to Critical/Error/Warning/Information/Verbose.
- `_SYSTEMD_UNIT`, then `SYSLOG_IDENTIFIER`, then `_COMM` to provider.
- Native `__CURSOR` to record identity.
- String or byte-array `MESSAGE` to one bounded plain message.

Initial reads ask for the newest `max_lines`, clamped to 500, in chronological order. Follow reads pass the opaque native cursor as one explicit `--after-cursor=<cursor>` argument and request the next bounded page. If journalctl reports a cursor/seek failure, the provider reads a fresh tail once and returns `reset=true`; permission and timeout errors are not retried. Empty new output retains the prior cursor.

Every process invocation captures stdout and stderr separately with reader threads, drains both pipes, enforces a 5 second deadline, kills and reaps a timed-out child, caps stdout at 8 MiB and stderr at 64 KiB, and reports output overflow. Permission denial is a restricted source error and never triggers elevation or credential requests. Missing systemd/journalctl is an honest unavailable/error state. The application stops polling a source after an unauthenticated permission failure until the user changes source or explicitly acts again.

## Consequences

- Linux developers and administrators get native journal follow and structured source selection without a daemon, agent or shell.
- The adapter works in minimal/container systems by reporting absence or restricted access rather than pretending empty healthy logs.
- Machine-readable parser and argument/cursor tests run whenever the Linux target is compiled; the Linux native CI job checks real source discovery/read availability without assuming a privileged or populated journal.
- macOS Unified Logging remains a separate native adapter because `log show` has different query, cost, permission and cursor semantics.
