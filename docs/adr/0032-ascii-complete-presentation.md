# ADR 0032: Complete ASCII presentation profile

- **Status:** Accepted
- **Date:** 2026-12-25
- **Related:** ADR 0031

## Context

Ratatui's `Plain` border still uses Unicode box-drawing characters. A Fedora run
with `NO_COLOR=1`, `LANG=C`, and no Unicode override converted some markers but
left panel borders as Unicode and emitted middle-dot separators. The ASCII
profile therefore did not cover all application chrome.

## Decision

The ASCII glyph set uses literal `+`, `-`, and `|` borders. Every panel, overlay,
picker, and confirmation receives this set through shared widgets. It does not
rely on the renderer's `Plain` border.

UI-authored punctuation also follows the profile. Titles, banners, statuses,
Inspector headings, go-to and source summaries, filter prompts, and Help use
` | ` in ASCII and ` · ` in Unicode. Fallback ellipses, dashes, sort arrows,
selection markers, progress bars, and scrollbar cells use ASCII equivalents.
The sanitizer maps structural separators in native labels before display.

Notices use the same profile. User or host text containing Greek or other
non-ASCII characters can still degrade to `?` when ASCII is forced; that is an
explicit limit of the selected display profile, not a structural glyph leak.

## Consequences

- ASCII mode covers the whole rendered interface, not only data cells.
- Unicode mode keeps the normal glyphs and separators.
- Rendered-buffer and raw PTY tests can enforce the profile without changing
  domain data.
