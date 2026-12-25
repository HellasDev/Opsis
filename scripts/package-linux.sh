#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
binary=${1:-"$root/target/release/opsis"}
output=${2:-"$root/dist"}
target=${TARGET:-x86_64-unknown-linux-gnu}
version=${VERSION:-$(awk '/^version = / { gsub(/"/, "", $3); print $3; exit }' "$root/Cargo.toml")}

if [ ! -x "$binary" ]; then
    echo "opsis binary not found or not executable: $binary" >&2
    exit 2
fi

name="opsis-v$version-$target"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT HUP INT TERM
mkdir -p "$stage/scripts" "$stage/packaging"
install -m755 "$binary" "$stage/opsis"
install -m755 "$root/scripts/install-linux.sh" "$stage/scripts/install-linux.sh"
cp -R "$root/packaging/linux" "$stage/packaging/linux"
install -m644 "$root/README.md" "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$stage/"

mkdir -p "$output"
archive="$output/$name.tar.gz"
tar -C "$stage" -czf "$archive" .
echo "Packaged $archive"
