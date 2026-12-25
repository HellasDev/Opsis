# Opsis Technical Plan

**Status:** Living specification

**Product and repository:** Opsis

**Package and executable:** `opsis`

This document defines the product, architecture, and verification requirements
for Opsis. The implementation may add detail, but it must not silently conflict
with these rules. Changes to public behavior, security boundaries, platform
support, or architecture require an update to this document and an ADR.

## Project priorities

Three requirements govern every change.

### 1. Design before implementation

Read the relevant contract and existing code before writing code. State the
intended behavior, affected boundaries, platform impact, failure states, tests,
and UI checks for each change. Work in small, complete increments that compile,
pass tests, and can be reviewed.

Use primary documentation or a recorded experiment when a native behavior is
uncertain. If the specification is wrong, correct it before changing the
implementation. Add no abstraction, dependency, command, or background service
without a current requirement.

Correctness includes the unhappy paths. Empty data, missing permissions, slow or
failed sources, stale snapshots, resizing, cancellation, shutdown, and terminal
restoration must behave as deliberately as successful requests.

### 2. Cross-platform by design

Linux, macOS, and Windows are first-class targets on computers and servers. All
shared behavior belongs in OS-neutral core, application, and UI code. Native
APIs, external commands, OS paths, and target checks belong under
`src/platform/`; target selection belongs in `src/platform/mod.rs`.

The same domain concepts, keys, state names, and safety rules apply everywhere.
When an operating system cannot provide a fact or operation, Opsis reports that
limit through its capability model. It does not imitate data from another OS.

Compilation alone does not establish support. A claimed feature needs native
provider tests and a recorded terminal test on the target. Shared tests and
target-specific checks protect shared behavior and native integration.

### 3. The visible experience is part of the product

The user should be able to open Opsis, understand the host, reach a relevant row,
inspect it, and perform an allowed action without guessing. This applies to
startup, loading, errors, permission limits, small terminals, slow SSH links,
color-free output, and exit.

Prefer clear hierarchy, aligned data, restrained color, short wording, and stable
selection. Decoration must not compete with host data. The TUI uses its normal
text header; the Opsis logo belongs in the README and native launcher assets,
not inside the terminal interface.

When requirements compete, reduce scope. Correctness, platform integrity, and a
usable interface are not optional parts of a release.

## 1. Product contract

Opsis is a keyboard-first terminal application that inspects the machine on
which it runs. It provides six views:

- **Overview:** host identity, CPU, memory, capacity, activity counts, and a
  selectable Attention list for concrete problems.
- **Processes:** identity, owner, resource use, state, command details, and
  guarded termination.
- **Network:** interfaces, addresses, traffic rates, TCP and UDP sockets,
  connection state, and best-effort process ownership.
- **Services:** native services, current state, related logs where known, and
  guarded start, stop, and restart actions.
- **Storage:** mounted filesystems, mount type, capacity, availability, and
  read-only state.
- **Logs:** bounded pages from native log sources, follow and history controls,
  filtering, and structured entry inspection.

Opsis is an operational console: observe a problem, inspect the target, perform
a guarded action when one is valid, then check a fresh snapshot. Read providers
remain read-only. Mutating operations use separate control capabilities.

### 1.1 Local and SSH use

Opsis runs on the inspected host. The user either opens a terminal there or runs
`opsis` after connecting through SSH. OpenSSH supplies a pseudo-terminal; the
application sees ordinary terminal input and output.

- Local and SSH sessions use the same application and collectors.
- SSH is not a provider or data source. Opsis does not change behavior based on
  `SSH_CONNECTION`.
- Opsis needs no daemon, agent, listening socket, remote protocol, account, or
  service.
- It makes no outbound application requests and does not resolve addresses with
  DNS.
- Closing an SSH session ends the process. A new session starts with a fresh
  view.

### 1.2 Scope

Version 1 can gracefully or forcefully terminate a selected process where the
OS supports it, and start, stop, or restart a selected service through its
manager. Arbitrary shell commands, signal selection, process trees,
configuration editing, firewall or interface changes, mount changes, fleet
management, historical metrics, and alerting are outside this scope.

### 1.3 Product qualities

The order of importance is: correct meaning, honest missing data, responsive
input, bounded resource use, clear degraded states, and visual polish. A smaller
truthful view is preferable to a fuller view that presents guesses as facts.

## 2. User experience

### 2.1 Opening and first view

Bare `opsis` is the normal command. It requires no setup, account, network
connection, or elevation. `--help` and `--version` work without a terminal and
do not enter the TUI.

Validate arguments, configuration, terminal support, and display capabilities
before entering raw mode or the alternate screen. A startup error is printed in
ordinary terminal text with a useful correction. `TERM=dumb`, redirected input,
or redirected output fails before the TUI starts.

Enter the structured view without a splash screen or blocking capability scan.
Start collectors asynchronously. Each region shows Loading, data, or an honest
empty, partial, unsupported, permission, or error state. Slow services or logs
do not delay host identity or the first system data.

The terminal session owns raw mode, the alternate screen, cursor visibility,
and mouse capture. Restore them in reverse order on normal exit, handled errors,
and unwinding. A main-thread panic reaches Ratatui's restoration hook. A worker
panic becomes a source error without writing a backtrace over the TUI.

### 2.2 Layout

The reading order is header, tab bar, active view, status or notice line, and a
button bar with real shortcuts. The active view receives the remaining height.
Overlays replace the body and provide their own controls.

The six tabs always appear in this order: Overview, Processes, Network, Services,
Storage, Logs. `1` through `6` select a tab directly. Overview is the default.

The layout is responsive:

- At roughly `120×40`, views show fuller columns and may use a details area.
- Near `80×24`, the primary SSH layout keeps essential columns visible.
- Near `60×16`, secondary columns are removed before primary values are
  compressed. All primary flows and complete Help remain available.
- Below the supported minimum, a short message shows the current and required
  dimensions. Resizing restores the previous view. `Ctrl+C` still exits.

Resizing does not reset filters, sorting, selection, log follow state, or an
open Inspector. Headers, rows, tabs, buttons, and scrollbars come from measured
layout functions shared by drawing and pointer hit-testing. Pointer targets
cannot drift from the text or rows they represent.

#### Overview

Overview combines existing snapshots into a compact reading. Host identity,
operating system, uptime, and sample age share a short header. Pressure rows show
CPU, memory, swap when available, load average where defined, and the fullest
capacity-bearing filesystem. Bars have equal widths and values share a column.
Activity counts use aligned cells rather than a sentence.

Attention is a selectable, scrollable table with `LEVEL`, `SOURCE`, and `DETAIL`
columns. Errors precede warnings; items with equal severity keep deterministic
order. Each item carries a structured `AttentionTarget`. `Enter` opens its live
Inspector, and the owning-view action applies that target without parsing display
text. Sources that were not inspected are listed separately from healthy
sources. A concrete issue uses a specific message; an inspected source with no
issue does not imply the entire host is healthy.

Under height pressure, host identity stays compact, optional load is omitted
when undefined or unreadable, and Activity is removed before Attention loses its
ability to show an actionable row.

#### Processes

Processes starts sorted by CPU descending, then memory descending, then PID
ascending. Essential columns are PID, user, CPU, memory, state, and command.
Wider layouts can include parent PID, resident bytes, threads, or start time.
Command summaries keep the executable or leading command visible and truncate
the end. The Inspector shows the complete bounded executable path and argument
vector.

CPU is a delta over the sampling window. `100%` means one logical CPU, so a
multithreaded process can exceed it. Before two valid samples, CPU is unavailable
rather than zero. Process identity is PID plus start time where available.

#### Network

Network has three modes in this order: Interfaces, Listening/bound, All sockets.
Interfaces is always the initial view. `m` and `F2` cycle the modes. Collector
events never change the selected mode.

Interface rows show name, state, a primary address and prefix, and RX/s and TX/s
where rates exist. The primary address is the first IPv4 address if present,
otherwise the first IPv6 address; `+N` indicates additional addresses. Details
show every address, MAC, MTU, link speed, loopback and administrative state,
rates, and cumulative totals. Administrative state and operational link state
remain separate. A counter reset yields an unavailable rate, not a spike.

Socket rows show protocol, local endpoint, remote endpoint when present,
canonical state, and process when ownership is known. Addresses are numeric and
IPv6 addresses are bracketed. Long IPv6 endpoints are shortened in the middle
while preserving both ends and the port. The Inspector always shows the full
endpoints. UDP is shown as bound or connected; it is not presented as listening.

#### Services

Service rows show a manager-native name, readable state, and detail. Display
name, description, native state detail, and scope appear in the Inspector.
Identity is manager scope plus native name. State is always a word; color only
reinforces it.

`Failed` requires a current authoritative failure state from the service
manager. A retained exit code after a stopped service does not prove a current
failure and remains detail. Linux supports the System and readable current-user
systemd managers. macOS selects the active launchd domain according to effective
privilege. Windows uses the Service Control Manager.

#### Storage

Storage shows Capacity first and All mounts second. Capacity contains local and
remote filesystems with capacity and excludes pseudo filesystems. All mounts
also includes pseudo or virtual entries and mounts whose capacity is unknown.

Rows show mount point, filesystem type, capacity or usage, and availability or
read-only state as space permits. Details show source, type, total, used, free,
available, and read-only state. Free space and space available to the caller are
different values and remain separate when the provider supplies both. Missing
capacity is unavailable, never zero. Remote mounts can block a statistics call,
so they run in the storage collector and cannot freeze another view.

#### Logs

Logs shows a source selector, mode line, and message list. Each entry contains a
timestamp when present, level, provider, event ID, record ID, and bounded message.
Severity is a word as well as color. The Inspector shows the complete bounded
payload and supports actions justified by structured data, such as filtering by
provider or event ID.

Follow keeps the newest page visible. Moving into history pauses follow without
moving the viewport when an in-flight page arrives. `f`/`F3` resumes at the tail;
`w`/`F4` wraps lines; `/` filters displayed entries. The application retains at
most 2,000 entries and each read requests at most 500. The provider owns cursors.
An expired or invalid cursor returns a fresh page with `reset = true`; the UI
never guesses continuation from timestamps or message text.

Native source labels wrap in full in the picker. A denied source is marked
`restricted` and explained. Opsis does not ask for credentials or elevate.
Selecting a source or opening related logs invalidates the previous refresh
cooldown so the first page can load immediately after discovery.

### 2.3 Live Inspector and actions

`Enter` opens the same live Inspector shell for an Attention item, process,
interface, socket, service, filesystem, or log entry. The upper pane contains
all available fields and scrolls with `PgUp`/`PgDn` when needed. The lower pane is
a separated action menu. Only actions valid for the current object, state, and
capability appear.

Examples include guarded process termination; opening sockets belonging to an
interface; inspecting a socket owner that still exists in the process snapshot;
state-dependent service actions; a known related log source; a filesystem's All
Mounts view; log filters; and navigation from Attention to its owning view.
Every Inspector has Refresh.

The Inspector stores the accepted object and its identity. New snapshots update
it in place without closing it. If the object disappears, its last fields remain
readable and are marked `LAST KNOWN`; actions that require a live target are
removed. Mutating entries open their named confirmation flow. `Esc` cancels or
returns to the parent selection.

### 2.4 Data states and wording

Every source uses the same state model: Loading, Ready, Empty, Partial, Stale,
Error, Unsupported, and Privilege required. Initial failure is Error, not Empty.
A failed refresh retains the last good snapshot and shows its age and the
current reason. Partial data keeps readable rows and explains the limit.
Unsupported domains appear under not inspected rather than healthy.

A source that has not produced data cannot be shown as zero. A measured zero is
valid only when the native source reports zero. Network, service, log, storage,
and permission failures are shown in their own view and in Overview when they
are concrete source issues. A transient socket state such as `TIME_WAIT` is not
a host error.

Notices are short, specific, and actionable. Raw error codes remain diagnostic
detail, not the explanation. The interface language is English in v1, with
centralized strings so localization can be added later. Native names and log
messages remain unchanged except for safety sanitization.

### 2.5 Formatting

Capacity uses binary units: B, KiB, MiB, GiB, and TiB. Interface totals use
bytes; rates use bytes per second; link speed uses bits per second. Aggregate CPU
is `0–100%` of total capacity. Process CPU retains its per-logical-CPU meaning.
Ports are integers. Timestamps shown as UTC are labeled UTC.

Missing values use `—` in Unicode mode and `-` in ASCII mode. Explanations use
words because a marker alone does not say whether data was unavailable,
denied, or not sampled. Values and their units come from formatting helpers
rather than from free-form strings in views.

### 2.6 Tables, sorting, filtering, and navigation

All selectable tables share a grid: consistent column gutters, one reserved
selection cell, aligned text and numeric columns, and the same body origin.
Headers mark the active sort column and direction. The title shows the visible
row range and total. At compact widths secondary columns disappear before a
primary value is squeezed or a port is truncated.

Moving selection keeps the selected row in view. Selecting an already-visible
row preserves the viewport start. Keyboard scrolling changes that start only
when selection leaves the visible range. Every overflowing list has a
proportional scrollbar in reserved space, aligned with body rows. The thumb
reflects the real viewport; no bar appears when all rows fit. Wrapped logs and
wrapped picker labels calculate extent in visual rows.

`/` or `Ctrl+F` opens a one-line filter. Typing updates only the current
in-memory data. `Enter` leaves editing and keeps the query; `Esc` cancels and
restores the previous query. `s` or `F6` opens the sort picker for columns that
exist in the current mode. `S` or `Shift+F6` reverses direction. Sorting and
filtering never issue provider queries.

`g` or `Ctrl+P` opens a searchable go-to list containing destinations and known
log sources. It changes location only and cannot run commands or mutations.

### 2.7 Keyboard, mouse, footer, and Help

Keyboard input is always sufficient. Letter shortcuts are mnemonics where the
keyboard produces Latin letters. Essential actions also have arrows, number,
Tab, function-key, or Ctrl aliases so changing to a non-Latin layout does not
make them unreachable.

| Context | Key | Action |
|---|---|---|
| Normal view | `q`, `Ctrl+C` | Quit; `Ctrl+C` quits every state |
| Normal view | `Enter` | Open the live Inspector |
| Normal view | `1`–`6`, `Tab`, `Shift+Tab` | Select a view |
| Views | `h`/`l`, left/right | Previous or next view |
| Lists | `j`/`k`, up/down, `PgUp`/`PgDn`, `Home`/`End` | Move or scroll |
| Lists | `/`, `Ctrl+F` | Filter |
| Lists | `s`/`F6`, `S`/`Shift+F6` | Choose sort; reverse sort |
| Normal view | `g`, `Ctrl+P` | Open go-to |
| Normal view | `F1`, `?` | Open complete Help |
| Normal view | `r`, `F5` | Request refresh |
| Network, Storage, Logs | `m`, `F2` | Change mode or log source |
| Logs | `f`/`F3`, `w`/`F4` | Follow/pause; wrap |
| Processes | `c` | Review forceful termination |
| Confirmation | `Enter`/`y`, `Esc`/`n` | Confirm or cancel |
| Inspector | `h/j/k/l`, arrows, `Enter`, `Esc` | Choose action, run it, or return |

Text fields consume printable input literally, including `q`, `h`, `j`, `k`,
and `l`. `Enter` applies and `Esc` cancels. An overlay owns input until it
closes. `Ctrl+C` remains available.

The status line reports state or a notice. Below it, a persistent button bar
shows the shared primary controls and only shortcuts that exist in the current
context. A complete Help window contains every global, list, text-entry,
Inspector, confirmation, and view-specific binding. It uses two columns only when
both measured columns fit, otherwise one scrollable column. Keyboard, wheel, and
a draggable scrollbar reach every line at `60×16` and `80×24`; `120×36` can show
the full reference. There is no second action-menu alias for `Enter`.

Mouse capture is optional. After TUI initialization, Opsis enables reporting if
supported and disables it before terminal restoration. Clicking a tab or button
activates it. A click selects a row, Inspector action, Help line, or scrollbar
position. A second click within 500 ms and two terminal cells activates a row or
action. The wheel scrolls. A left drag on a scrollbar update track moves the real
selection and viewport. Pointer input maps to the same actions as keyboard input;
it never bypasses confirmation. Terminals without mouse reporting retain the
full keyboard experience.

### 2.8 Display profiles and safe text

Opsis detects capabilities instead of terminal brands. Color and Unicode can be
automatic, forced on, or disabled. `NO_COLOR` is respected unless explicitly
overridden. The ASCII profile covers the entire output: borders, separators,
selection markers, ellipses, sort arrows, bars, and scrollbar cells. Unicode
mode uses the chosen box and marker glyphs. Meaning never depends on color or a
particular glyph.

Inspected text is untrusted. Command lines, names, service descriptions, logs,
errors, and native labels can contain terminal controls or bidirectional text.
Before any value reaches a terminal cell, a streaming presentation sanitizer
removes or replaces C0 and C1 controls, ESC and C1 CSI, OSC, DCS, SOS, PM, APC
strings, their BEL or ST terminators, tabs, and bidirectional overrides. It
bounds output by display width without first copying the entire input into a
character vector. Cleanup happens at presentation; structured provider data is
not rewritten into display strings for identity or matching.

## 3. Architecture

```text
main and startup
  -> configuration and terminal lifecycle
  -> application state, actions, refresh policy
       -> domain types and pure rules
  -> bounded collector and control channels
       -> provider traits -> one platform implementation
  -> pure UI rendering and terminal input mapping
```

### 3.1 Boundaries

- **Core** defines OS-neutral records, capabilities, errors, pure calculations,
  sorting, filtering, and derived view state. It performs no blocking I/O and
  does not depend on Ratatui, Crossterm, or a platform module.
- **Platform** translates native data into core records. It is the only layer
  that knows OS APIs, native file formats, systemd, launchd, Windows services,
  commands, and target-specific compilation.
- **Application** owns tabs, selection, filters, snapshots, data states, refresh
  timing, action confirmation, and quit state. It never renders terminal cells.
- **UI** draws derived state and maps terminal events to application actions. It
  never calls an OS API, reads a host file, or decides whether a target exists.
- **Main** parses configuration and CLI input, sets up terminal protection,
  composes the application, and selects an exit code.

Replacing all providers with fakes must allow the whole UI to run, including
slow, failing, empty, partial, and unsupported sources. Adding another OS target
must not add platform branches to core, application, or UI.

### 3.2 Runtime model

Opsis uses standard threads and bounded channels. Blocking native work runs in
six read collectors for system, processes, network, services, storage, and logs,
plus separate workers for process control and service control. Terminal input
and rendering remain on the main thread.

Each collector owns its platform implementation. Provider traits do not require
`Send` or `Sync`, which allows stateful native samplers to remain on one thread.
Only owned snapshots, capability values, log pages, actions, and domain errors
cross a channel. Tests inject a platform factory with fake providers.

Each source has at most one outstanding request. A one-slot bounded mailbox
carries its result. If another scheduled tick arrives while that request is in
flight, the tick is coalesced rather than queued. A result that no longer matches
the selected source or request is ignored. A slow provider cannot delay another
source, block input, or leave a growing refresh queue.

Native calls can remain blocked inside an OS syscall. Rust cannot safely kill
such a thread. Opsis reports the source as slow and keeps the process responsive;
the source stays unavailable or stale until the call returns or Opsis exits.
Subprocess adapters own their child and can terminate and reap it at a deadline.

### 3.3 Source layout

```text
src/
├── main.rs, lib.rs
├── config.rs
├── terminal.rs
├── app.rs
├── app/
│   ├── action.rs
│   ├── refresh.rs
│   └── state.rs
├── core/
│   ├── capability.rs, error.rs
│   ├── process.rs, network.rs, service.rs
│   ├── storage.rs, log.rs, system.rs
├── platform/
│   ├── traits.rs, native.rs, unsupported.rs, command.rs
│   ├── linux/    # system, process, network, service, storage, logs
│   ├── macos/    # platform composition and native adapters
│   └── windows/  # platform composition and native adapters
└── ui/
    ├── layout.rs, theme.rs, widgets.rs, mouse.rs
    └── overview, processes, network, services, storage, logs
```

`docs/adr/` records architecture decisions. `docs/verification/` records actual
checks and their limits. `packaging/` contains native launcher assets.

## 4. Domain and provider contracts

Types use explicit units. Bytes, percentages, durations, and timestamps are not
named interchangeably. Unknown fields use `Option`; an empty value, an unreadable
value, and a zero measurement remain distinct.

### 4.1 Processes

A process record contains PID, optional parent PID and start time, name, optional
executable and argument vector, user, CPU, resident and virtual memory, state,
thread count where available, and priority where its meaning is portable.
Command arguments remain separate. `None` means unreadable; an empty vector is a
real empty argument list. Windows priority classes are not mapped to Unix nice
values.

CPU measures process CPU time over the provider's sampling interval. Memory is in
bytes. State names are mapped only when native meanings agree. Name is a label,
not identity. Sorting by PID does not establish object identity after PID reuse.

Graceful termination sends `SIGTERM` on Unix and reports only that the signal was
sent. Windows marks graceful termination unavailable. Forceful termination sends
the native forceful request: `SIGKILL` semantics on Unix and `TerminateProcess`
on Windows. Before either action, the control provider re-reads the PID and
requires the reviewed start time to match. A missing or changed start time is
refused. Opsis refuses to terminate itself. OS permission and protection remain
authoritative.

Confirmation is mandatory. `c` on Processes opens forceful termination review.
The Process Inspector offers graceful termination before forceful termination
when supported. Accepted means the OS accepted the request, not that the process
has exited. A later process snapshot is the evidence of disappearance. Opsis
never escalates from graceful to forceful termination automatically.

### 4.2 Network

A socket record contains protocol, numeric local and optional remote addresses,
state, optional process reference, and a provider-scoped identifier. IPv6 scope
information is preserved. Ownership is best effort and can be absent while the
socket data remains valid. Unix-domain sockets, packet capture, routes, DNS, and
firewall rules are outside v1.

TCP uses native connection states such as Listen, Established, TimeWait,
CloseWait, SynSent, and SynRecv. UDP rows use Bound or connected state because a
bound UDP socket does not prove that a process is listening.

Interface identity is provider-scoped. An interface has a name, optional display
name, MAC, MTU, link speed, administrative state, operational state, loopback
classification, and a list of addresses and prefixes. It can have several
addresses or none. Totals are bytes; rates are bytes per second; link speed is
bits per second. The adapter keeps the previous valid sample and returns no rate
when counters reset, an interface disappears, or no delta exists.

### 4.3 Services

A service is identified by manager scope plus native name. Scope is System or
User. Records contain a display name, optional description, state, native state
detail, and optional known log source. A service-manager identity never shares
an implicit lifetime or process with every process it starts.

Common states are Active, Inactive, Failed, Activating, Deactivating, and
Unknown. Native details remain in state text. A failed state requires current
authoritative evidence. A historical exit code stays detail.

Linux enumerates the System manager and current-user manager independently. One
unavailable manager leaves the other visible and marks the snapshot partial.
Actions target the same manager and scope and pass no interactive credential
prompt. macOS acts only in the selected active privilege domain and refuses a
target from the inactive domain. Windows uses SCM service handles and queries.

Start, stop, and restart apply only when valid for the observed state. Restart is
confirmed only after a post-request snapshot observes the service leave its
prior active state and return to active. Seeing the old active snapshot is not
confirmation.

### 4.4 Logs

Each provider exposes bounded source listing and page reads. A log entry contains
an optional timestamp, severity, optional provider, event ID, record ID, message,
and payload truncation flag. Message payloads are capped at 4,096 characters
before application storage. Presentation adds a visible truncation marker.

A read accepts a source, an optional opaque cursor, and a maximum line count.
The hard provider cap is 500 records per read. Without a cursor it returns a
recent tail and a continuation cursor if the source supports one. With a cursor
it returns later records. Some newest-page adapters can omit older records if a
burst exceeds the limit; that limit must be documented. An invalid or expired
cursor returns a fresh tail with `reset = true`. A source without reliable
continuation declares follow unavailable or partial rather than comparing
message text or timestamps.

The application keeps at most 2,000 entries per selected source and at most one
follow read in flight. Moving into history freezes a viewport boundary, not an
offset into a growing list. If retention drops entries, selection shifts only by
the number removed before it. New entries cannot pull that view away.

Native log adapters expose only bounded queries:

- Windows Event Log enumerates native channels, defaults to the first useful
  built-in channel, uses Event Record ID as cursor, detects clear or reset, and
  emits message text rather than raw event XML.
- Linux journald reads an explicit set of JSON fields, uses native cursors,
  separates System and current-user unit namespaces, and passes unit names as one
  argument without a shell.
- macOS Unified Logging uses bounded recent windows. Its cursor combines a
  timestamp with a stable record fingerprint and an overlap window to suppress
  duplicates and catch delayed records. It is Partial because the source has no
  durable cursor equivalent to journald or Event Log.

Service-to-log navigation carries the service provider's known source ID even
when Logs has not yet listed sources. It selects or adds that exact scoped
source after discovery and never falls back to an unrelated first source.

### 4.5 Storage

Storage models mounted filesystems, not physical disks or throughput. A record
contains a provider-scoped ID, mount point, optional source and type, kind,
read-only state, and total, used, free, and available bytes. Kinds are Local,
Remote, Pseudo, and Unknown.

Total, used, free, and available are different facts. Do not derive one from
another unless the native meaning makes the calculation exact. Free can include
space reserved from ordinary users; available does not. A filesystem with
missing capacity stays visible in All mounts with unavailable fields.

Capacity includes local and remote filesystems with capacity and excludes
pseudo entries. All mounts includes every reported entry. A container sees the
mount namespace exposed to it.

Linux reads mount information and filesystem statistics. macOS uses its native
mount and volume data, including accessible network and FUSE mounts. Windows
uses drives, device mappings, filesystem information, and capacity APIs;
disconnected UNC connections without a drive-letter mapping require a separate
adapter.

### 4.6 System

System data contains optional hostname, OS description, uptime, load average,
aggregate CPU, memory, swap, and capture time. Aggregate CPU is normalized to
`0.0–100.0` for the total machine exposure supplied by the native API. It is
unavailable before a valid delta. Process CPU uses the separate per-logical-CPU
meaning.

Used memory is total minus available when that relationship matches the native
meaning. Swap is reported in the form the platform provides. Unix load average
is absent on Windows. Host CPU and memory can describe the host kernel inside a
container; v1 does not present them as container quotas.

### 4.7 Capabilities and errors

Capabilities describe operations available to the current user on this host,
not merely compile-time support. Support levels distinguish Supported, Partial,
RequiresPrivilege, and Unavailable. Capabilities can change between samples as
managers, permissions, or network state change. Each completed attempt carries
the provider's current capability view, including failures.

UI policy and action menus use named capabilities. They do not ask whether the
host uses systemd or assume that one platform implies another's behavior.

Provider errors are domain errors with a stable kind, failed operation, readable
context, retryability, and optional diagnostic source. Kinds distinguish
permission, not found, temporarily unavailable, timeout, invalid native data,
and I/O. Native codes are diagnostic detail. `anyhow` is limited to startup and
exit paths; it does not appear in domain types or provider traits.

| Situation | Data result | Interface behavior |
|---|---|---|
| One field is unreadable | That field is `None` | Show unavailable for that value |
| Some rows are unreadable | Successful snapshot with skipped count | Show rows and a partial notice |
| Whole collection fails | Domain error | Keep last good data as stale, or show Error if none exists |
| Operation is unsupported or denied | Capability or domain error | Explain what is unavailable and why |
| Collection succeeds with no rows | Empty snapshot | Show an empty source |

### 4.8 Provider boundary

Read providers are synchronous and owned by one collector. Their operations
return owned domain snapshots, log sources, or log pages. Process control and
service control are distinct traits and workers. A read trait never exposes a
mutation method.

The platform owns one implementation of each provider. A cheap factory creates
a platform; it does not probe the host. Every collector creates its own instance
and calls only its domain. Unsupported domains use shared implementations that
report honest absence.

When a native command is necessary, the adapter uses a trusted absolute path
and an argument vector, never shell interpolation. It sets deterministic locale
and pager or color settings where parsed output matters. It drains stdout and
stderr with bounds, enforces a deadline, terminates and reaps its own timed-out
child, and parses into domain values through testable functions. A missing or
failed tool becomes a capability or provider error. Service names, unit names,
paths, and record identifiers never become command-language fragments.

### 4.9 Actions and confirmation

All mutations use the same sequence:

1. Capture an immutable target: PID plus start time for a process, manager scope
   plus native name for a service, and the reviewed action.
2. Show the target, action, and consequence. `Esc` cancels. Opsis never elevates.
3. Revalidate the target immediately before submitting through the dedicated
   control provider.
4. Report the native acceptance as Requested, not as the resulting state.
5. Refresh the authoritative read source until the expected state is observed,
   the manager reports failure, or the observation deadline expires.
6. Report Confirmed, Failed, or Unknown outcome with evidence from a fresh
   snapshot. Mutations are not retried automatically.

One mutation per target may be in flight. Native policy remains authoritative.
Real mutation tests may use only a child process, service, or other disposable
fixture created by that test.

## 5. State, scheduling, and shutdown

Each source stores its last accepted snapshot, capture time, monotonic time of
last success, in-flight start, current error, and latest capabilities. Success
replaces the accepted value. Failure preserves it as stale. A notice appears for
a request that remains in flight after three seconds.

Default intervals are 2 seconds for system and processes, 3 seconds for network,
10 seconds for services and storage, and 1 second for the selected log page.
Intervals are configurable within the documented bounds. System always runs for
host and freshness data. Views demand their data, and Overview demands the
sources it summarizes. Network collects the selected mode except when Overview
needs both boundary sets. Log reads run only when Logs is visible.

Manual refresh requests the sources needed by the current view and bypasses only
the timer. Opening a view starts a sample when required data is absent or due.
Scheduling, age, deadlines, and coalescing use monotonic time. Wall-clock time
is for display because it can move backward.

Only a new accepted snapshot recomputes sorting and filtering. Drawing uses the
accepted in-memory state. The event loop wakes for input, a collector result, or
a timer; it emits a frame only when visible state changes. An unchanged quiet
tick does not produce terminal output.

On quit, stop scheduling and mark collectors cancelled. Restore the terminal on
the main thread without waiting indefinitely for a blocked native call. Workers
never write to stdout or stderr. Subprocess cleanup happens inside the platform
adapter and cannot block terminal restoration.

## 6. Configuration, CLI, and security

The command supports `--config`, `--color`, `--unicode`, `--help`, and
`--version`. Operational actions are available only through the interactive UI.
Exit status 0 is a normal exit. Status 2 is invalid usage, configuration, or a
non-interactive terminal before the UI starts. Status 1 is an unexpected startup
or runtime failure. A collector failure after entry stays inside the UI.

Configuration is schema-versioned TOML:

```toml
schema_version = 1

[ui]
color = "auto"             # auto | always | never
unicode = "auto"           # auto | always | never
startup_tab = "overview"   # overview | processes | network | services | storage

[refresh]
system_ms = 2000
processes_ms = 2000
network_ms = 3000
services_ms = 10000
storage_ms = 10000
logs_ms = 1000
```

Intervals are integers from 500 through 3,600,000 milliseconds. Logs is not a
startup value because it needs a source. Command-line values override the file;
the file overrides defaults. A missing default file is valid. A missing explicit
file, invalid value, unknown key, or unsupported schema fails startup with a
clear message. The per-user directory follows operating-system conventions and
Opsis does not search the current directory. It never writes configuration.

Security follows from least privilege and explicit targets. Opsis does not make
network requests, interpolate data into shell commands, request elevation, save
inspected content, or expose a general command runner. It bounds native output
and screen text. Processes require current PID identity; services require
manager identity and scope. The OS decides whether the user may act. A denial
leaves the target unchanged.

## 7. Platform behavior

The domain model is shared; native meaning remains explicit.

| Domain | Linux | macOS | Windows |
|---|---|---|---|
| System and processes | Shared `sysinfo` adapter | Shared `sysinfo` adapter | Shared `sysinfo` adapter |
| Network | `/proc/net` socket tables, descriptor ownership, shared interface data | Interfaces and bounded `/usr/sbin/lsof` socket output | Interfaces and IP Helper IPv4/IPv6 owner-PID tables |
| Services | systemd System and readable current-user managers | launchd System as root, otherwise the current-user domain | Service Control Manager |
| Storage | Mount table and filesystem statistics | Native mount and volume data | Win32 drives, device mappings, and capacity APIs |
| Logs | System and current-user journald | Bounded recent Unified Logging queries | Windows Event Log |
| Process actions | Graceful `SIGTERM` and forceful `SIGKILL` semantics | Graceful `SIGTERM` and forceful `SIGKILL` semantics | Forceful `TerminateProcess`; no graceful capability |

Containers, restricted users, minimal systems, and remote tools can reduce the
available set. WSL is a Linux userland with its own namespaces and runtime
facilities. systemd, launchd, and SCM are different managers with different
state evidence. These are runtime capabilities, not exceptions hidden by UI
code.

## 8. Development phases and gates

Each phase ends with a compiling application, relevant automated tests, formatting,
Clippy, and an updated contract when behavior changed. A phase review checks the
implementation, platform boundaries, native evidence, and the visible flow in a
real terminal.

| Phase | Scope | Required evidence |
|---|---|---|
| 0 | Domain, traits, fake providers, terminal lifecycle, six-tab shell, CI scaffold | All targets compile; fake-backed navigation, resize, Help, quit, startup errors, and terminal restoration pass |
| 1 | Shared system/process providers and separate process control | Live accurate Process and Overview data; CPU delta and identity tests; guarded sacrificial-child termination |
| 2 | Interfaces plus native socket tables for all three targets | Native providers, endpoint and state mapping, permissions, ownership, rates, and Network modes pass |
| 3 | Native mount tables and capacity | Local, remote, and pseudo mounts; capacity distinctions; blocked source cannot freeze UI |
| 4 | Service managers, logs, and guarded service actions | Native enumeration, scoped control, bounded follow, service-to-log links, confirmation and result tests |
| 5 | Hardening and daily-use polish | Responsive terminal matrix, mouse, help, ASCII/no-color, slow and failing sources, stress, idle resources, and clean exit |
| 6 | macOS native completion | Native providers, kernel-PTY flow, and local manual checks record supported and degraded behavior |
| 7 | Windows native completion | IP Helper, SCM, Event Log, native process tests, ConPTY, and local manual checks record support |
| 8 | Release readiness | Clean locked build, green native CI, checksummed artifacts, documented limits, and recorded manual checks |

Results for completed checks are recorded under `docs/verification/`. That
evidence is separate from the requirements above and does not expand a supported
platform or operation beyond what was actually tested.

## 9. Verification contract

Tests protect behavior and invariants:

- Core and application tests cover parsing into domain rules, sorting and
  filtering, identity through refresh, Attention, capabilities, units, stale
  retention, rate resets, bounded logs, cursor reset, follow and pause,
  scheduling, coalescing, confirmation, and config precedence.
- Native adapters use captured fixtures for parsing and real-host checks for
  access and integration. Tests do not require root or a particular installed
  service, except when the recorded host check explicitly has that facility.
- Ratatui `TestBackend` tests render real frames from fake providers across
  loading, empty, partial, stale, error, unsupported, resize, sorting, filtering,
  overlays, Inspector updates, ASCII/no-color output, and hostile text. They
  assert important text, selection, and absence of control leaks rather than
  incidental spaces.
- PTY and ConPTY tests launch the built executable and verify native data,
  keyboard and mouse flows, resizing, and clean exit. CI runs formatting,
  Clippy with warnings denied, tests, and release builds on the supported matrix.

Terminal coverage includes local and SSH use, tmux and GNU Screen where claimed,
Windows Terminal/ConPTY, macOS Terminal/iTerm2 where manually checked, privileged
and unprivileged users, hosts with missing optional managers, compact and wide
sizes, non-Latin keyboard input, Unicode and ASCII, all color profiles, and
`NO_COLOR`. Tests inject slow and failing providers and observe the result.

A measurement from one host is recorded with its environment and limits. It is
not presented as a guarantee for every server. Large-list, latency, resource,
and data-loss tests must state whether latency was artificial and which native
commands were included in CPU accounting.

Process and service mutation tests use only resources owned by the test. A real
test may start, stop, or terminate its own sacrificial fixture. UI and failure
tests use fake control providers so cancellation, stale identity, denial,
timeout, and delayed confirmation remain deterministic.

## 10. Maintenance rules

Place behavior by ownership: pure rules in core, observed host data in a
provider, workflow and selection in the application, drawing in UI, and native
interpretation in platform. New capabilities, mutations, persistent processes,
different data semantics, or trusted commands require an ADR before code.

A feature is complete when its normal and degraded paths are implemented, its
limits and permissions are explicit, its keyboard and mouse paths agree, its
documentation matches the result, and relevant unit, render, native, or terminal
checks pass. A green test suite does not replace checking the actual flow.

Documentation and local fixes accumulate without a new version for each change.
Create a version, tag, or release only for a milestone with the relevant checks
recorded.

### Primary references

- [Ratatui initialization and restoration](https://docs.rs/ratatui/latest/ratatui/init/index.html)
- [Ratatui TestBackend](https://docs.rs/ratatui/latest/ratatui/backend/struct.TestBackend.html)
- [Crossterm terminal support](https://docs.rs/crate/crossterm/latest)
- [sysinfo](https://docs.rs/sysinfo/latest/sysinfo/)
- [Windows Service Control Manager](https://learn.microsoft.com/windows/win32/api/winsvc/nf-winsvc-enumservicesstatusexw)
- [Windows Event Log](https://learn.microsoft.com/windows/win32/wes/windows-event-log)
- [Windows IP Helper TCP tables](https://learn.microsoft.com/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedtcptable)
- [journalctl](https://www.freedesktop.org/software/systemd/man/latest/journalctl.html)
- [systemd journal fields](https://www.freedesktop.org/software/systemd/man/latest/systemd.journal-fields.html)
- [NO_COLOR](https://no-color.org/)
