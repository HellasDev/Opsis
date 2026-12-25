#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
if [ "$#" -ge 1 ]; then
    binary=$1
elif [ -x "$root/opsis" ]; then
    binary="$root/opsis"
else
    binary="$root/target/release/opsis"
fi
prefix=${PREFIX:-"$HOME/.local"}
bindir=${BINDIR:-"$prefix/bin"}
datadir=${DATADIR:-"$prefix/share"}
app_id=io.github.hellasdev.opsis

if [ ! -x "$binary" ]; then
    echo "opsis binary not found or not executable: $binary" >&2
    exit 2
fi

install -Dm755 "$binary" "$bindir/opsis"
install -Dm644 "$root/packaging/linux/$app_id.desktop" \
    "$datadir/applications/$app_id.desktop"

for size in 16 24 32 48 64 128 256 512; do
    install -Dm644 \
        "$root/packaging/linux/icons/hicolor/${size}x${size}/apps/$app_id.png" \
        "$datadir/icons/hicolor/${size}x${size}/apps/$app_id.png"
done

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$datadir/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "$datadir/icons/hicolor" || true
fi

echo "Installed Opsis to $bindir/opsis and registered its desktop launcher entry."
