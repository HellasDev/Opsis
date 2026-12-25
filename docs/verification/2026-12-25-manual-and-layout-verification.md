# Manual and non-Latin layout verification

**Date:** 2026-12-25

## Automated layout checks

Unit tests verify that Greek letters do not bypass the layout-independent
controls: Tab and BackTab, arrows, Enter, F1, F5, F6 and Shift+F6, F2–F4,
Ctrl+P, Ctrl+F, and Ctrl+C. These controls remain available when the active
keyboard layout emits non-Latin characters.

Fedora terminal checks cover Unicode, ASCII, ANSI-16, indexed 256, truecolor,
`NO_COLOR`, resize, mouse input, and compact and wide layouts. Native CI runs
kernel-PTY and ConPTY flows on macOS and Windows.

## Linux terminal run

The licensed source was built as a static release on Fedora 45 and run as an
ordinary user over SSH in a `100×30` PTY. Greek key input did not activate
accidental shortcuts. Tab, F1, F6, Ctrl+P, F2, F3, and Esc reached the expected
view, Help, sort, go-to, Network mode, and Logs pause states. ANSI-16 and
indexed-256 sessions each displayed live Overview and exited cleanly with `q`.

The Greek characters were sent as terminal input. This run does not establish
behavior from physical keyboard hardware on the server.

## Local checks

Separate interactive checks passed in local Windows and macOS terminals. These
are manual results and remain separate from the automated CI runs. Legacy Windows
conhost and a physical Greek keyboard on macOS were not part of the recorded
checks.
