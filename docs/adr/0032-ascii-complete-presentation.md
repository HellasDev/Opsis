# ADR 0032 — ASCII profile covers complete presentation chrome

- **Status:** accepted
- **Date:** 2026-12-25
- **Related:** ADR 0002, ADR 0031

## Context

Ratatui's named Plain border type still uses Unicode single-line box-drawing characters. A Fedora PTY run with `NO_COLOR=1`, `LANG=C`, and no explicit Unicode override exposed that the ASCII profile converted dynamic dashes and selection markers but left panel borders as `┌─│└┘` and some UI-authored separators as `·`. A terminal or font selected for ASCII-safe behavior therefore still received non-ASCII output.

## Decision

The ASCII glyph profile owns a literal ASCII border set: `+` corners, `-` horizontal edges, and `|` vertical edges. Every panel, overlay, picker and confirmation using shared block helpers receives that set through `Glyphs`; it never relies on Ratatui's `BorderType::Plain`.

UI-authored structural punctuation follows the active profile. Titles, stale/partial banners, status text, Inspector titles, go-to/source summaries, filter prompts and Help use ` | ` separators in ASCII mode and ` · ` in Unicode mode. Profile-aware fallback dashes, ellipses, sort arrows, progress bars, selected markers and scrollbar cells retain their existing ASCII values. The presentation sanitiser maps structural middle dot/em dash to ASCII equivalents before rejecting other non-ASCII machine data, so labels assembled from native sources cannot leak those separators either.

Notices rendered in the footer pass through bounded presentation sanitisation with the same ASCII profile. Untrusted Greek or other non-ASCII data may still degrade to `?` when the user forced or selected ASCII; that is explicit lossy presentation, not a structural glyph leak.

## Consequences

- The complete rendered Overview, panels, tabs and shared chrome are pure ASCII under the ASCII profile, not only individual data cells.
- Unicode mode keeps the calm rounded borders and dot separators.
- The invariant is testable from Ratatui's rendered cell buffer and from raw PTY output.
- Platform and domain data remain unchanged; conversion belongs solely to presentation.
