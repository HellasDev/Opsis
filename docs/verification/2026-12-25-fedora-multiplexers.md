# Fedora tmux and Screen verification — 2026-12-25

## Environment

- Fedora Linux 45 x86_64 host `server`
- Rootless Podman 6.2.1
- Temporary `registry.fedoraproject.org/fedora-minimal:latest` container
- Container packages: tmux 3.8 and GNU Screen 5.0.3
- Optimized 2.3 MiB Opsis musl release binary built by the project

The packages were installed only in the disposable test container; no package was installed on the Fedora host. The application is static and copied into the container, so no dynamic loader dependency affected the test.

## tmux

A detached tmux server with `default-terminal=tmux-256color` hosted Opsis at 100×30. `capture-pane` after startup showed the live Overview title, CPU bar, Attention, and primary button bar. Sending `6` produced the Logs frame. Because the minimal container intentionally has no `journalctl`, Logs reported the honest error `journalctl was not found in the trusted system binary paths`. Sending `q` ended the application and the tmux server (`no server running`).

## GNU Screen

A detached Screen session with `term screen-256color` and UTF-8 hosted the same binary. `hardcopy` showed the live Overview at the Screen geometry. Stuffing `6` changed to Logs, again showing the honest missing-journalctl error. Stuffing `q` removed the session; `screen -ls` reported no sockets.

This audit verifies alternate-screen rendering, keyboard delivery, resize-derived layout from the multiplexer PTY, and clean exit through both multiplexers. It does not claim that the empty container has the Fedora host's services or journal; it tests Opsis as the inspected process inside that environment.
