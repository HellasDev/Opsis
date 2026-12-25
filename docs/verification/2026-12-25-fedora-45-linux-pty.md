# Fedora Linux 45 native and PTY verification

**Date:** 2026-12-25

## Environment

- Fedora Linux 45 x86_64, kernel `7.3.10-300.fc45.x86_64`, host `server`
- Ordinary user `hellasdev`
- systemd System and current-user managers; current-user journal readable
- Rust 1.101.0, `x86_64-unknown-linux-musl` toolchain in an isolated user directory
- `120×36` real Linux PTY

The minimal host had no C linker, so the test used the self-contained musl
target. The copied project excluded `.git` and `target`. No system packages were
installed.

## Native tests

`cargo test --workspace --all-targets` passed 76 tests: 43 library, 28 rendered
application/UI, 1 fake collector runtime, and 4 native provider tests. Native
coverage included real `/proc/net`, merged systemd System and User services,
System and current-user journal sources, system data, and process sampling.

Two sacrificial-child tests covered graceful and forceful termination only
against children created by the tests. No production service was changed.

Fixture errors found during the run were corrected: journald byte-array messages
now use valid numeric bytes, and IPv4 and IPv6 procfs fixtures follow their
distinct native table paths. These were test-data errors, not production parser
changes.

## Interactive PTY audit

A Python PTY harness used an incremental terminal model with
`TERM=xterm-256color`. The final run returned `REMOTE_EXIT=0`, `PTY_SMOKE_OK`, and
`QUIT_STATUS=0` after checking:

1. Overview showed live Fedora identity, CPU, memory, activity, and Attention.
2. Complete Help included navigation, modal, view, and mouse bindings.
3. Processes showed live rows and columns.
4. Enter opened a live Process Inspector and contextual actions.
5. Graceful termination opened the SIGTERM confirmation, which the audit cancelled.
6. Forceful termination opened the PID and name confirmation, also cancelled.
7. Network opened on Interfaces and cycled through Listening/bound and All.
8. Services showed merged System and User manager rows.
9. Filtering selected the real `immich-ml.service` user unit.
10. Enter opened its live Service Inspector with User scope and actions.
11. Related logs selected the exact `User unit · immich-ml.service` source.
12. The first page loaded immediately after the ADR 0030 fix.
13. The page retained 200 native current-user journal entries.
14. Enter opened the structured Log Inspector and investigation actions.
15. The source picker included the selected unit and wrapped labels with a scrollbar.
16. Storage showed real capacity-bearing mounts, types, totals, and usage.
17. A real SGR click activated the Logs tab.
18. Another click selected a different visible Processes row.
19. Overview remained live after the flow.
20. `q` exited with status 0.

Destructive actions stayed behind confirmation and were cancelled.

The audit found two UI issues. The first log page inherited a ten-second source
discovery cooldown; ADR 0030 fixed it, changing the first entries from a
10.1-second sample to the first 0.5-second sample. A one-cell Help clip at 120
columns was fixed and covered by a rendered-buffer test.
