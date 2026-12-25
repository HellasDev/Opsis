# Technical Plan: `Opsis` — Cross-Platform Host Inspection TUI

**Status:** Foundation specification and source of truth (agent-oriented)  
**Product and repository name:** `Opsis`  
**Cargo package and binary:** `opsis`  
**Revision:** 49 — v0.1.1 is the first fully dual-licensed release with SignPath-ready provenance metadata

This document defines the foundation before implementation starts. It is the first file an agent should read before changing the project. The implementation may add detail, but it must not silently contradict these rules.

---

## Non-Negotiable Project Priorities

These three priorities come before delivery speed, feature count, visual novelty, and convenience for the implementer. Every planning decision, line of code, review, and phase gate is judged against them. If all three cannot be met with the current scope, reduce the scope. Do not trade one of them away silently.

### Priority 1 — Deliberate engineering from this document first

We do not build quickly. We build carefully, and every line of code is written with this document, the current contract, and the user-visible consequence in mind.

- Before touching code, read the relevant sections again, inspect the existing implementation and tests, and write a short change note: intended behavior, affected contracts, files, cross-platform impact, failure and degraded states, tests, and UX checks. If the change is not clear enough for that note, study it first.
- Code exists to satisfy a named requirement or invariant in this document. Do not add speculative abstractions, copied platform snippets without understanding them, “temporary” layer violations, placeholder behavior presented as complete, or cleanup deferred as a routine promise.
- Work in small, complete slices that can be compiled, tested, reviewed, and explained. A slice can be small; its quality, error handling, and verification cannot be postponed because the slice is small.
- Uncertainty is resolved by reading primary documentation, inspecting behavior, testing, or recording a decision in an ADR. Guessing is not a plan. If this document is wrong, update the contract and the reason before changing code to contradict it.
- A change is not done because the happy path works. As far as the change applies, normal behavior, empty and partial data, missing permission, slow or timed-out sources, stale data, resize, cancellation, shutdown, and terminal restoration are handled deliberately and covered by meaningful tests. Known defects in contracts touched by the change are fixed before adding the next feature.
- Prefer clarity and correctness over clever compression. Review for ownership boundaries, error semantics, resource bounds, naming, and maintainability. Passing compilation is a minimum, never the definition of finished.
- A deadline may reduce what is delivered. It does not lower the standard of what is delivered.

### Priority 2 — Cross-platform is an absolute product requirement

Opsis is first-class on Linux, macOS, and Windows, on developer PCs and servers, locally and through SSH. Cross-platform is designed into the foundation from the first commit; it is not a later port.

- Shared behavior lives in OS-neutral core, application, and UI code. Native APIs, target compilation, executable paths, OS formats, and platform quirks remain inside `platform/`; target selection is the only such concern in `platform/mod.rs`.
- All three operating-system families build in CI from Phase 0, even while real providers exist only for Linux. Compilation is necessary but not sufficient: a claimed platform needs native automated checks and a recorded real-terminal test before support is advertised.
- The same domain concepts, keyboard contract, state meanings, and trust rules apply everywhere. A platform that lacks a native concept exposes an honest capability state instead of emulated Linux data. The UX remains consistent while the available facts may differ.
- Text encoding, path rules, consoles, line endings, external tools, privilege models, and terminal profiles are treated as product inputs, not as edge cases. Adding a Linux-only dependency or assumption to shared code fails review even if Linux still compiles.
- Testing and design check local and SSH use, supported terminals, color and Unicode profiles, narrow and wide layouts, and relevant architectures for each claimed target. “It compiles”, “it works in my terminal”, and “Linux is the primary server platform” are not exceptions to this priority.

### Priority 3 — The visible experience is part of the product

Every state the user can see or feel is designed: opening the application, waiting, finding an item, reading a value, hitting an error, resizing, running over a slow SSH link, and leaving. Functional but awkward is not finished. Beauty at Opsis means calm hierarchy, precise alignment, restrained color, consistent language, and confidence in the values; it does not mean decoration at the expense of speed or truth.

**The opening experience is a designed flow, not merely the first screen.**

1. **Invocation is effortless.** Bare `opsis` is the normal command with no account, installation wizard, service, network access, elevation prompt, required flag, or mandatory per-host configuration. Optional configuration refines an already useful default. `opsis --help` and `opsis --version` must work without a TTY and must not enter the TUI or change terminal modes.
2. **Preflight fails clearly and safely.** CLI and config validation, interactive-terminal checks, and terminal profile detection happen before raw mode or the alternate screen is entered. A startup error explains the problem and a concrete correction in ordinary terminal text; the shell is left clean.
3. **Opening is immediate and calm.** After successful preflight, the structured frame appears without a blocking capability scan, splash animation, timed logo, spinner-only blank screen, or decorative delay. Branding is restrained to the normal header. Collectors start asynchronously and data sections enter Loading, Ready, or an honest alternative in place.
4. **The first useful view needs no ceremony.** Default Overview presents host identity, a readable frame, visible keys, and host/system data as soon as the first good sample arrives. Slow or absent services, logs, and network sources never hold the whole opening hostage. No tutorial must be dismissed before work begins.
5. **The first interaction confirms the design.** Movement, tab changes, help, resize, and quit respond immediately while data is still arriving. Context helps the user find the next step without crowding the frame.

Steady use applies the same care: one clear answer first, stable selection, full keyboard operation, excellent empty/partial/stale/error states, consistent units and wording, and a readable no-color/ASCII experience. Review actual frames on the target sizes and through real SSH latency. “The screenshot looks good” does not replace using the flow. Before each phase is accepted, the reviewer asks whether a developer or administrator would willingly open this application again and whether any interaction made a simple question slower or less certain.

### How the Priorities Settle Tension

- When scope threatens quality, cross-platform integrity, or the user experience, cut or postpone scope. All three priorities remain requirements for whatever ships.
- Cross-platform integrity does not require pretending every OS exposes the same facts. It requires shared behavior and honest capability states instead of Linux-shaped lies in other domains.
- Visual design never delays truthful data with a decorative splash, hides a useful fact behind flourish, or depends on color and special fonts. Simplifying the presentation is welcome when it improves clarity and speed.
- No phase, urgency, convenience, or instruction to move quickly permits bypassing these rules. An agent that cannot satisfy them stops at the specific uncertainty and records it instead of improvising a hidden compromise.

---

## 0. How to Use This Document

The words **MUST**, **MUST NOT**, and **SHOULD** describe required, forbidden, and strongly preferred behavior.

1. Start with **Non-Negotiable Project Priorities**. Then read sections 1–6 before writing code; they define the product, the boundaries, and the contracts.
2. Implement the phases in section 8 in order. Finish and verify one phase before starting the next.
3. Keep the project compiling and its tests passing after every small increment. Every increment must also earn its place in the contract and meet the deliberate quality standard in Priority 1.
4. Never put platform-specific code outside `src/platform/`. This includes `#[cfg(target_os = ...)]`, native APIs, OS paths, and assumptions such as “systemd exists” or “`/proc` exists”.
5. The UI and application core MUST be usable with an empty, partial, slow, failing, or unsupported provider. Missing data is a normal state.
6. This file is the contract for architecture, data ownership, user-visible behavior, and project order. Routine implementation choices belong in code comments and tests. A change to a contract, supported platform, security rule, key behavior, or phase order requires updating this file in the same change and recording a short decision in `docs/adr/`.
7. When reality contradicts the plan, stop and identify which rule is wrong. Do not bypass a rule with a silent exception.
8. Do not add a dependency, background service, protocol, or abstraction because it may be useful later. Add it when a current requirement needs it.

The document applies to Linux, macOS, and Windows. “PC” and “server” are roles of the machine; they do not imply different application architectures.

---

## 1. Product Contract

`Opsis` is a fast, keyboard-driven terminal application that inspects the machine on which it is running. It shows:

- **Overview:** a compact host reading that combines CPU, memory, and storage pressure, activity counts, and concrete attention items from the available snapshots.
- **System:** hostname, OS identity, uptime, aggregate CPU usage, load averages where the OS defines them, and memory/swap information.
- **Processes:** process identity, owner, CPU, memory, state, and command line; confirmed forceful termination of the selected process.
- **Network:** TCP/UDP sockets, listening or bound endpoints, established connections where reported, best-effort process ownership; plus network interfaces with addresses, link state, and byte rates where available.
- **Services:** services from the native service manager, with clear states and a route to related logs where available.
- **Storage:** mounted capacity-bearing filesystems with mount identity, type, read-only state, total/used/free/available bytes, and derived usage where the meanings are known.
- **Logs:** a bounded tail of a selected native log source or service.

It is for developers and system/network administrators who work directly in a terminal or through SSH. It is an operational host console: observe a problem, understand the target, perform a guarded action, then confirm the result. Observation providers remain read-only; actions use separate control capabilities and explicit confirmation.

### 1.1 One program, two ways to reach it

`Opsis` runs on the inspected host. A user either opens a terminal there or starts `opsis` after connecting with SSH. OpenSSH supplies a pseudo-terminal; the application only sees terminal input and output. Therefore:

- Local terminals and SSH sessions use the same binary, rendering, input handling, and collectors.
- SSH is not a feature, transport, or data source inside the domain model. There is no `ssh` provider and no different behavior based on `SSH_CONNECTION`.
- No daemon, agent, HTTP server, remote execution protocol, or listening socket is required.
- The application makes no outbound application network connections and has no telemetry. Addresses are shown numerically; it does not resolve them through DNS.
- Closing an SSH session ends the process with the session. Reconnecting starts a fresh view; v1 does not pretend to preserve sessions.

A future remote-host browser, persistent collection agent, or web API would be a new product boundary and requires a new design, not another provider hidden behind this one.

### 1.2 Scope and non-goals for v1

The v1 action set is intentionally small but genuinely useful: graceful/force process termination and service start/stop/restart. Mutations are separate capabilities and providers, never methods on read providers. Arbitrary shell commands, configuration editing, firewall changes, interface reconfiguration and fleet management remain outside v1. Adding another action requires its own reviewed capability, target identity and confirmation flow.

### 1.3 Product qualities

In priority order: correctness of meaning, honest missing data, responsive input, low resource use, clear degraded states, and visual polish. A smaller truthful feature set is better than a screen that presents guesses as facts.

---

## 2. Product Experience, Visual Design, and Terminal Contract

Opsis should feel like a precise instrument that becomes faster with use. The desired reaction is not “this terminal app has many widgets”, but “I can see what is happening, trust what I see, and get there with a few keys.” Beauty comes from hierarchy, restraint, alignment, consistency, and excellent states. Decoration must never compete with the machine data.

### 2.1 Audience and Jobs to Be Done

`Opsis` has two overlapping audiences. A developer building an application needs to answer quickly: is my process alive, which port is it using, why is it consuming CPU or memory, did the deployment unit fail, and what did it log? An administrator watching varied servers needs dense, predictable views across Linux, macOS, and Windows, including less common hosts, constrained terminals, temporary loss of privilege, or a slow SSH link. Both care more about a correct answer in seconds than about the largest possible feature list.

“Monitoring” here means interactive inspection of one host at the moment of use. `Opsis` complements metrics, uptime systems, and alerting; it is not a time-series database, alert engine, or fleet dashboard. Its jobs are:

| Job | What `Opsis` provides | What proves it works |
|---|---|---|
| Orient | A short overview of host identity, pressure, activity counts, and observed problems | On first good samples, the user knows what machine this is and what needs attention |
| Locate | Fast filtering, sorting, selection by identity, numeric search | A PID, port, process name, service, or log text is found without scanning every row |
| Explain | Details and honest links between a service and its logs, a socket and its owner | A selection can be inspected and followed to another useful view in one action |
| Watch change | Refresh without losing context or hiding failures | Selection, scroll position, and last good data remain stable while values update |
| Work under constraints | Full keyboard use, responsive layout, ASCII/no-color, low bandwidth behavior | The core workflow remains usable over SSH, in tmux/Screen, and on small terminals |
| Learn gradually | Visible context keys, contextual help, go-to navigation, good empty/error text | A newcomer can explore without a tutorial; an expert can ignore the hints |

No health score is invented from these facts. The Overview reports measurements and concrete failures; it does not declare a host “82% healthy”.

### 2.2 Experience Principles for Daily Use

- **Answer first.** The most useful fact gets the strongest position and contrast. Raw IDs and diagnostics support the answer; they do not lead the inventory.
- **Calm density.** Show many rows without visual noise: one row per item, aligned columns, short dividers, and whitespace used as structure. Avoid cards, nested boxes, gradients, emoji, and novelty icons.
- **Trust is visible.** Unknown, zero, stale, partial, unsupported, and restricted states look different. The display is never embellished with guessed values.
- **Predictable movement.** `h/l` and left/right arrows change view; `j/k` and up/down arrows move selection. Keys have the same meaning on every tab except the explicit Processes-only `c` termination action. Refreshes and window resizing do not steal focus, jump to the top, or close an overlay. Destructive actions require a named target and explicit confirmation.
- **Progressive disclosure.** The main table answers a common question. Enter reveals full command lines, descriptions, long addresses, and native state details when the user asks for them.
- **Discoverable speed.** A status footer sits above a persistent button bar. Normal views share the same primary buttons (`h/l` tabs, `j/k` select, Enter open, Esc back, `q` quit, `?` keys) and add only the active view's real shortcuts. Text-entry states replace them with only keys that are literal in that interaction. One Help window (`?` or `F1`) remains the complete authority and `g` reaches any main destination.
- **Terminal-native style.** Respect the user’s font, palette, window manager, and multiplexer. The design uses the terminal’s default surface and semantic colors, not an imitation of a web dashboard.

### 2.3 The Essential Product Experience

The v1 identity is a small set of complete flows, not a large set of half-finished screens.

1. **Connect and orient.** Starting `opsis` lands on Overview unless the user chose another allowed startup tab. Every panel says Loading, Ready, or an honest alternative. Host identity and system data never wait for slow services. The Overview becomes useful section by section.
2. **Find the relevant row.** Each list has a visible `/` filter, a selectable sort, and a useful default order. The active filter stays visible with its result count. Esc clears or leaves it predictably according to the mode shown in the footer.
3. **Inspect without losing the list.** Enter opens one consistent live Inspector popup in every tab. Its upper pane shows every available detail for the selected object and updates from newer snapshots while it remains open; a vanished object keeps the last accepted snapshot marked `LAST KNOWN`. Its lower pane is a contextual action menu. Esc returns to the same selected row and scroll context. Long detail content is scrollable in sanitized form.
4. **Follow a real relationship.** A service offers “Logs” only when its provider knows a log source. A socket whose owner is known offers “Process” when that process identity still exists. If the relationship is unknown, the action is absent or explained, never fabricated.
5. **Read logs comfortably.** Follow mode keeps the newest line in view. Moving back through history pauses following, and incoming data never drags the viewport away. `f` toggles following, `w` toggles wrapping, and a persistent indicator says which mode is active.
6. **Ask for the right help.** The button bar keeps the shared movement/open/back/quit/help contract visible, while the status footer stays quiet. `?` or `F1` opens one structured Help window containing every global, list, text-entry, Inspector, overlay and view-specific key; `g` opens a small searchable list of main destinations and available log sources.
7. **Keep orientation when something breaks.** A failed refresh leaves the last good rows visible with a stale marker and plain-language reason. Terminal resize, overlay open, and filter editing all survive background updates.

The signature sequence is therefore short: **Overview → choose a failed service → Enter → inspect its live fields → choose Open owning view → Services → inspect → Start**. Another is **Network → listener → Enter → Inspect owning process**. Those flows should be the best-tested and most polished paths.

Required before v1 ships: Overview, Processes with graceful/force termination, Network sockets and interfaces, Services with start/stop/restart, Storage filesystems, and Logs; the relationship flows; filtering/sorting; details; action confirmation and outcome feedback; log follow/pause/wrap; `g` navigation; contextual help; complete data states; and responsive/no-color/ASCII behavior. A console that stops at diagnosis is incomplete for its users. Short in-memory trend charts, saved filter presets, copy/export, disk I/O, routes/firewall rules, arbitrary signals and reconfiguration are additive later work.

### 2.4 Information Architecture and Screen Composition

V1 has six tabs in this order: **Overview, Processes, Network, Services, Storage, Logs**. `1`–`6` select them. Overview is the default landing screen. Logs is useful on its own when the OS exposes sources; it also receives a specific source when entered from a service.

The frame has one clear reading order:

```text
┌ header: host identity, OS, uptime on the left; liveness/freshness on the right
├ tabs: Overview   Processes   Network   Services   Storage   Logs
│
├ active view: one primary table/summary or list + details drawer
│
├ footer: quiet operational status or notice
└ button bar: [h/l] tabs [j/k] select [Enter] open [Esc] back [q] quit [?] keys
```

The Unicode frame above is a spatial sketch, not a demand to draw every edge as a box. In the visual implementation, spacing and one subtle separator usually define regions better than nested borders. Header, footer and button labels stay on their own lines. Button badges flow into as many rows as their measured key and label widths require; the body reserves that exact measured height. Text-entry states use only literal typing/editing keys. Nothing except header/footer chrome and overlays has a fixed position that blocks the table from gaining space.

**Overview** is a compact reading of the same snapshots, not a separate monitoring engine. It has three horizontal bands:

- **Host:** hostname and OS identity, uptime, and the last system sample time.
- **Pressure:** aggregate CPU usage, memory used/total and percentage, swap when meaningful, load averages when defined, and the tightest reported filesystem capacity (mount label, used/total, percentage). Each metric is independently available or unavailable.
- **Activity and attention:** observed process, socket/listener, interface, service, and capacity-bearing filesystem counts. Attention is a bounded, scrollable table with `LEVEL`, `SOURCE`, and `DETAIL` columns, a stable selected row, error-first ordering, and a scrollbar whenever the list overflows. Each row is an investigation entry. `Enter` opens its live Inspector; the explicit `Open owning view` action opens Services/Storage/Network/etc with the exact structured filter. Failed-service rows lead to the manager-native Services selection, a full filesystem to Storage with its mount filter, and a down interface to Network in Interfaces mode with its interface filter. System-summary rows remain on Overview because no deeper host view exists. Actions are never inferred from row prose: navigation uses the structured `AttentionTarget`. Every uninspected capability is named separately under `Not inspected`; it is never counted as healthy. The summary is `No issues in inspected sources`, never an unconditional claim that the whole machine is healthy. Counts name what they count (“services”, “listening/bound sockets”, interfaces and operational-up subset when known, capacity-bearing filesystems), not vague totals.

The Overview uses a responsive aligned grid rather than a mosaic of KPI cards. Host identity, OS and uptime share one concise identity line so Attention receives real vertical space. CPU, memory, swap and storage bars share one fixed width; percentages and byte values start in a common value column; Load uses the same value origin and is omitted when undefined or below its height threshold. Activity counts occupy stable columns (three on standard terminals, two at compact widths) and wrap as whole cells, never as a long sentence; very short terminals omit Activity before reducing Attention to a non-list message. A missing source does not shift neighboring values. Its purpose is orientation and immediate navigation into work, not a passive mosaic.

**Processes** defaults to CPU descending, with memory and PID as deterministic tie-breakers. At `80` columns the table shows PID, user, CPU%, memory, state, and a command summary; wider layouts may add PPID, resident bytes, threads, or start time. The command summary keeps the executable/leading command visible and truncates the end. Details expose the complete sanitized argv, executable path, and available metrics without pretending argv is a shell command.

**Network** has three modes cycled by `m`: **Interfaces** (permanent default), **Listening/bound** sockets, and **All sockets** (ADR 0008). Capability events never change the selected mode automatically. Socket columns show protocol, local endpoint, remote endpoint when present, canonical state (`ESTABLISHED`, `TIME_WAIT`, etc.), and owner/process (PID plus name when known). Addresses are numeric; IPv6 is bracketed. A long IPv6 endpoint is compacted in the middle, preserving both address ends and the port after `]:`; it is never truncated blindly at the right edge. Enter opens socket details with full local and remote endpoints, state and owner. UDP bound and connected states are worded honestly. Details connect to a process only when the reported owner identity still matches. Interface columns show name, link state, one primary address/prefix, RX/s and TX/s. The primary is the first IPv4 if one exists, otherwise the first IPv6; `+N` says more addresses exist. The full IPv4/IPv6 list, MAC, MTU, link speed, loopback and admin classification, rates and cumulative totals live in the Enter details view. This prevents long IPv6 text from crowding or ambiguously truncating the operational table. Rates are `None` until two samples define a delta; loopback is labeled, never hidden silently.

**Services** defaults to manager order or a stable name order, never arbitrary enumeration order. Columns show service name, readable state, and detail. A service detail includes display name, description, native state detail, scope, and Logs only if a source is known. State is always a word, with color as reinforcement. `Failed` is emitted only when the native manager exposes an authoritative current failure state. A retained historical exit code is detail and never proves a current failure; Windows SCM therefore keeps stopped services `Inactive` even when `dwWin32ExitCode` is nonzero. Failed-first is available through sort or filtering and is used when arriving from a failed-platform-specific service item.

**Storage** has two modes toggled by `m`: **Capacity** (default; local/remote capacity-bearing filesystems) and **All mounts**, which includes pseudo/virtual mounts when reported. Columns show mount point, type, size, used/total or percentage, and availability/read-only state as space permits. Mount labels are sanitized paths or native volume labels. A filesystem with unknown capacity stays in All mounts as unavailable rather than showing zero. Details expose device/source, filesystem type, free versus available semantics, and read-only state. Remote or sleeping mounts can block a stat call, so Storage has its own collector and shows a slow-request notice without holding other views. Disk read/write throughput is not implied by capacity data.

**Logs** has a source selector, mode/status line, and a vertically scrollable message list. Timestamps, when present, occupy a muted aligned prefix; a word-form severity cell makes critical/error/warning lines distinguishable without color; provider, event ID and message follow. Follow, paused-follow, filter, and wrap state are unmistakable. A paused viewport has an explicit frozen end, so entries arriving while a page is already in flight remain in the bounded ring without pulling the reader away. Selection is stable inside the visible paused window. Source labels are native and wrap in full inside the source picker. A channel denied by the current account is marked `restricted` and explained as an account/policy boundary; Opsis never elevates or asks for credentials there. Linux discovers system and readable current-user journals independently, keeps their unit sources distinct, and bounds the combined selector to 128 entries; a System service links to its system unit journal and a User service links to its user unit journal (ADR 0029). Successful source discovery releases the first page immediately; the source-listing retry cooldown never delays the selected page, and choosing a new source or opening related logs invalidates the old refresh cooldown (ADR 0030). Enter opens the shared live Inspector with native record identity and the complete bounded payload; its embedded menu can filter by this provider or event ID. Actions never guess a process or service from untrusted log text.

**The live Inspector** is the common Enter surface in all six tabs: Attention condition, Process, Interface, Socket, Service, Filesystem, or Log entry. Its top pane contains all bounded structured fields, permits `PgUp`/`PgDn` scrolling and shows proportional position when overflow exists. A footer inside the popup separates a contextual `ACTIONS` menu from the details. `h/j/k/l` or arrows move within that menu, Enter runs the highlighted action, Esc closes the Inspector, `q` quits the app and `?` opens the complete key reference. Live snapshots replace the displayed object by domain identity without closing or moving the menu. If identity disappears, its last accepted fields remain readable with `LAST KNOWN`; mutating actions are no longer offered. Only one overlay owns input at a time.

The responsive breakpoints are contracts of behavior rather than named themes:

| Space | Behavior |
|---|---|
| Wide, `120×40` and above | Fuller columns; optional details drawer beside the table; generous but still compact gutters |
| Standard, near `80×24` | Primary SSH experience: list fills the frame, details open as an overlay/view, essential columns fit |
| Compact, near `60×16` | Fewer low-value columns, shorter hints, one-line header/footer; measured button flow remains complete and all primary flows remain |
| Below minimum | A calm message states the supported minimum and current size; resize restores the prior view and `Ctrl+C` still quits |

Changing size never resets filters, sort, selection, follow/pause, or open details. If the selected item disappears, selection follows its identity or the nearest surviving row. If it is filtered out, the filter remains and a useful “selected item hidden by filter” status may appear rather than silently moving it.

### 2.5 Visual Language and Theme Tokens

The visual idea is a **calm instrument panel**: precise, close to the data, and unhurried. The terminal surface belongs to the user. `Opsis` does not paint a full-screen dark background or assume the terminal palette is dark. It consumes semantic roles so the same UI works on light, dark, and custom palettes.

- **Surface and text:** use terminal default foreground/background for ordinary content. Muted metadata uses the terminal’s dim style only when supported; it is never the only carrier of meaning. Selected rows use a full-width clear contrast change plus an accent edge/marker, and may fall back to reverse video where subtle backgrounds are unreliable.
- **Accent:** one cool accent, normally terminal cyan/teal, marks active tab, focus edge, sort target, and selected control. Warm or red/green colors are reserved for status. Accent never means “healthy”.
- **Status:** success/green, warning/yellow, failure/red, and stale/muted are semantic roles. They appear on state words, small markers, and affected values, not as whole-screen washes. Color-blind and no-color outputs keep identical meaning.
- **Hierarchy:** bold for the current context and key values, normal for data, dim for labels/units/secondary timestamps. Avoid italics because SSH terminals handle them inconsistently. Uppercase is limited to short status words such as LIVE, PAUSED, or STALE; navigation labels use normal readable case.
- **Structure:** alignment and a one-cell gutter do most of the work. Use thin separators or short rules only where grouping is otherwise unclear. Do not draw a box around every section or alternate row colors.
- **Bars and chips:** a small bar may support an already numeric CPU/memory/state value. A state “chip” is a word with optional marker/padded contrast, not an emblem. Bars have a fixed sane width and never replace numbers.
- **Motion:** no flashing, marquee, cursor chasing, or continuous decorative animation. A small busy indicator appears only during an in-flight manual refresh if the already-visible timestamp is insufficient. New rows and sorting change under a stable frame; the selected item remains visually anchored.

Theme definitions in `ui/theme.rs` expose roles such as normal, muted, accent, focus, success, warning, error, and stale. The renderer chooses a mapping for each detected color level. ANSI 16 and no-color are primary tested profiles; 256-color and truecolor may refine the same roles but must not introduce information only available there. User themes are later work and cannot be required for the default appearance to be good.

The glyph vocabulary is small, conservative, and always paired with an ASCII fallback. Do not require a Nerd Font, Powerline font, private-use glyphs, or emoji. Unicode combining marks belong to data, not decoration.

| Purpose | Unicode profile | ASCII profile |
|---|---|---|
| Selected/current row | `▌` leading edge | `>` leading marker |
| Live/status marker | `●` or simple `•` | `*` |
| Truncation | `…` | `...` |
| Sort direction | `▲` / `▼` | `^` / `v` |
| Quiet separator | `│` or `·` | ASCII vertical bar or `.` |
| Meter, if used | `█` filled, `░` empty | `#` filled, `-` empty |
| Overlay border, if needed | thin box-drawing | `+`, `-`, and ASCII vertical bar |

Essential controls never depend on a glyph being present. Words such as LIVE, STALE, FAILED, and FOLLOWED are in the cell model; missing decorative glyphs do not change state.

### 2.6 Formatting, Units, and Copy

Consistent formatting makes a dense UI feel composed. Capacity and byte totals use binary units (B, KiB, MiB, GiB, TiB) with a fixed sensible precision and enough significant digits that similar rows remain distinguishable. Interface traffic is labeled RX/TX and formatted as bytes per second (B/s, KiB/s, MiB/s), while link speed is bits per second with its unit made explicit. Percentages show one decimal where update noise permits. Aggregate CPU is `0–100` of total capacity; process CPU keeps its documented per-logical-CPU semantics and may exceed 100. Values are right-aligned; labels and textual data left-align. Ports are never formatted as floating point.

Unavailable values use one consistent marker, separate from measured zero. Missing optional fields show `—` in Unicode and `-` in ASCII; explanatory state says why it is absent. Filters/search never interpret the marker as data. “n/a” is reserved for a concept that does not exist on this platform; permission-denied and not-yet-sampled have their own explanations.

Short operational ages are relative to monotonic elapsed time (“updated 3s ago”), not by subtracting a wall clock that may move. Log rows explicitly label UTC timestamps with seconds; provider records retain their native timestamp and other views avoid claiming an unlabelled timezone. Long paths and command lines truncate around their most identifying part in tables and remain available in full in Inspector details. Values shown to users come from display helpers with explicit units, never unscoped floats.

User copy is short, calm, specific, and actionable. “Permission required: socket owners are hidden; sockets are still listed.” is useful. “Error: EACCES” is diagnostic detail, not the main sentence. Empty states name the view and an available next step without cheerfulness that would be wrong on a failing host. V1 copy is English in one central module so localization can be added without changing domain or UI logic; native names, log messages, and user names are preserved.

### 2.7 Interaction Components

**Tables** are the core component. Headers identify sortable columns; the active sort has a marker on the header, not only hidden in help. Numeric columns have stable widths, text columns take remaining width, and a selected row spans the table without shifting adjacent columns. Every selectable table renders a bounded viewport around the active row; moving down, paging, sorting or identity-preserving refresh can never leave the highlight below or above the visible rows. The title reports `rows first-last of total`. Filter and partial/stale banners occupy a reserved status line when active so appearing text does not push the whole table down repeatedly.

All tabular views use the same internal grid: one-cell column gutters, two-cell inner horizontal padding, one blank line above the header, a fixed-width selection gutter, and a common body origin. Numeric values are right-aligned under right-aligned headers; identifiers and text are left-aligned. Every overflowing data list shows a one-cell vertical scrollbar in the reserved right padding, aligned to body rows only; the proportional thumb follows the first visible item and moves with selection, and no bar is drawn when all rows fit. Wrapped Logs compute their scrollbar extent in visual rows. Source pickers and the go-to list use the same visible-position rule. Rows/headers never depend on hand-built spaces. At compact widths, secondary columns are removed deliberately (for example Processes hides user/state before squeezing PID/CPU/memory/command; sockets hide PROCESS before truncating ports) while `Enter` details retain the full facts.

**The filter bar** is a single visible line, not a full-screen search mode. Typing updates the current in-memory list; Enter leaves editing while keeping the applied query; Esc cancels editing and restores the previous query. A clear action removes the applied filter. The prompt names its fields and shows matched/total counts. Provider queries are never issued just to filter.

**Sort** is opened with `s` on Processes, Network, Services, Storage and Logs: a compact list of the columns valid for the current mode, current choice highlighted, Enter applies, Esc leaves it unchanged. `S` reverses the active sort. The active column and direction are marked in its header. Every sort has deterministic tie-breakers and no view changes order because of incidental provider enumeration. Interfaces default to name, sockets to protocol/local, Services to name, Storage to mount, Processes to CPU → memory → PID, and Logs to native chronological order. Severity can show critical/error/warning first, while provider/message can sort text. Choosing non-chronological Log order pauses follow; `f` resumes native chronological tail.

**The go-to overlay** opens with `g` outside a text field. It lists Overview and the other tabs, followed by log sources if listing them is available and cheap. Typing narrows the destinations; Enter visits the selection; Esc closes. It changes location only. Service controls, arbitrary signals, and arbitrary commands are deliberately absent, which keeps the palette simple and safe.

**Actions** are contextual to the selected domain object and are shown inside its Inspector. Enter is the single entry binding on every tab; no second action-menu alias exists. Examples: Process offers guarded Kill, Socket offers Inspect owning process only when that identity still exists, Service offers state-dependent Start/Stop/Restart and a known log link, Interface offers All sockets, Storage offers All mounts, Logs offers provider/event filters, Attention offers its owning view, and every Inspector offers an explicit refresh. Selecting a mutating action opens the existing named preview and confirmation flow; Enter confirms there and Esc cancels. Processes `c` remains an explicit direct shortcut to the termination preview for that tab. While an action is in flight, only one mutation per target is allowed and notices show its status. Success is reported only after a fresh authoritative read confirms the expected state; until then the UI says Requested/Accepted, not “stopped” or “restarted”.

**Details** are a scrollable projection of the selected domain object and current capabilities. Actions inside details are only navigation links the domain can justify. Returning from details restores the parent list. If the item vanishes, the detail remains readable as the last accepted value and is marked as no longer present until the user closes it or selects another row.

**Footer, button bar and Help have different jobs.** The footer reports state, mode or a notice without enumerating keys. The row below it draws actual keys as reversed button badges followed by short action words. All normal tabs share the same primary controls; a second row adds only real contextual bindings. Inspector, confirmation, selection, Help and text-entry overlays replace the bar with their own small literal key set. `?`/`F1` remains the single complete key reference for generic navigation, text editing, every modal, Inspector, and each view-specific action. It uses two columns only when both measured columns fit; otherwise it uses one column with `j/k` or Up/Down scrolling, PgUp/PgDn, Home/End, the mouse wheel and a draggable proportional scrollbar. Every binding must remain reachable at `60×16` and `80×24`, while wide terminals show the whole reference at once. Whenever a binding is added or changed, the button bar and Help are updated and tested in the same change (ADR 0031).

**Notices** appear in the footer while brief and non-critical. A source error, unsupported panel, partial snapshot, or required privilege is persistent inside the affected view until resolved or dismissed. No timed toast stack can hide a diagnosis.

**Logs** keep their scroll anchor while reading history. PgUp/Home or scrolling away from the end turns following off; a clear PAUSED state appears. `f` resumes/toggles, `w` toggles wrapping, `/` filters visible lines. When following, new lines advance the viewport only if the user remains at the end. A bounded ring retains recent entries; dropping older lines is normal and is not presented as a gap in the machine’s log.

### 2.8 Data States as Designed Experiences

Every panel explicitly renders **Loading**, **Ready**, **Empty**, **Partial**, **Stale**, **Error**, **Unsupported**, or **Privilege required**. Initial failure is Error, never Empty. On a failed refresh, last good data remains visible; Stale carries the last successful age and the current reason. Unsupported and restricted are normal capability outcomes in their own panels, and Overview reports them as not inspected rather than healthy. A supported source error must appear both in its own view and in Overview attention; errors from deliberately unsupported domains are capability gaps, not fake failures. Opsis reports observable host facts — it does not infer arbitrary application bugs or treat normal transient socket states as errors.

These states should feel composed. Loading uses a quiet sentence or compact indicator in the affected region; the rest of the frame and earlier good content remain. A request that exceeds its expected deadline keeps Loading or Stale content and adds a slow-request notice with elapsed time; it is not reported as live, and a second duplicate request is not queued. A genuine empty list has a short cause and next step. Partial keeps rows and explains whether missing fields or skipped rows limit the picture. A stale banner never obscures the table or pretends the values are current. The UI never presents unavailable CPU, memory, service, or network data as zero.

### 2.9 Terminal Entry and Exit

- Require an interactive terminal. Before changing terminal modes, check that input and output are terminals. If either is redirected or the terminal is `TERM=dumb`, print a concise explanation to stderr and exit cleanly. Never emit an alternate-screen UI into a pipe or CI log.
- On entry, save/enter raw mode, alternate screen, and a hidden cursor in the correct order. On every normal exit path, restore them in reverse order.
- Use ratatui’s guarded initialization/restoration facility or an equivalent RAII guard plus panic hook. A panic in the UI event loop must restore the terminal before the panic message is shown. A panic in a worker must be contained and reported as a failed data source, not tear down the whole screen or write a panic trace into the active TUI. A thread-local collector marker lets the chained panic hook suppress only worker traces; ordinary and UI-thread panics still reach the ratatui restoration hook and the normal diagnostic hook.
- Handle `q` in normal views, `Ctrl+C` anywhere, and the application’s shutdown request through the same quit path. Best-effort cleanup on termination signals and console-close events is desirable. An abrupt `SIGKILL`, terminal crash, or lost SSH connection cannot be repaired by the process; do not claim otherwise.
- While the TUI owns the screen, application diagnostics MUST NOT write to stdout or stderr. Diagnostic output goes to an explicitly requested file (`--log-file`, added when diagnostics are needed) or nowhere. Native child processes must have stdout/stderr captured, never inherited.

Crossterm supports Unix terminals and Windows consoles, including modern Windows Terminal/ConPTY paths. Support is still verified on the actual terminal matrix in section 9; “it compiles on Windows” is not terminal acceptance.

### 2.10 Detect Capabilities, Not Terminal Brands

The renderer derives a display profile at startup:

- **Color level:** no color, ANSI 16, 256 colors, or truecolor. Detection may use `NO_COLOR`, `TERM`, `COLORTERM`, and platform console information, but is conservative: an unknown terminal gets 16 colors or no color. `NO_COLOR` is respected unless the user explicitly overrides color output. Color can be forced with `--color auto|always|never`.
- **Character set:** Unicode or ASCII. UTF-8 locale variables are hints and are often incomplete across SSH, `tmux`, and Windows. Unknown environments use ASCII-safe glyphs. The ASCII profile covers the complete visible presentation: plain `+ - |` borders, ASCII scrollbar cells, arrows/markers, dashes, ellipses and separators, not merely inspected data fields. `--unicode auto|always|never` overrides detection (ADR 0032).
- **Dimensions:** query the terminal and update on resize. Measure display-cell width, not bytes or scalar count. Combining marks and wide characters need a width-aware helper such as `unicode-width`.
- **Input profile:** keyboard is always sufficient. The interactive TUI enables mouse reporting after terminal initialization and disables it before restore; terminals or sessions without mouse reporting retain the full keyboard path. Native Shift-assisted terminal selection remains the terminal’s responsibility.

Do not detect `tmux`, Screen, OpenSSH, or a named emulator to decide application behavior. They are useful only in manual test matrices. Visible capabilities matter, and every heuristic MUST have a user override.

### 2.11 Safe Rendering of Inspected Data

Process names, command lines, service descriptions, and logs are untrusted display text. They may contain ANSI escapes, OSC sequences, carriage returns, NULs, invalid UTF-8 replacements, or bidirectional-control characters. Passing them to the terminal can change colors, move the cursor, alter the title, or spoof another row.

All text entering a ratatui cell MUST first pass through one presentation function that removes or visibly replaces control characters and escape sequences, expands tabs, and truncates by terminal-cell width. It consumes the source as a character stream into only a width-bounded output buffer; it must not allocate a full-size character vector merely to keep the first screen cells. ESC/CSI/OSC/DCS/SOS/PM/APC forms, their eight-bit C1 forms, BEL/ST terminators, C0 controls and directional overrides are handled before a cell is emitted. New log entries are capped before storage; clean display strings are capped for rendering. Logs are never interpreted as styled markup. Cleaning belongs to presentation; structured provider data remains intact and provider parsing never trusts display text as identity (ADR 0033).

### 2.12 Keyboard and Selection Contract

The letter keys are mnemonics for terminals that deliver Latin characters. Go-to, help, filter, sort, view mode, and log follow/wrap also have control-key or function-key aliases, so the essential workflow does not depend on a Greek, Cyrillic, or other non-Latin keyboard layout producing a Latin letter. Arrows, numbers, Tab, Enter, Esc, Backspace, and Ctrl+C form the base layout-independent set. Aliases are verified through the real terminal matrix; help shows both forms.

| Context | Key | Behavior |
|---|---|---|
| Normal views | `q`, `Ctrl+C` | Quit; `Ctrl+C` also quits from every text-entry or overlay state |
| Normal views | `Enter` | Open the live Inspector and its contextual action menu for the selected item |
| Normal views | `1`–`6`, `Tab`/`Shift+Tab` | Choose Overview through Logs |
| Normal views | `Ctrl+P`, `g` | Open go-to overlay |
| Normal views | `F1`, `?` | Help overlay for the current view |
| Normal views | `F5`, `r` | Request refresh of the active source(s), bypassing only the timer |
| Views | `h`/`l` or `←`/`→` | Previous / next tab |
| Lists | `↑/↓` or `j/k`, `PgUp/PgDn`, `Home/End` | Move or scroll |
| Lists | `Ctrl+F`, `/` | Edit the current list filter |
| Lists | `F6`/`s`, `Shift+F6`/`S` | Choose sort column; reverse direction |
| Lists/details | `Enter`, `Esc` | Open details/link; close, return, or clear an overlay predictably |
| Network, Storage | `F2`, `m` | Cycle Network socket/interface modes; toggle Storage Capacity/All modes |
| Logs | `F2`, `m` | Choose a native log source without truncating its label |
| Logs | `F3`/`f`, `F4`/`w` | Toggle follow and line wrapping |
| Live Inspector | `h/j/k/l`, arrows | Move through the action menu |
| Live Inspector | `PgUp/PgDn` | Scroll the live detail pane |
| Live Inspector | `Enter`, `Esc` | Run the highlighted action or return to the parent list |
| Any non-text view | `q`, `?`/`F1` | Quit the app or open the complete key reference |
| Processes | `c` | Open termination confirmation for the selected process |
| Kill confirmation | `Enter`/`y`, `Esc`/`n` | Send the reviewed termination request, or cancel without change |
| Filter editing | Printable keys, Backspace | Edit query; they are text, not shortcuts |
| Filter editing | `Enter`, `Esc` | Apply and leave editing; cancel and restore previous query |

An overlay owns input until closed; `Esc` closes it and `q`/`Ctrl+C` quit from every non-text state. Filter, go-to and other text entry treat `q` as literal text; their button row shows typing, apply and cancel plus `Ctrl+C` quit. The normal button bar shows the same primary contract on every tab and contextual real bindings second. All bindings live in the Help window. Selection is keyed by domain identity: process identity uses PID plus known start time, services use manager identity and scope, sockets use their full endpoint tuple with provider socket id only as a tie-breaker, live Inspectors refresh by that identity, and logs preserve the source and scroll anchor. Sorting, filtering, refresh, Inspector update, or resize follows the same surviving item when possible, otherwise chooses the nearest row. A filtered-empty list is distinct from a genuinely empty source.

**Mouse input is an optional equivalent path.** After Ratatui initializes raw mode/alternate screen, Opsis enables crossterm mouse capture and disables it before terminal restore on every exit or unwind. Clicking a tab activates it; clicking a visible button badge invokes that action; a single click selects a row/action and a same-cell click within 500 ms activates it. Track click and left drag move the actual scrollbar-backed selection/viewport; wheel scrolls the active list, Inspector details or Help. Draw and hit-testing share pure geometry for bands, tabs, badges, menus and tracks rather than parsing rendered strings. Drag clears on any Up event because crossterm documents that some terminals omit button identity. Terminals without mouse reporting keep the complete keyboard path.

---


## 3. Architecture and Ownership

The layers and dependency direction are fixed:

```text
main / startup
   ├── config + terminal lifecycle
   ├── application core (state, input meaning, scheduling, policy)
   │       └── domain types and pure rules
   ├── collectors (background threads)
   │       └── platform traits ──► one OS implementation
   └── UI (pure rendering + terminal input adapter)
```

- **Domain/core** contains OS-neutral data, capability meanings, errors, and pure operations such as sorting, filtering, and deriving view state. It performs no syscalls, spawns no processes, reads no environment, and performs no blocking I/O. It MUST NOT depend on ratatui, crossterm, or a platform module.
- **Platform** turns native facts into domain snapshots. It is the only place allowed to know about OS APIs, native file formats, `/proc`, systemd, launchd, Windows services, subprocess quirks, or target-specific compilation.
- **Application** owns the current tab, selection, filters, per-source snapshots and errors, refresh policy, and quit state. It consumes provider results and turns user intent into core actions.
- **UI** renders an already-derived view and translates terminal events into input actions. It never calls a provider, reads a file, spawns a command, or decides whether a service exists. Widget helpers may cache theme/layout details but not domain data.
- **main** parses CLI/config, installs lifecycle protection, composes dependencies, and chooses an exit code.

A useful test of the boundary: replacing every real provider with a fake MUST let the complete UI run, including empty, error, slow, and unsupported scenarios. Adding an OS MUST NOT require adding a `cfg` branch to core, application, or UI.

### 3.1 Runtime concurrency decision

V1 uses standard threads and bounded channels. Tokio is not part of the default dependency set. Terminal input stays responsive because blocking platform calls run in dedicated workers: six read collectors for system, processes, network, services, storage, and logs, plus separate control workers for process termination and service lifecycle actions. Keeping mutations off read workers means a slow control request cannot freeze observation. A slow or hung source cannot delay another source or the render loop, and dropping a slow worker never blocks quit.

OS APIs and command handles can have thread affinity or mutable sampling state. Therefore `Platform` and its providers are owned by one collector thread; provider traits do not require `Send + Sync`. Values sent from that thread to the application — snapshots, capability results, log pages, and errors — MUST be `Send + 'static`. Each collector constructs its own `Platform` with the cheap `create_platform()` factory and calls only its own domain provider. The factory performs no blocking probing, and tests inject a platform factory returning fake providers. A single shared `Arc<Platform>` is explicitly not the model.

Collectors communicate results through one-slot bounded mailboxes (`sync_channel(1)` or equivalent). There is at most one outstanding request per source. If a source is still busy when its next schedule fires, the tick is coalesced; a queue of late refreshes MUST NOT grow. The UI drains results without blocking, applies the newest result, and ignores results from a cancelled generation. Shared mutable state between threads is avoided; if a small cancellation primitive is needed, it is explicitly documented and lock-free or held for trivial operations.

A collector may call a long-lived external command, such as journal tailing, but must keep its output bounded and cancellable. If a later feature needs a genuinely event-driven API that standard threads cannot support cleanly, an ADR may introduce async machinery inside that collector. Tokio must not leak into UI or domain contracts.

### 3.2 Intended source layout

This is the target layout. A file is created when its first real responsibility exists; empty “future” modules are not required except the small stubs needed for a compiling phase.

```text
Opsis/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── docs/adr/
├── src/
│   ├── main.rs                 # thin entry point and exit codes
│   ├── lib.rs                  # library surface used by integration tests
│   ├── config.rs               # schema, paths, precedence, validation
│   ├── terminal.rs             # terminal profile and RAII lifecycle
│   ├── app.rs                  # composition and application facade
│   ├── app/
│   │   ├── state.rs            # tabs, selection, filters, data states
│   │   ├── refresh.rs          # schedules, mailboxes, generations
│   │   └── action.rs           # input intent and state transitions
│   ├── core/
│   │   ├── mod.rs
│   │   ├── process.rs
│   │   ├── network.rs
│   │   ├── service.rs
│   │   ├── storage.rs
│   │   ├── log.rs
│   │   ├── system.rs
│   │   ├── capability.rs
│   │   └── error.rs
│   ├── platform/
│   │   ├── mod.rs              # target selection, inside platform only
│   │   ├── traits.rs
│   │   ├── unsupported.rs      # honest empty-capability providers
│   │   ├── native.rs            # shared sysinfo base, still inside platform
│   │   ├── linux/
│   │   │   ├── mod.rs
│   │   │   ├── process.rs
│   │   │   ├── network.rs
│   │   │   ├── service.rs
│   │   │   ├── storage.rs
│   │   │   ├── logs.rs
│   │   │   └── system.rs
│   │   ├── macos/mod.rs        # split as domain files arrive
│   │   └── windows/mod.rs      # split as domain files arrive
│   └── ui/
│       ├── mod.rs
│       ├── layout.rs
│       ├── overview.rs
│       ├── processes.rs
│       ├── network.rs
│       ├── services.rs
│       ├── storage.rs
│       ├── logs.rs
│       ├── widgets.rs
│       └── theme.rs
└── tests/
```

The directory path of a developer workstation is irrelevant; `Opsis` is the repository root. Static library modules may be added to `core` when a type has real behavior. Do not create a generic “utils” or “helpers” module without a domain name.

### 3.3 Dependencies and build policy

Use the fixed base: Rust, ratatui with crossterm, sysinfo as a cross-platform data source inside platform adapters, Linux procfs where it gives data sysinfo cannot, clap, thiserror, serde/toml, and anyhow only at the executable boundary. Small cross-platform helpers such as directories for OS config locations and unicode-width for terminal cells are appropriate when their feature needs them. Tokio is not a default dependency.

Every dependency must have a named purpose and be replaceable behind a module boundary. Platform-specific crates are target-specific dependencies where practical. Commit `Cargo.lock` for reproducible binaries. CI compiles all three target families from Phase 0, so an accidental Linux-only import in shared code is caught immediately. Do not hard-code dependency versions in this plan; use versions compatible with the project’s documented Rust toolchain and verify them in CI.

---

## 4. Domain Model and Provider Contracts

All data presented by the UI comes from these OS-neutral types. A unit is part of the name: bytes are never called “memory”, timestamps are not `Duration`, and percentages are not unlabelled floats. Unknown individual fields use `Option`. A skipped item is counted, not invented.

### 4.1 Processes

```rust
pub struct ProcessInfo {
    pub pid: u32,
    pub ppid: Option<u32>,
    pub start_time: Option<SystemTime>,
    pub name: String,
    pub executable: Option<PathBuf>,
    pub command: Option<Vec<String>>, // None = unreadable; Some(vec![]) = empty
    pub user: Option<String>,
    pub cpu_percent: Option<f32>,  // see semantics below
    pub memory_rss_bytes: Option<u64>,
    pub memory_vms_bytes: Option<u64>,
    pub state: ProcessState,
    pub threads: Option<u32>,
    pub nice: Option<i32>,
}

pub enum ProcessState {
    Running, Sleeping, Zombie, Stopped, Unknown,
}
```

- CPU is the change in process CPU time over the provider’s sampling window. `100.0` means all of one logical CPU; a multithreaded process may exceed `100.0`. The UI may cap a bar visually at 100 while displaying the true number. Before a meaningful delta exists, the value is `None`, never `0`. The default CPU sort breaks ties by memory descending and then PID ascending.
- Memory fields are bytes. RSS and virtual memory are not interchangeable; if a platform exposes a different accounting concept, it maps only when the meaning matches, otherwise the field is unavailable.
- `name` is a label, not identity. Identity is `(pid, start_time)` when start time is known, because PIDs are reused. Sorting by PID alone is not stable selection semantics.
- `command` is optional argv, not a single pre-joined shell command. `None` means not readable; `Some(vec![])` means the argv really is empty. Arguments can contain spaces, secrets, or control characters. Joining is a presentation choice.
- `nice` is optional because Windows priority classes are not Unix nice values. Do not fabricate a mapping. Similarly, state variants map only when their meanings are equivalent.

The termination flow captures an immutable `ProcessTarget { pid, start_time, name }` from the selected row. Immediately before sending either request it refreshes that PID and verifies the start time still matches. A mismatched or missing start time is refused rather than acting by PID alone. Unix offers graceful SIGTERM (`TerminateSignalSent`) and forceful SIGKILL (`KillSignalSent`) as separate explicit choices; Windows exposes only forceful `TerminateProcess` and marks graceful termination Unavailable. Both outcomes mean signal/request acceptance, never that the process has exited. A later process snapshot verifies disappearance or graceful termination reports that the process may still be running; forced termination remains a separate deliberate fallback.

### 4.2 Network sockets and interfaces

```rust
pub struct SocketInfo {
    pub protocol: TransportProtocol, // Tcp, Udp in v1
    pub local: SocketAddr,
    pub remote: Option<SocketAddr>,
    pub state: SocketState,
    pub owner: Option<ProcessRef>,
    pub socket_id: Option<u64>,     // stable only within this provider/snapshot
}

pub struct ProcessRef {
    pub pid: u32,
    pub start_time: Option<SystemTime>,
    pub name: Option<String>,
}

pub enum SocketState {
    Bound, Listen, Established, TimeWait, CloseWait,
    SynSent, SynRecv, Other(String), Unknown,
}

pub struct InterfaceInfo {
    pub id: InterfaceId,          // provider-scoped stable identity
    pub name: String,
    pub display_name: Option<String>,
    pub mac_address: Option<String>,
    pub addresses: Vec<InterfaceAddress>,
    pub admin_up: Option<bool>,    // administrative intent
    pub oper_up: Option<bool>,     // operational link state
    pub is_loopback: Option<bool>,
    pub mtu: Option<u32>,
    pub link_speed_bps: Option<u64>,
    pub rx_bytes_total: Option<u64>,
    pub tx_bytes_total: Option<u64>,
    pub rx_bytes_per_sec: Option<f64>,
    pub tx_bytes_per_sec: Option<f64>,
}

pub struct InterfaceAddress {
    pub address: IpAddr,
    pub prefix_len: u8,
}
```

The raw socket domain is OS-neutral; “listening ports” is derived in core by selecting the relevant states, not a second inconsistent query. TCP `Listen` is clear. UDP normally has no listener state: a bound socket is not evidence that a process is accepting traffic. Display UDP as bound/connected, and do not claim the exact state a platform cannot report. `SocketAddr` preserves IPv4/IPv6 and the IPv6 scope needed for link-local addresses. Numeric addresses are intentional. Socket ownership is best effort and may be absent while the socket row remains valid. Unix-domain sockets, packet capture, DNS resolution, routes, and firewall rules are outside v1.

Interface rows are not sockets. An interface may have multiple addresses, be up without an address, or be administratively enabled while operationally down. `admin_up` and `oper_up` are separate optional facts and are never inferred from one another; the compact state word explains combinations such as “up”, “down”, or “admin up, no link”. Byte rates are deltas of interface counters over monotonic time. Counter reset, interface recreation, or a missing previous sample produces `None` for that rate, never a huge spike or zero. Totals and rates use bytes, link speed uses bits per second, and loopback is classified rather than silently discarded.

### 4.3 Services and logs

```rust
pub struct ServiceId {
    pub scope: ServiceScope,       // System, User
    pub native_name: String,       // manager-native identifier
}

pub struct ServiceInfo {
    pub id: ServiceId,
    pub display_name: String,
    pub description: Option<String>,
    pub state: ServiceState,
    pub state_detail: Option<String>,
    pub log_source: Option<LogSourceId>,
}

pub enum ServiceState {
    Active, Inactive, Failed, Activating, Deactivating, Unknown,
}

pub struct LogSource {
    pub id: LogSourceId,
    pub label: String,
}

pub struct LogEntry {
    pub timestamp: Option<SystemTime>,
    pub level: LogLevel,
    pub provider: Option<String>,
    pub event_id: Option<String>,
    pub record_id: Option<String>,
    pub message: String,
    pub truncated: bool,
}

pub struct LogCursor(String); // provider-opaque continuation token

pub struct LogPage {
    pub source: LogSourceId,
    pub entries: Vec<LogEntry>,
    pub captured_at: SystemTime,
    pub next_cursor: Option<LogCursor>,
    pub reset: bool,               // requested cursor expired; this is a fresh tail
}
```

A service is managed by a service manager, not by `Opsis`. `native_name` is stable identity within its manager and scope; it is data, never interpolated into a shell. Linux `sub_state`, launchd details, and Windows service states are manager details: preserve useful raw status in `state_detail` and map only comparable meanings to `ServiceState`. There is no universal service↔PID or service↔memory relationship, so those are not core fields. `log_source` is a link only when the provider can establish it. A log read takes a source, an optional provider cursor, and a bounded maximum line count. With no cursor it returns a recent tail and the cursor for the newest entry when the provider supports continuation. With a cursor it returns later entries; bounded query adapters may return the newest page since that cursor and document that a burst above the limit can omit older intervening entries. If a cursor has expired or was invalidated by rotation, the provider returns a fresh tail with `reset = true`. A provider that cannot give reliable continuation returns `next_cursor = None` and declares follow unsupported or partial; the UI never guesses progress by comparing timestamps or message text. Limits are 500 entries per request and a 2,000-entry ring in the application. Provider message payloads are capped at 4,096 characters; `truncated = true` and presentation shows `[payload truncated]` rather than silently shortening native text. Raising these limits changes this contract. The application issues at most one follow read at a time. Pausing follow stops issuing reads; resuming continues from the retained cursor or accepts an explicit reset. Provider cursors are opaque and are never parsed by core or UI.

### 4.4 Storage

```rust
pub struct FileSystemInfo {
    pub id: FileSystemId,        // provider-scoped row identity
    pub mount_point: PathBuf,
    pub source: Option<String>,  // device, volume, share, or provider label
    pub fs_type: Option<String>,
    pub kind: FileSystemKind,
    pub is_read_only: Option<bool>,
    pub total_bytes: Option<u64>,
    pub used_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
}

pub enum FileSystemKind {
    Local, Remote, Pseudo, Unknown,
}
```

Storage models mounted filesystems, not physical disks or I/O devices. Capacity has four different quantities: total, used, free (including space reserved from ordinary users), and available to the reporting user or process. They are optional and MUST NOT be substituted for each other. Used or usage percentage is shown only when the provider supplies the required meaning or a documented derivation is exact; missing capacity never becomes zero. Used percentage, when derivable, is `used / total`; available percentage, when shown, is labeled separately. Mount points and sources are native display values, not parsed shell paths. A unique provider id identifies each row even when bind mounts or volumes share a device. `Capacity` includes Local and Remote entries with usable capacity and excludes Pseudo by default; `All mounts` includes the rest and preserves entries with unknown metadata. Containers see the mount namespace available to them. A remote or disconnected filesystem can stall a statistics call, so Storage runs in its own collector.

### 4.5 System snapshot and generic snapshot

```rust
pub struct SystemSnapshot {
    pub hostname: Option<String>,
    pub os_display: Option<String>,
    pub uptime: Option<Duration>,
    pub load_average: Option<LoadAverage>,
    pub cpu: Option<CpuSummary>,
    pub memory: Option<MemoryInfo>,
    pub captured_at: SystemTime,
}

pub struct LoadAverage {
    pub one: f64, pub five: f64, pub fifteen: f64,
}

pub struct CpuSummary {
    pub logical_count: Option<u32>,
    pub usage_percent: Option<f32>, // aggregate 0.0–100.0
}

pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: Option<u64>,
    pub swap_total_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
}

pub struct Snapshot<T> {
    pub items: Vec<T>,
    pub captured_at: SystemTime,
    pub skipped_items: usize,
}
```

Aggregate CPU usage is a delta over the sampling window of the system provider and is `None` before a meaningful delta exists. Unlike process CPU, it is normalized to `0.0–100.0` of total capacity. A load average is `None` where the OS does not define one (Windows is the normal example); do not synthesize a Unix-looking number. “Used” memory is derived from total minus available rather than stored as a second possibly contradictory fact; swap-used is reported explicitly because a general swap-available value is not portable. `skipped_items` counts entries a successful collection could not read. If the list itself cannot be obtained, return an error instead.

### 4.6 Capabilities and honest absence

Capabilities describe user-visible operations on the running host, not compile target or implementation details. They can be dynamic: a Linux container without a service manager, a restricted user, or a host with journal access disabled changes what is available. Core defines support levels such as `Supported`, `Partial`, `RequiresPrivilege`, and `Unavailable`: for example `process.list`, `process.details`, `process.terminate`, `process.kill`, `network.sockets`, `network.ownership`, `network.interfaces`, `network.traffic`, `services.list`, `services.control`, `storage.filesystems`, `logs.read`, `logs.follow`, `system.cpu`, `system.load_average`, or `system.swap`. Runtime permission/policy failures remain explicit errors even when the OS supports the operation.

UI policy depends on these named capabilities. It must not ask `has_systemd`. A partial capability displays the data that exists and marks what does not. An unavailable domain has a useful explanation and a normal empty-capability provider; “unsupported” is never represented by an exception or by a convincing-looking zero.

### 4.7 Errors, partial results, and absence

Provider failures use a domain error, not `anyhow::Error`. The error has a stable kind (permission denied, not found, temporarily unavailable, timed out, unreadable/invalid native data, I/O), the operation that failed, a readable context message, a retryability hint, and an optional diagnostic source. Native error codes stay in diagnostics and never become the only user-facing explanation.

| Situation | Representation | UI behavior |
|---|---|---|
| One field cannot be read | That `Option` field is `None` | Show an explicit unavailable marker |
| Some rows cannot be read | Successful snapshot plus `skipped_items` | Show the list and a partial-data notice |
| Whole list cannot be read now | `Err(PlatformError)` | Keep last good snapshot if any; mark stale and show error |
| Feature does not apply / not allowed | Capability state | Explain unsupported or required privilege |
| Method worked, zero rows exist | Empty snapshot, no error | Show a genuine empty state |

`PlatformError` implements `std::error::Error` with `thiserror`. `anyhow` may wrap errors while choosing an exit code or printing a startup failure, but MUST NOT appear in domain types or provider traits.

### 4.8 Provider traits

Traits are synchronous and return snapshots. `&mut self` permits samplers to retain the previous counters needed for rates. They are owned by one collector thread.

```rust
pub trait ProcessProvider {
    fn capabilities(&self) -> ProcessCapabilities;
    fn sample(&mut self) -> Result<Snapshot<ProcessInfo>, PlatformError>;
}

pub trait ProcessControlProvider {
    fn capabilities(&self) -> ProcessControlCapabilities;
    fn terminate(&mut self, target: &ProcessTarget) -> Result<ProcessControlOutcome, PlatformError>;
    fn kill(&mut self, target: &ProcessTarget)
        -> Result<ProcessControlOutcome, PlatformError>;
}

pub trait NetworkProvider {
    fn capabilities(&self) -> NetworkCapabilities;
    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError>;
    fn sample_interfaces(&mut self)
        -> Result<Snapshot<InterfaceInfo>, PlatformError>;
}

pub trait ServiceProvider {
    fn capabilities(&self) -> ServiceCapabilities;
    fn sample(&mut self) -> Result<Snapshot<ServiceInfo>, PlatformError>;
}

pub trait ServiceControlProvider {
    fn capabilities(&self) -> ServiceControlCapabilities;
    fn control(&mut self, target: &ServiceId, action: ServiceAction)
        -> Result<ServiceControlOutcome, PlatformError>;
}

pub trait StorageProvider {
    fn capabilities(&self) -> StorageCapabilities;
    fn sample(&mut self) -> Result<Snapshot<FileSystemInfo>, PlatformError>;
}

pub trait LogProvider {
    fn capabilities(&self) -> LogCapabilities;
    fn list_sources(&mut self) -> Result<Vec<LogSource>, PlatformError>;
    fn read(&mut self, source: &LogSourceId, after: Option<&LogCursor>, max_lines: usize)
        -> Result<LogPage, PlatformError>;
}

pub trait SystemProvider {
    fn capabilities(&self) -> SystemCapabilities;
    fn sample(&mut self) -> Result<SystemSnapshot, PlatformError>;
}
```

A concrete name such as `ProcessCapabilities` is a small grouped value; `PlatformCapabilities` is the aggregate copied into application state. Capabilities can change between calls, so each collector returns the current capability value with every completed attempt, including failures; the application replaces its last capability view from that envelope. The `capabilities()` method is infallible and reports the last state determined by the provider. If an attempt fails before it can probe, the envelope carries the previous capabilities plus the source error; the UI does not assume everything is still supported. The remaining capability fields follow the user-visible operations in section 4.6. `max_lines` is clamped to a small hard upper bound by the implementation as well as validated by the caller.

`Platform` owns one boxed implementation of each provider. Each OS module exports `pub fn create_platform() -> Platform`; target selection and `#[cfg]` live in `platform/mod.rs`. The factory is cheap and does not probe the OS. The platform owns read providers for processes, network, services, storage, logs, and system plus separate process-control and service-control providers. Unsupported domains use the shared honest providers in `platform/unsupported.rs`. The UI never constructs a platform or sees these traits directly.

### 4.9 Native commands as adapter detail

A provider may use a native command when no small stable API is practical, especially for systemd/journal access. Such an adapter must invoke a trusted executable directly with an argument vector, never through `sh -c`, `cmd /c`, or string concatenation with service names. It fixes a deterministic locale/environment where output is parsed, uses a timeout, limits captured output, terminates a timed-out child, and parses into domain types through a separately testable function. Fallback executable locations for root-run processes must not trust an attacker-controlled working directory. A command missing or failing becomes an unavailable capability or provider error, never a panic.

### 4.10 Action and Verification Model

Actions follow one model across domains even though control traits remain separate:

- **Target:** immutable selected identity. Processes use PID plus start time; services use manager-native name plus scope. A target is revalidated immediately before the action. Process graceful termination is preferred where supported (`TerminateProcess` has no graceful variant on Windows); force termination is a separate explicit choice.
- **Request:** domain action enum (`ProcessAction::Terminate`, `ProcessAction::Kill`, `ServiceAction::Start`, `Stop`, `Restart`) plus target. Only actions valid for the observed current state/capability are offered. Actions are not serialized user commands.
- **Acceptance:** a control provider returns only that the OS/manager accepted or queued the request. It never fabricates the resulting state.
- **Confirmation:** the application refreshes the authoritative read provider until the expected state is observed, the action fails, or a bounded observation deadline expires. `Requested`, `In progress`, `Confirmed`, `Failed` and `Unknown outcome` are distinct. A restart is confirmed only after the service is observed active again after leaving its prior state, avoiding a false success from a pre-action snapshot.
- **Retries:** reads retry on schedule; mutations do not automatically retry because a timeout can mean “already applied”. The user decides to retry after seeing the outcome. One mutation per target is in flight at a time.
- **Permission/policy:** OS, service manager, polkit/UAC or other policy remains authoritative. Opsis never elevates itself and never shells out to bypass a denied native operation. Requesting administrator/root is the user’s choice before launching Opsis.
- **Feedback:** footer/notice shows request in progress and final accepted/confirmed/error text; row state updates only from new snapshots. Logs/details may be offered as navigation after a failure. No action silently changes a different row after sorting or refresh.

Control providers receive their own bounded worker and timeout policy separate from read collectors. Fake control providers make confirmation, rejection, timeout and delayed-confirmation flows deterministic in UI tests. Native tests may mutate only a disposable fixture owned by the test (child process or test service/unit created for the CI job), never a production service.

---

## 5. State, Refresh, and Lifecycle

The application stores per-source `DataState<T>`: the last accepted snapshot, its capture time, monotonic last-success and in-flight start instant, current error, and the capabilities returned with the latest completed attempt. At most one request is outstanding per source, so a separate queued generation is unnecessary; source-specific result correlation (for example Log source ID) rejects stale work. The application derives a slow-request notice after three seconds and keeps prior data visible as stale with the monotonic last-good age. A newly opened source begins in `Loading`. Success replaces the last good value. Failure does not erase it; if no value was ever accepted the panel remains an error state.

Refresh defaults are deliberately modest and centralized in configuration: system every 2 s, processes every 2 s, network every 3 s, services every 10 s, storage every 10 s, and the selected log page every 1 s only while Logs is visible and following is enabled. System always runs because the header needs host/freshness and Overview needs pressure data. Process, network, service, and storage collectors are demanded when their own view is active or when Overview is active, because Overview summarizes them. On the Network tab only the selected socket or interface mode is collected; Overview demands both boundary sets for its socket and interface counts. Storage frequency is slow because capacity changes slowly and remote stat calls may block. With a different tab active, list-only data that Overview does not need pauses. `r` requests an immediate refresh of all sources demanded by the active view (all demanded sources on Overview). Bounds prevent zero or very rapid loops. Opening a tab requests a sample immediately if demanded data is absent or past its interval.

Only snapshots trigger recalculation. Sorting and filtering run on the accepted in-memory snapshot, never during provider collection. Rendering clones only visible rows and sanitizes only text that reaches the screen. The event loop waits on input/results with a bounded timeout; a 250 ms tick is enough for timers and a busy indicator, while a frame is emitted only when something visible changed. This matters over high-latency SSH links: no continuous animation loop and no full-rate redraws.

Scheduling, timeouts, and staleness use monotonic `Instant` time; `SystemTime` is for display because wall-clock adjustments can jump. Rate and age helpers accept time as a parameter so tests do not depend on sleeping. On quit, stop scheduling, mark collectors cancelled, and leave without waiting indefinitely for a stuck external operation. Terminal restoration happens on the main thread before worker shutdown waits. Workers never write to the terminal. A native call can exceed its expected deadline or remain stuck in a syscall. The application reports it as slow, preserves other sources and input, and does not start another call in the same collector. Rust cannot safely kill an arbitrary blocked native thread; the honest fallback is an unavailable/stale source until it returns or the process exits. Subprocess adapters terminate their owned child at timeout. On panic, the main terminal guard still runs; a worker panic is converted into a source failure without emitting its default stderr trace, and a worker with known capabilities can accept later scheduled requests. Waiting for or force-terminating a child stays behind the platform boundary.

---

## 6. Configuration, CLI, and Security

V1 exposes `opsis` with `--config <path>`, `--color <mode>`, `--unicode <mode>`, `--help`, and `--version`. Additional flags need a concrete user need. There are no operational subcommands. A future non-interactive export mode is a separate format contract, not something activated accidentally when stdout is redirected. Exit status 0 means a normal quit; 2 means bad usage/configuration or a non-interactive terminal before the UI starts; 1 means an unexpected startup/runtime failure. Source collection failures after entry are shown in the UI and do not by themselves end the process.

Configuration is a small, schema-versioned TOML file. It may override display profile, the startup view, and the bounded refresh intervals. A complete initial file is:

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

Intervals are integers in milliseconds, each bounded from 500 through 3,600,000. Logs is not a startup-tab value because it needs a selected source; it is reached directly or through `g`. Storage starts in its default Capacity mode. Precedence is explicit CLI flag, then config value, then default. The standard per-user config directory comes from a cross-platform directories implementation: XDG locations on Linux, Application Support on macOS, and AppData on Windows. On Linux the conventional path is `$XDG_CONFIG_HOME/opsis/config.toml` with `~/.config` as fallback. Do not search the current working directory implicitly. A missing default config is fine; a missing explicit `--config` file or invalid value is a startup error. Unknown keys and future schema versions produce a clear warning/error rather than partially applying a guessed interpretation. `Opsis` does not write configuration in v1 and stores no secrets.

Security follows from the local operational-console model: least privilege, no automatic elevation, no network calls, no shell interpolation, bounded native output, safe text rendering, and no persistence of inspected command lines/log contents. Every mutation is allowlisted and target-specific. Processes require PID plus start-time revalidation; services require native name plus manager scope. Confirmation names host, target, action and consequence; Esc is the safe cancel; Opsis refuses to kill itself; the OS/manager still enforces permission, policy and protected-object rules. Results are reported in the footer, and a fresh authoritative snapshot must confirm the expected state before success is claimed. Missing permission or policy denial is shown honestly, and the user decides whether to relaunch with more privilege. There is no arbitrary command runner or “run as admin/root” escape hatch.

---

## 7. What Each Operating System Can Honestly Provide

The common model is a target, not a claim that all native concepts are identical.

| Domain | Linux | macOS | Windows |
|---|---|---|---|
| Processes | sysinfo plus procfs for details; forceful kill after identity revalidation | sysinfo plus native APIs where needed; forceful kill after identity revalidation | sysinfo plus Win32 APIs where needed; `TerminateProcess` semantics after identity revalidation |
| Sockets and interfaces | native socket tables/procfs and interface counters; owner mapped through process descriptors when permitted | native socket, interface, address, and counter APIs; owner best effort | IP Helper TCP/UDP tables, adapter addresses, and interface tables; owner best effort |
| Services | systemd System and current-user managers when reachable; one missing manager yields a partial snapshot | launchd active privilege domain: System as root, current-user otherwise | Service Control Manager |
| Storage | mounted filesystems and capacity from native mount/statistics interfaces | mounted volumes and capacity from native interfaces | mounted volumes, filesystem types, and capacity from Win32 APIs |
| Logs | system and readable current-user journald, with scope-specific unit sources | bounded Unified Logging recent-window polling (`Partial`), subject to access and cost limits | Event Log, subject to channel/read access |
| System | sysinfo/procfs | sysinfo/native APIs | sysinfo/native APIs; no Unix load average |

This implies several first-class unsupported/degraded cases: systemd is absent in many containers and minimal distributions; a restricted journal user cannot read all units; containers see their own PID, mount, and network namespaces rather than the host; WSL is a Linux userland with runtime-dependent systemd and its own namespaces; launchd and Windows services are not systemd units; Windows does not provide Unix load averages; Event Log and Unified Logging are query systems, not files with a universal tail. Interface byte rates are unavailable when counters are missing or reset; remote or sleeping filesystems can make a storage request slow or unavailable; pseudo/filesystem-like mounts vary by OS. A service-owned log link is shown only where known. System CPU/memory readings use the scope exposed by the native API and in a container may describe the kernel host rather than cgroup quotas; v1 does not present them as container limits. These are runtime capabilities and explicit scopes, not special cases in the UI.

---

## 8. Development Phases and Gates

Every phase ends with a compiling, runnable project, relevant automated tests, formatting, clippy, and an update to this document only if a contract changed. A gate is reviewed through all three project priorities: the implementation matches this contract, it preserves cross-platform compiling and design rules, and its visible flow has been exercised on real terminals. Automated tests support that review but do not replace it. Linux is the first deep implementation, but all target code and the UX contracts must keep the other platforms in view throughout.

### Phase 0 — Contracts and compilable shell

Create the crate and layout, domain types, capabilities, domain error, provider traits, unsupported/fake providers, minimal app state/action loop, terminal lifecycle, the six-tab responsive shell, semantic theme profiles, go-to/help overlays, and clean quit. Establish CI for Linux, macOS, and Windows and UI tests with fake providers. No real OS observation is required, and no `cfg` may appear outside `platform`. **Gate:** all targets compile, fake-backed UI runs, tabs/resize/help/quit, keyboard aliases, and terminal restoration tests pass, and a failure/empty/unsupported fake is shown honestly. The opening path is verified: bare `opsis`, `--help` and `--version` without a TTY, non-interactive/startup errors before raw mode, and exit while loading. A deliberately slow fake must not delay the structured first frame or the first useful host/system data.

### Phase 1 — Linux system and processes

Start with the shared `sysinfo`-backed `SystemProvider` and `ProcessProvider` base used by all three targets, as recorded in ADR 0001, so real Overview and Processes data can be checked during implementation. Then add a Linux-specific deep pass for fields that need procfs/native interfaces. Implement real mappings and delta sampling, including aggregate CPU and the Overview pressure/host composition. Add the process table, numeric and sortable columns, filtering, details, selection tracking, and honest Overview attention from available sources. Add the separate process-control provider and confirmed `c` flow: stale-identity refusal, self-kill refusal, protected/permission failure, signal-accepted feedback and prompt refresh. Test parsers/mapping, CPU first-sample semantics, PID reuse identity, inaccessible rows, partial fields, empty data, refresh failure retaining the last snapshot, and real termination only of a sacrificial child process. **Gate:** useful, accurate list on a normal Linux host and under an unprivileged user and SSH; no blocking platform call on the UI thread; no kill occurs without confirmation or identity validation.

### Phase 2 — Linux network

Start, as recorded in ADR 0003, with the shared `sysinfo` interface collector so real addresses, operational state, MTU/link speed, totals and monotonic-delta rates are visible across targets. Implement native socket tables per OS without localized command parsing: Windows through IP Helper owner-PID tables (ADR 0004), Linux through `/proc/net` plus descriptor ownership (ADR 0007), and macOS through the bounded system lsof adapter (ADR 0009). Implement derived Listening/bound and All modes: numeric endpoints, protocol/state filters, and process association reported as optional. Test IPv4/IPv6, wildcard endpoints, TCP state mapping, UDP semantics, missing ownership, vanished processes, restricted reads, multiple interface addresses, counter reset, interface recreation, loopback labeling, and absent counters. **Gate:** socket and interface modes are correct for the visible network namespace on every claimed platform, connections are useful, rates never spike after a reset, and lack of privilege degrades ownership without losing readable rows.

### Phase 3 — Linux storage

Use native per-OS mount tables as recorded in ADR 0006: Linux `/proc/self/mountinfo` + statvfs, macOS getfsstat, Windows logical drives/device mapping/capacity APIs. SMB/CIFS, SSHFS/FUSE, NFS, AFP/WebDAV and mapped network drives must appear where the OS exposes them as mounts or drive letters, with total/free/available/used/read-only data distinguished honestly. Add Capacity/All mounts modes, numeric capacity columns, filtering, details, selection identity, and unknown/read-only/remote states. Test mount and capacity mapping with fixtures, free-versus-available semantics, reserved space, bind-mount duplicates, pseudo classification, vanished mounts, missing capacity, and a deliberately slow or hung fake collector. **Gate:** capacity-bearing filesystems are correct for the visible mount namespace, the default view is readable, and a blocked remote mount never delays another panel or quit. Windows disconnected UNC connections and non-drive-letter provider mounts require a separate adapter if requested.

### Phase 4 — Linux services and logs

Implement native service enumeration per OS: Windows Service Control Manager first (ADR 0010), Linux systemd and macOS launchd in their platform slices, with honest unavailable states when no manager is reachable. Add separate start/stop/restart control capabilities with contextual preview, state-dependent actions, OS policy errors and post-action confirmation per section 4.10. Then add journal/log sources and bounded pages. Wire service-to-log navigation only when a link is known. Implement log follow, pause-on-history-scroll, wrapping, filtering, and explicit follow state. Test with fake managers and disposable test units; normal tests do not control production services. **Gate:** enumeration and lifecycle actions work with explicit permission/confirmation and verified state changes, failed services are clear, log pages stay bounded and responsive, a missing journal permission is legible, and the UI has no systemd vocabulary or assumptions.

### Phase 5 — Hardening and daily-use polish

Exercise partial failure and stale data everywhere; finish the visual hierarchy, typography/units, stable selection, context hints, go-to/sort/help overlays, and responsive layouts; complete config loading and precedence; verify cancellation/timeouts and diagnostics never touch the TUI. Stress huge process/socket/interface/filesystem lists, long hostile strings, tiny terminals, rapid input, slow or hung providers, panics, and reconnect-like termination. Measure idle CPU/memory and coalesce redundant work. **Gate:** the documented Linux experience is reliable locally and through SSH, tmux/Screen, color/no-color, UTF-8/ASCII, and tight terminals.

### Phase 6 — macOS

Implement real processes and system data first, then network sockets/interfaces, launchd services, mounted-volume storage, and log sources as each can meet the contract. Missing load/swap/ownership/traffic/capacity/log access uses capability states. Native mapping and UI snapshot tests join CI. **Gate:** native macOS execution in a real terminal has correct processes/system and honest degraded domains; no Linux tool or path is invoked on macOS.

### Phase 7 — Windows

Implement native processes and system data, then IP Helper sockets and interfaces, mounted-volume storage, Service Control Manager enumeration, and Event Log sources as their contracts permit. Handle Windows text encoding, path rules, console input/lifecycle, and thread affinity inside platform/terminal adapters. Verify Windows Terminal/ConPTY locally and a Windows OpenSSH session where available; legacy console support is claimed only if tested. **Gate:** native Windows execution has correct core data, absent Unix concepts are capability states, and terminal restores and input work in PowerShell and Windows Terminal.

### Phase 8 — Release readiness

Publish documented builds for the tested Linux, macOS, and Windows targets, including the chosen glibc/musl Linux artifacts and tested architectures. Reproducible build instructions, version output, startup-error wording, configuration reference, privilege explanation, support matrix, and manual accessibility/terminal checks are complete. **Gate:** a clean checkout builds from the documented toolchain, all CI checks pass, and the manual matrix has recorded results for each claimed platform. Additional signals, configuration changes or remote-host support start with a new ADR, not a phase checkbox.

### Recorded gate ledger — 2026-12-25

- **Phases 0–5:** complete for the recorded Linux/Windows shared foundation. Fedora 45 real PTY matrices cover SSH-like transport, sizes, profiles, latency, stress and cleanup; tmux 3.8 and GNU Screen 5.0.3 were exercised in a rootless disposable container. The Phase 5 review evidence is the set of dated files under `docs/verification/`.
- **Phase 6 — macOS:** complete for the recorded native Intel runner. GitHub Actions `macos-26-intel` executed native lsof, launchd, Unified Logging, storage and process checks, plus a real kernel-PTY Opsis flow (Overview → Logs → Help → Processes → clean quit), clippy and release build. Named manual Terminal/iTerm2 and physical Greek-keyboard sessions are not claimed as separately exercised.
- **Phase 7 — Windows:** complete for the modern Windows/ConPTY path. Native System/Process, IP Helper, SCM, Event Log, sacrificial-child control and a real `CreatePseudoConsole` end-to-end TUI flow pass locally. Windows OpenSSH is unavailable on the recorded host and is not claimed; legacy conhost is not claimed.
- **Phase 8 — release:** complete for the automated release record. The public `HellasDev/Opsis` repository builds with `--locked`; GitHub Actions native jobs are green on Ubuntu, macOS Intel and Windows. v0.1.0 and its checksums remain available, while v0.1.1 is the first release whose complete source snapshot includes the dual open-source license, community policies, privacy/code-signing statements and Windows product-version metadata. The remaining unrecorded manual sessions listed above are outside the automated claim.

### Open-source licensing and distribution readiness

Opsis source is dual licensed under MIT OR Apache-2.0, with the complete texts in `LICENSE-MIT` and `LICENSE-APACHE`. Both are OSI-approved permissive options and do not constitute commercial dual-licensing. Contributions intentionally submitted for inclusion use the same dual license unless explicitly stated otherwise. Contribution, conduct, security, privacy, changelog, issue/PR and dependency-maintenance files are part of the public repository (ADR 0034).

SignPath Foundation is the intended future free signing route for this individual-maintained open-source project. The public [code signing policy](docs/CODE_SIGNING_POLICY.md) records current unsigned status, planned SignPath provenance, privacy and committer/reviewer/approver roles. No SignPath certificate or signing workflow is claimed before an application is accepted. Windows executables now embed ProductName Opsis and consistent product/file version metadata (verified as `0.1.1`) for future signing restrictions. v0.1.1 is the first release built entirely under this licensed and governed source snapshot; v0.1.0 remains published unchanged for provenance.

---

## 9. Verification Contract

Tests protect contracts, not incidental widget arrangement. Use four complementary layers:

1. **Core and application unit tests:** filtering, sorting tie-breakers, selection through refresh, Overview aggregation and attention, capability demand and runtime capability replacement, Storage capacity/permission semantics, interface rate reset handling, slow/in-flight state, log cursor/reset and bounded ring behavior, follow pause/resume, refresh intervals/coalescing, error retention, config precedence, formatting, zero/partial semantics. Inject time or pass `now` to pure functions where needed.
2. **Adapter contract tests:** native parsing/mapping lives in small functions tested with representative captured fixtures. Contract tests run against each provider and test permissions/unavailability as outcomes. CI does not assume root, systemd, or privileged ownership.
3. **UI tests:** ratatui’s `TestBackend` drives deterministic frames through fake platforms for Overview sections arriving independently, loading, empty, partial, stale, error, unsupported, details, Network socket/interface modes, Storage Capacity/All modes, filter/sort/go-to/help modes, slow-request notice, log follow/pause/wrap, selection after updates, resize, no-color/ASCII, and escape-sequence injection. Assert essential text, state markers, and no control-sequence leakage; avoid brittle pixel-perfect tests for every spacer.
4. **CI and manual smoke tests:** Linux/macOS/Windows build, `cargo test --workspace --all-targets`, `cargo fmt --check`, and clippy with warnings denied. Automated jobs cover pure logic and compile/native fixtures; real terminals, services, privilege, and SSH sessions are checked manually.

The manual matrix must include local and SSH execution; Linux through OpenSSH plus tmux/Screen; Windows Terminal, a Windows OpenSSH session when configured, and local macOS Terminal/iTerm2; privileged and unprivileged users; systems with and without the optional service/log manager; sizes around `40×10`, `60×16`, `80×24`, and wide terminals; UTF-8 and ASCII; color levels and `NO_COLOR`; and at least a Greek non-Latin keyboard layout to verify the control/function-key aliases for essential actions. Also test injected latency and input responsiveness, not only a local fast terminal. Record claimed matrices with platform/version and result; an untested terminal is not a promise.

The Phase 5 Linux resource audit used the optimized 2.3 MiB musl binary as an ordinary user on the four-core Fedora host. A quiet Overview averaged 1.833% of one core, 3.5 MiB RSS, nine threads and 53.6 PTY bytes/s over 30 seconds; CPU accounting included reaped native child commands. Paused Logs averaged 0.200% of one core and 12.5 bytes/s over 20 seconds; following Logs averaged 1.250% and 673.7 bytes/s while journal records arrived. RSS remained below 3.7 MiB during the post-startup samples and the process high-water mark was 4.4 MiB. A deliberately blocked fake provider received one call across 24 scheduler ticks spanning twelve seconds, and a quiet tick with no completed result did not request a redraw. Raw method, exact samples and limits are recorded in `docs/verification/2026-12-25-fedora-idle-resource.md`.

Startup is a first-class part of this matrix. On every claimed platform, exercise bare `opsis`, `--help`, `--version`, a missing default config, an invalid explicit config, redirected input/output, a terminal below minimum size, a slow provider, and a provider that fails before any good sample. Quit with `q` and `Ctrl+C` while loading and while data is live. Measure time to the first structured frame and time to first useful host/system data separately, and record where any wait occurs. A feature must not add a synchronous probe, decorative delay, setup ceremony, or a slower first useful screen.

Process termination is checked separately on fake and real providers. Fake tests cover cancel, confirmation, self-kill refusal, missing identity and stale PID reuse. Each native platform test may terminate only a sacrificial child it spawned itself, then confirm the child exits. Never use an unrelated live process, shell, editor or production service as a test target.

---

## 10. Definition of Done and Maintenance Rules

The foundation is complete when the project has an OS-neutral model and traits, a fake-testable app and terminal lifecycle, Phase 0 gates passing on all targets, and the first real Linux vertical slice without any platform branch outside `platform`. The v1 foundation is complete when a new operating-system implementation can be added as domain modules plus a factory, all shared tests run against fakes and each provider contract, and the platform matrix in section 7 matches measured behavior.

Before a phase gate, record three focused reviews: **engineering and contract** (does every change have a justified owner, clear semantics, and complete failure behavior?), **cross-platform** (does shared code stay neutral, do all targets build, and is native behavior verified or honestly classified?), and **user experience** (have the opening, primary flows, degraded states, small/no-color/ASCII screens, SSH latency, and clean exit been exercised?). A green test suite does not waive a failed review. Record blockers; they are fixed or resolved by an explicit contract decision before work moves on.

When adding a feature, first classify it: a pure rule belongs in core; observed data belongs behind a provider; scheduling and selection belong in app; drawing belongs in UI; native interpretation belongs in platform. If a change needs a new capability, a mutation, a persistent process, a new data source with different semantics, or a new trusted command, write the contract and tradeoff into an ADR before implementing it. Keep this file accurate as the durable map; code can change freely behind its contracts, but the map must never describe a different system than the one being built.

### Primary references

- [ratatui initialization, terminal lifetime, and restore guidance](https://docs.rs/ratatui/latest/ratatui/init/index.html)
- [ratatui testing backend](https://docs.rs/ratatui/latest/ratatui/backend/struct.TestBackend.html)
- [crossterm platform/terminal support](https://docs.rs/crate/crossterm/latest)
- [sysinfo supported platforms and refresh model](https://docs.rs/sysinfo/latest/sysinfo/)
- [Microsoft: EnumServicesStatusEx and Service Control Manager](https://learn.microsoft.com/windows/win32/api/winsvc/nf-winsvc-enumservicesstatusexw)
- [Microsoft: Windows Event Log programming reference](https://learn.microsoft.com/windows/win32/wes/windows-event-log)
- [Microsoft: GetExtendedTcpTable](https://learn.microsoft.com/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedtcptable)
- [systemd: journalctl and journal access](https://www.freedesktop.org/software/systemd/man/latest/journalctl.html)
- [systemd: special journal fields](https://www.freedesktop.org/software/systemd/man/latest/systemd.journal-fields.html)
- [NO_COLOR: optional color suppression convention](https://no-color.org/)

---

**End of Plan**

