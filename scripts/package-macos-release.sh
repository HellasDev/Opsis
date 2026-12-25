#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
binary=${1:-"$root/target/release/opsis"}
output=${2:-"$root/dist"}
version=${VERSION:-$(awk '/^version = / { gsub(/"/, "", $3); print $3; exit }' "$root/Cargo.toml")}
target=${TARGET:-$(rustc -vV | awk '/^host: / { print $2 }')}

mkdir -p "$output"
app="$output/Opsis.app"
archive="$output/opsis-v$version-$target.zip"

sh "$root/scripts/package-macos.sh" "$binary" "$app"
rm -f "$archive"
ditto -c -k --keepParent "$app" "$archive"
echo "Packaged $app"
echo "Packaged $archive"
