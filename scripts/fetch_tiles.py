"""Downloads the OpenStreetMap data for the game in tiles and merges them into assets/koszalin.json.

Use this when the public Overpass servers time out on the single large query in query.overpassql.
It reads the bbox and statements from that file, runs the same query per tile (with the bbox applied
to each statement, so ways crossing tile edges keep their full geometry) and removes duplicates.
Finished tiles are cached in target/osm-tiles, so an interrupted run resumes where it stopped, and a
tile that keeps timing out is split into four smaller tiles.

    python scripts/fetch_tiles.py [tiles_per_side]
"""
import glob
import hashlib
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CACHE = os.path.join(ROOT, "target", "osm-tiles")
MIRRORS = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
    "https://maps.mail.ru/osm/tools/overpass/api/interpreter",
]


def load_query():
    q = open(os.path.join(ROOT, "scripts", "query.overpassql"), encoding="utf-8").read()
    s, w, n, e = map(float, re.search(r"\[bbox:([^\]]+)\]", q).group(1).split(","))
    body = q[q.index("(", q.index(";")) + 1 : q.rindex(");")]
    stmts = [x.strip() for x in body.split(";") if x.strip()]
    return (s, w, n, e), stmts


def fetch(query, label, rounds):
    """Elements for the query, or None if every mirror failed `rounds` times."""
    data = urllib.parse.urlencode({"data": query}).encode()
    wait = 20
    for attempt in range(rounds):
        for url in MIRRORS:
            try:
                req = urllib.request.Request(url, data=data, headers={"User-Agent": "gta-pomerania-map-fetch/0.1"})
                with urllib.request.urlopen(req, timeout=600) as r:
                    raw = r.read()
                doc = json.loads(raw)
                if "remark" in doc and "error" in doc["remark"]:
                    raise RuntimeError(doc["remark"])
                print(f"  {label}: {len(doc['elements'])} elements from {url}", flush=True)
                return doc["elements"]
            except Exception as ex:  # busy, timeout, bad JSON: try the next mirror
                print(f"  {label}: {url} failed: {str(ex)[:120]}", flush=True)
        if attempt + 1 < rounds:
            print(f"  {label}: all mirrors failed, waiting {wait}s", flush=True)
            time.sleep(wait)
            wait = min(wait * 2, 300)
    return None


def tile(stmts, s, w, n, e, label, depth=0):
    """Elements in the bbox, from the cache or the server; splits the tile in four if it keeps failing."""
    bb = f"({s:.5f},{w:.5f},{n:.5f},{e:.5f})"
    q = "[out:json][timeout:600][maxsize:1073741824];\n(\n" + "".join(f"  {st}{bb};\n" for st in stmts) + ");\nout geom;\n"
    path = os.path.join(CACHE, hashlib.sha1(q.encode()).hexdigest()[:16] + ".json")
    if os.path.exists(path):
        print(f"  {label}: cached", flush=True)
        return json.load(open(path, encoding="utf-8"))
    els = fetch(q, label, 2 if depth < 3 else 8)
    if els is None:
        if depth >= 3:
            raise SystemExit(f"giving up on {label}")
        print(f"  {label}: splitting into 4 smaller tiles", flush=True)
        ms, mw = (s + n) / 2, (w + e) / 2
        els = []
        for k, (a, b, c, d) in enumerate([(s, w, ms, mw), (s, mw, ms, e), (ms, w, n, mw), (ms, mw, n, e)]):
            els += tile(stmts, a, b, c, d, f"{label}.{k + 1}", depth + 1)
        return els
    os.makedirs(CACHE, exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(els, f, ensure_ascii=False, separators=(",", ":"))
    return els


def main():
    k = int(sys.argv[1]) if len(sys.argv) > 1 else 3
    (s, w, n, e), stmts = load_query()
    seen, out = set(), []
    for i in range(k):
        for j in range(k):
            ts, tn = s + (n - s) * i / k, s + (n - s) * (i + 1) / k
            tw, te = w + (e - w) * j / k, w + (e - w) * (j + 1) / k
            for el in tile(stmts, ts, tw, tn, te, f"tile {i * k + j + 1}/{k * k}"):
                key = (el["type"], el["id"])
                if key not in seen:
                    seen.add(key)
                    out.append(el)
    tmp = os.path.join(ROOT, "assets", "koszalin.json.tmp")
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump({"version": 0.6, "generator": "fetch_tiles.py", "elements": out}, f, ensure_ascii=False, separators=(",", ":"))
    os.replace(tmp, os.path.join(ROOT, "assets", "koszalin.json"))
    # the result is one file: remove the parts of a map split by tools/pbf2json
    for part in glob.glob(os.path.join(ROOT, "assets", "koszalin-[0-9]*.json")):
        os.remove(part)
    print(f"OK: {len(out)} elements")


if __name__ == "__main__":
    main()
