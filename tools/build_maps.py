"""Fetch offline maps for DDayOS: the whole world at low detail, and any regions in full detail.
usage: build_maps.py MAPS_DIR [--region NAME]... [--world-zoom 8] [--zoom 14] [--date YYYYMMDD] [--list] [--sizes]
  NAME is a country from tools/regions.json (see --list), or  Title=west,south,east,north  for any box.
Map data: OpenStreetMap (ODbL) in the Protomaps basemap layout. Protomaps keeps only its newest daily builds, so a build cannot be
pinned for ever: the date and the sha256 of every file made here are written to maps.json instead, and each file is verified."""
import argparse, concurrent.futures, datetime, hashlib, json, os, re, sys, urllib.error, urllib.request
import pmtiles
HERE = os.path.dirname(os.path.abspath(__file__)); REGIONS = json.load(open(os.path.join(HERE, "regions.json"), encoding="utf8"))
def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while b := f.read(1 << 22): h.update(b)
    return h.hexdigest()
def newest():
    today = datetime.datetime.now(datetime.timezone.utc).date()
    for back in range(10):
        d = (today - datetime.timedelta(back)).strftime("%Y%m%d")
        try: urllib.request.urlopen(urllib.request.Request(f"https://build.protomaps.com/{d}.pmtiles", headers={"User-Agent": "DDayOS-builder", "Range": "bytes=0-6"}), timeout=30).read(); return d
        except urllib.error.HTTPError: pass
    sys.exit("No recent Protomaps build was found. Give one with --date.")
def boxes(cells):
    """Runs of half-degree cells, joined downwards where they line up: [west, south, east, north]."""
    out, live = [], {}
    for y in sorted(map(int, cells)):
        v = cells[str(y)]; now = {}
        for a, b in zip(v[::2], v[1::2]):
            r = live.get((a, b))
            if r and r[3] == y / 2: r[3] = y / 2 + .5
            else: r = [a / 2, y / 2, b / 2 + .5, y / 2 + .5]; out.append(r)
            now[(a, b)] = r
        live = now
    return out
def region(name):
    if "=" in name:
        t, b = name.split("=", 1); b = [float(x) for x in b.split(",")]
        if len(b) != 4 or not (-180 <= b[0] < b[2] <= 180 and -85 <= b[1] < b[3] <= 85): sys.exit(f"This is not west,south,east,north: {name}")
        return re.sub(r"[^a-z0-9]+", "-", t.lower()).strip("-") or "region", t, [b]
    r = REGIONS.get(name.lower())
    if not r: sys.exit(f"Unknown region {name}. See --list.")
    return name.lower(), r["name"], boxes(r["cells"])
def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter); p.add_argument("maps")
    p.add_argument("--region", action="append", default=[]); p.add_argument("--world-zoom", type=int, default=8); p.add_argument("--zoom", type=int, default=14); p.add_argument("--date"); p.add_argument("--list", action="store_true"); p.add_argument("--sizes", action="store_true")
    a = p.parse_args(); os.makedirs(a.maps, exist_ok=True)
    if a.list: return print("\n".join(f"{k:36} {v['name']:36} {v.get('mb', '?')} MB" for k, v in REGIONS.items()))
    date = a.date or newest(); src = f"https://build.protomaps.com/{date}.pmtiles"; low = a.world_zoom + 1
    if a.sizes:   # fill in the "mb" estimates of regions.json
        def one(k): _, _, rows = pmtiles.plan(pmtiles.Remote(src), boxes(REGIONS[k]["cells"]), low, a.zoom, 4); REGIONS[k]["mb"] = max(1, round(pmtiles.size_of(rows) / 1e6)); print(k, REGIONS[k]["mb"], flush=True)
        with concurrent.futures.ThreadPoolExecutor(4) as ex: list(ex.map(one, [k for k in REGIONS if "mb" not in REGIONS[k]]))
        return json.dump(REGIONS, open(os.path.join(HERE, "regions.json"), "w", encoding="utf8", newline="\n"), separators=(",", ":"), ensure_ascii=False)
    meta = os.path.join(a.maps, "maps.json"); old = json.load(open(meta, encoding="utf8")) if os.path.exists(meta) else {"maps": []}; made = []
    jobs = [("world", "World", None, 0, a.world_zoom)] + [(*region(r), low, a.zoom) for r in a.region]
    if len({j[0] for j in jobs}) != len(jobs): sys.exit("Two regions have the same name.")
    for id, title, bs, z0, z1 in jobs:
        f = os.path.join(a.maps, id + ".pmtiles"); same = next((m for m in old["maps"] if m["id"] == id and m["boxes"] == bs and [m["minzoom"], m["maxzoom"]] == [z0, z1] and (not a.date or m["date"] == a.date)), None)
        if same and os.path.exists(f) and sha(f) == same["sha256"]: print(f"{title}: already here, from {same['date']}"); made.append(same); continue
        print(f"{title}: fetching zoom {z0} to {z1} from the {date} build", flush=True)
        pmtiles.extract(src, f + ".part", bs, z0, z1); os.replace(f + ".part", f)
        made.append({"id": id, "title": title, "file": id + ".pmtiles", "boxes": bs, "minzoom": z0, "maxzoom": z1, "date": date, "source": src, "size": os.path.getsize(f), "sha256": sha(f), "licence": "ODbL 1.0, © OpenStreetMap contributors"})
        print(f"{title}: {os.path.getsize(f)/2**20:.0f} MiB, verified", flush=True)
    keep = {m["file"] for m in made}
    for n in os.listdir(a.maps):
        if n.endswith(".pmtiles") and n not in keep: print(f"NOTE: {n} is not part of this selection and is left out of maps.json. Delete it to save space.")
    json.dump({"maps": made}, open(meta, "w", encoding="utf8", newline="\n"), indent=1, ensure_ascii=False)
if __name__ == "__main__": main()
