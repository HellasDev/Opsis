# Fedora tmux and GNU Screen verification

**Date:** 2026-12-25

## Environment

- Fedora Linux 45 host `server`
- Rootless Podman 6.2.1 with temporary `fedora-minimal`
- tmux 3.8, GNU Screen 5.0.3
- Optimized 2.3 MiB static Opsis musl binary

Packages were installed only in the disposable container. The static binary did
not depend on a loader from the host.

## Results

For tmux, a detached server used `default-terminal=tmux-256color` and a `100×30`
window. `capture-pane` showed live Overview with CPU and Attention plus the button
bar. `6` opened Logs. The minimal container has no `journalctl`, so Logs reported
`journalctl was not found in the trusted system binary paths`. `q` closed Opsis
and the tmux server.

For GNU Screen, a detached session used `screen-256color`, UTF-8, and the same
binary. `hardcopy` showed Overview. `6` opened Logs with the same missing-tool
message, and `q` closed the session; `screen -ls` showed no remaining socket.

These runs verify alternate-screen rendering, key delivery, geometry from the
multiplexer PTY, and clean exit in both tools. The container intentionally lacked
the host's services and journal, so it does not measure those data sources.
