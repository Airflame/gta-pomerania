#!/bin/sh
# Builds assets/koszalin.json from the Geofabrik extract of Zachodniopomorskie instead of the
# Overpass API (use this when the Overpass servers are overloaded).
# The area and the feature selection come from scripts/query.overpassql.
set -e
cd "$(dirname "$0")/.."
dir=target/geofabrik
pbf=$dir/zachodniopomorskie-latest.osm.pbf
url=https://download.geofabrik.de/europe/poland/zachodniopomorskie-latest.osm.pbf
mkdir -p "$dir"

if [ "$1" != "--no-download" ]; then
  echo "Downloading $url"
  curl -sS -f -L -A "gta-pomerania-map-fetch/0.1" -o "$pbf.md5" "$url.md5"
  curl -f -L -A "gta-pomerania-map-fetch/0.1" -o "$pbf" "$url"
  expected=$(cut -d' ' -f1 "$pbf.md5")
  actual=$(md5sum "$pbf" | cut -d' ' -f1)
  if [ "$expected" != "$actual" ]; then
    echo "Checksum mismatch ($actual, expected $expected)"; exit 1
  fi
fi

# The converter's dependencies need dlltool on the GNU Windows toolchain; fall back to MSVC.
manifest=tools/pbf2json/Cargo.toml
if ! cargo build -q --release --manifest-path $manifest 2>/dev/null; then
  cargo +stable-x86_64-pc-windows-msvc build -q --release --manifest-path $manifest
fi
tools/pbf2json/target/release/pbf2json "$pbf" assets/koszalin.json --query scripts/query.overpassql
