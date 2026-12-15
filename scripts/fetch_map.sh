#!/bin/sh
# Downloads OpenStreetMap data for Koszalin into assets/koszalin.json.
# Tries several Overpass mirrors and retries with exponential backoff when they are busy.
# The result is one file: the parts a split map from tools/pbf2json has (koszalin-2.json, ...)
# are removed.
cd "$(dirname "$0")/.."
wait=30
for attempt in 1 2 3 4 5 6; do
  for url in https://overpass-api.de/api/interpreter https://maps.mail.ru/osm/tools/overpass/api/interpreter https://overpass.private.coffee/api/interpreter; do
    echo "Attempt $attempt: $url"
    curl -sS -m 900 -A "gta-pomerania-map-fetch/0.1" --data-urlencode "data@scripts/query.overpassql" -o assets/koszalin.json.tmp "$url"
    if head -c 100 assets/koszalin.json.tmp | grep -q '"version"' && tail -c 20 assets/koszalin.json.tmp | grep -q '}'; then
      mv assets/koszalin.json.tmp assets/koszalin.json; rm -f assets/koszalin-[0-9]*.json; echo "OK"; ls -la assets/koszalin.json; exit 0
    fi
    head -c 200 assets/koszalin.json.tmp; echo
  done
  echo "All mirrors busy, retrying in ${wait}s"
  sleep "$wait"
  wait=$((wait * 2))
done
rm -f assets/koszalin.json.tmp; echo "All mirrors failed"; exit 1
