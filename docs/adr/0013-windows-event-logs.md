# ADR 0013 — Native Windows Event Logs with bounded follow

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Opsis needs a real Logs view for diagnosing hosts instead of an empty provider. Windows exposes operational records through Event Log channels and the Event Log API (`wevtapi.dll`). A log can be high volume, contain hostile text or very large event payloads, and deny access to a selected channel without disabling the other sources.

## Decision

The Windows adapter enumerates native channel names through `EvtOpenChannelEnum`. It returns at most 512 labels, prioritizes System, Application, Security, Setup and ForwardedEvents, then sorts the rest by name. The default is therefore a useful operational channel when those entries exist.

Each read queries the channel in reverse record order. An initial read returns at most 200 entries from the application and a follow read at most 500, with the provider enforcing a lower hard cap of 500 regardless of the caller. The opaque cursor is the adapter's Event Record ID. A follow read collects records newer than that cursor; if the log was cleared or the cursor is ahead of the channel, the returned page is marked `reset` and starts a fresh tail. An invalid cursor also resets. Event records are reversed into chronological display order before return.

The API renders event XML into a bounded 256 KiB UTF-16 buffer. A separately tested XML parser extracts the record ID, timestamp, provider, event ID, level and EventData/UserData values. It emits one capped plain message per event, not raw XML. This keeps the UI readable and ensures payload text is still sanitized at the presentation boundary. Access denied is reported as a permission error; missing channels and other native failures are provider errors. No read grants permission, elevates or retries a mutation.

Shared application state owns a 2,000-entry ring, keeps the current cursor, and merges only returned newer entries. Paused follow keeps the viewport anchored as an in-flight page arrives. `F3`/`f` resumes at the tail and `F4`/`w` wraps lines. `F2`/`m` opens the full-label source picker; `g` also searches known log sources. Filtering applies to visible log messages.

## Consequences

- Windows users get native Logs without a bundled tailer, shell command or service.
- At most recent 500 records per follow poll can be returned; when a busy channel advances farther, the adapter returns the newest page and drops the older intervening records rather than allowing unbounded memory.
- Channel enumeration is bounded. Channels outside the first 512 are not advertised on unusually large installations until a later channel-management ADR expands discovery.
- Linux journald and macOS Unified Logging remain separate native slices and keep honest unsupported providers until implemented and verified on their hosts.
