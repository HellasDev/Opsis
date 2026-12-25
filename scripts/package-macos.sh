#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
binary=${1:-"$root/target/release/opsis"}
output=${2:-"$root/dist/Opsis.app"}
version=${VERSION:-$(awk '/^version = / { gsub(/"/, "", $3); print $3; exit }' "$root/Cargo.toml")}

if [ ! -x "$binary" ]; then
    echo "opsis binary not found or not executable: $binary" >&2
    exit 2
fi

rm -rf "$output"
mkdir -p "$output/Contents/MacOS" "$output/Contents/Resources"
install -m755 "$binary" "$output/Contents/MacOS/opsis"
install -m644 "$root/packaging/macos/AppIcon.icns" "$output/Contents/Resources/AppIcon.icns"
sed "s/@VERSION@/$version/g" "$root/packaging/macos/Info.plist" \
    > "$output/Contents/Info.plist"

echo "Packaged $output (version $version)."
