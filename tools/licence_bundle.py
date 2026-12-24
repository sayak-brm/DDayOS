"""Write the licence pages of a built DDayOS folder, and check that every part may go where you want to send it.
usage: licence_bundle.py FOLDER [--audience private|base-pack|share] [--live DIR] [--out DIR] [--sources-in TEXT]
       licence_bundle.py FOLDER --live DIR --fetch-sources DIR [--download]

  FOLDER      a folder made by build_folder.py
  --audience  private: for yourself (default). base-pack: what this project publishes. share: a finished stick for someone else.
              With the last two it stops, writes nothing and lists the reasons when a part may not go there.
  --live      the folder of the live step: packages.status, copyright.list and lb.log (see image/build-live.sh)
  --out       where to write (default FOLDER/licenses): index.html, index.json, SOURCES.md and the texts
  --sources-in  where copies of the source files can be found, as one sentence for SOURCES.md
  --fetch-sources  lists the source files that must be offered with the programs, with sizes, and writes the list to DIR/sources.json.
              With --download it also fetches them into DIR and checks them. Asks snapshot.debian.org, so it needs the internet.

The facts about each part are in tools/licences.json, the reasons in docs/LICENCES.md. Not legal advice."""
import argparse, fnmatch, hashlib, html, json, os, re, shutil, sys, time, urllib.error, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SNAPSHOT = "https://snapshot.debian.org"
NOTICE = "DDayOS is not affiliated with Debian. Debian is a registered trademark owned by Software in the Public Interest, Inc."
def load(p):
    with open(p, encoding="utf8") as f: return json.load(f)
def unclear(licence): return licence.startswith("UNKNOWN") or "not reviewed for sharing" in licence

# ---- Debian packages
def paragraphs(text):
    """The control format of Debian: fields, with following lines that start with a space, and an empty line between packages."""
    for block in re.split(r"\n[ \t]*\n+", text.replace("\r\n", "\n").strip()):
        d = {}; k = None
        for line in block.split("\n"):
            if line[:1] in (" ", "\t"):
                if k: d[k] += " " + line.strip()
            elif ":" in line: k, v = line.split(":", 1); d[k] = v.strip()
        if "Package" in d: yield d
def no_rebuild(version): return re.sub(r"\+b\d+$", "", version)   # 1.2-3+b1 is source 1.2-3, only built again
def packages(text):
    """From a dpkg status file, or from a plain list "name<tab>version", which does not say which source a package was built from."""
    out = []
    if re.search(r"^Package:", text, re.M):
        for d in paragraphs(text):
            if not d.get("Status", "install ok installed").endswith(" installed"): continue
            m = re.fullmatch(r"(\S+)(?:\s+\((.+)\))?", d.get("Source") or d["Package"])
            if not m or not d.get("Version"): raise SystemExit(f"The package list is damaged at {d['Package']}.")
            built = re.findall(r"([a-z0-9][a-z0-9+.-]*) \(= ([^)\s]+)\)", d.get("Built-Using", "") + ", " + d.get("Static-Built-Using", ""))
            out.append({"package": d["Package"], "version": d["Version"], "arch": d.get("Architecture", ""), "area": d.get("Section", "").rpartition("/")[0] or "main",
                        "sources": sorted({(m[1], m[2] or no_rebuild(d["Version"])), *built})})
    else:
        for line in text.splitlines():
            if not line.strip(): continue
            f = line.split()
            if len(f) != 2: raise SystemExit(f"The package list is damaged: {line!r}")
            name, _, arch = f[0].partition(":"); out.append({"package": name, "version": f[1], "arch": arch, "area": "", "sources": []})
    return out
def boot_loader(log):
    """GRUB and shim are on the boot partition, not among the installed packages. Their versions are in the log of the live build."""
    v = dict(re.findall(r"^Setting up (shim-signed|shim-unsigned|grub-efi-amd64-signed|grub-efi-amd64-unsigned)(?::\w+)? \((\S+)\)", log, re.M)); src = {}
    if "shim-unsigned" in v:
        src["shim-unsigned"] = ("shim", no_rebuild(v["shim-unsigned"]))
        if "shim-signed" in v: src["shim-signed"] = ("shim-signed", v["shim-signed"].split("+" + v["shim-unsigned"])[0])
    if "grub-efi-amd64-unsigned" in v: src["grub-efi-amd64-unsigned"] = ("grub2", no_rebuild(v["grub-efi-amd64-unsigned"]))
    if "grub-efi-amd64-signed" in v: src["grub-efi-amd64-signed"] = ("grub-efi-amd64-signed", no_rebuild(v["grub-efi-amd64-signed"]))
    return [{"package": p, "version": v[p], "arch": "amd64", "area": "main", "sources": [s], "boot": True} for p, s in sorted(src.items())]
def live_system(d):
    """-> packages, names with a licence text (None: not known), problems"""
    p = next((f for f in (os.path.join(d, n) for n in ("packages.status", "filesystem.packages", "esp/live/filesystem.packages")) if os.path.exists(f)), None)
    if not p: raise SystemExit(f"No package list in {d}. Run: python build.py live")
    def read(f):
        with open(f, encoding="utf8", errors="replace") as h: return h.read()
    pk = packages(read(p)); bad = []
    if not pk: raise SystemExit(f"{p} lists no packages.")
    if not any(x["sources"] for x in pk): bad.append(f"{os.path.basename(p)} has no names of source packages. Run the live step again: it now writes packages.status")
    log = os.path.join(d, "lb.log"); boot = boot_loader(read(log)) if os.path.exists(log) else []
    if len(boot) < 4: bad.append("the versions of GRUB and shim are not known: no complete lb.log beside the package list")
    c = os.path.join(d, "copyright.list"); texts = {l.split("/")[0] for l in read(c).split() if l.endswith("/copyright")} if os.path.exists(c) else None
    for x in pk:
        if x["arch"] not in ("", "all", "amd64"): bad.append(f"Debian package {x['package']}: unexpected architecture {x['arch']}")
        if texts is not None and x["package"] not in texts: bad.append(f"Debian package {x['package']}: no copyright file in the live system")
    if texts is None: bad.append("not known whether every Debian package has its copyright file: no copyright.list beside the package list")
    return pk + boot, bad
def source_list(pk, parts):
    """(name, version) -> what was built from it"""
    out = {}
    for x in pk:
        for s in x["sources"]: out.setdefault(tuple(s), set()).add(x["package"])
    for p in parts:
        for s in p.get("debian_sources", []): out.setdefault(tuple(s), set()).add(p["id"])
    return {k: sorted(out[k]) for k in sorted(out)}

# ---- the folder
def files_of(folder):
    for r, ds, fs in os.walk(folder):
        ds.sort()
        for n in sorted(fs):
            rel = os.path.relpath(os.path.join(r, n), folder).replace(os.sep, "/")
            if rel not in ("SHA256SUMS", "manifest.json") and not rel.startswith(("my-files/", "licenses/")): yield rel
def match(name, patterns): return any(fnmatch.fnmatchcase(name, p) for p in patterns)
def rule_for(rules, id): return next((r for r in rules if match(id, r.get("match", []))), None)
def belongs(item, rule, rel):
    """Is this file of the folder part of that download?"""
    d = item["dest"].rstrip("/")
    if rel == d: return True
    if not rel.startswith(d + "/"): return False
    rest = rel[len(d) + 1:]
    if isinstance(item.get("files"), dict): return any(rest == t or t.endswith("/") and rest.startswith(t) for t in item["files"].values())
    return match(rest, (rule or {}).get("files", []))
def may_share(item):
    """For make_release.py: may this download of manifest.lock be handed on? If not, the wizard says so."""
    r = rule_for(load(os.path.join(REPO, "tools", "licences.json"))["parts"], item["id"]); return bool(r) and r["share"] == "yes" and not unclear(item["licence"])
def collect(folder, lock, facts):
    """-> parts that are there, files nobody knows, problems"""
    rules = facts["parts"]; left = set(files_of(folder)); parts = []; bad = []
    mf = os.path.join(folder, "manifest.json"); made = load(mf) if os.path.exists(mf) else {}
    built = {i["id"]: i for i in made.get("items", [])}
    def add(id, version, source, licence, mine, rule):
        left.difference_update(mine); r = rule or {}
        parts.append({"id": id, "name": r.get("name", id), "version": version, "source": source or r.get("source", ""), "licence": licence if unclear(licence) else r.get("licence", licence) or "UNKNOWN",
            "texts": r.get("texts", []), "attribution": r.get("attribution", ""), "base-pack": r.get("base-pack", "no"), "share": "no" if unclear(licence) or not r else r.get("share", "no"),
            "why": r.get("why", "" if r else "nobody has looked at its licence: add it to tools/licences.json"), "known": bool(r), "files": sorted(mine), **{k: r[k] for k in ("sources", "debian_sources") if k in r}})
    for i in lock:
        rule = rule_for(rules, i["id"]); mine = {f for f in left if belongs(i, rule, f)}
        if not mine: continue
        if i["id"] in built and built[i["id"]].get("sha256") != i["sha256"]: bad.append(f"{i['id']}: the folder holds another version than manifest.lock. Build the folder again")
        add(i["id"], i["version"], i["url"], i["licence"], mine, rule)
    for i in made.get("built_here", []):
        if i["dest"] in left: add(i["id"], i.get("version", ""), "", i["licence"], {i["dest"]}, rule_for(rules, i["id"]))
    for m in made.get("maps", []):
        f = "docs/maps/" + m["file"]
        if f in left: add("map-" + m["id"], str(m.get("date", "")), m.get("source", ""), m["licence"], {f, "docs/maps/maps.json"} & (left | {"docs/maps/maps.json"}), rule_for(rules, "map-" + m["id"]))
    for r in rules:   # files that come with this repository
        mine = {f for f in left if match(f, r.get("paths", []))}
        if mine: add(r["id"], r.get("version", ""), "", r["licence"], mine, r)
    return parts, sorted(left), bad
def check(audience, parts, unknown_files, pk, texts_dir, facts, bad):
    """-> reasons to stop, remarks"""
    stop, note = [], []
    for p in parts:
        for t in p["texts"]:
            if not os.path.isfile(os.path.join(texts_dir, t)) or not os.path.getsize(os.path.join(texts_dir, t)): stop.append(f"{p['id']}: the licence text {t} is missing in stick/licenses")
        if audience == "private":
            if p["share"] != "yes": note.append(f"{p['id']}: for your own use only ({p['why'] or p['licence']})")
            continue
        if p[audience] != "yes": stop.append(f"{p['id']}: " + ("not part of the base pack, the wizard fetches it from its publisher" if audience == "base-pack" and p["share"] == "yes" else p["why"] or p["licence"]))
        elif not p["texts"]: stop.append(f"{p['id']}: no licence text is named for it in tools/licences.json")
    (note if audience == "private" else stop).extend(f"{f}: not in manifest.lock and not known to tools/licences.json" for f in unknown_files)
    (note if audience == "private" else stop).extend(bad)
    if pk:
        for x in pk:
            if x["package"] in facts["debian_not_to_pass_on"]: (note if audience == "private" else stop).append(f"Debian package {x['package']}: {facts['debian_not_to_pass_on'][x['package']]}")
    elif audience == "base-pack": stop.append("no package list of the live system: give --live")
    elif audience == "share": note.append("Only this folder was checked. If the stick also boots, give --live too")
    return stop, note

# ---- the pages
CSS = """:root{color-scheme:light dark}body{font:16px/1.5 system-ui,sans-serif;max-width:70rem;margin:2rem auto;padding:0 1rem}table{border-collapse:collapse;width:100%}
th,td{text-align:left;vertical-align:top;padding:.4rem .6rem;border-bottom:1px solid #8886}td{overflow-wrap:anywhere}.w{overflow-x:auto}small{opacity:.8}"""
def link(url, text=None):
    e = html.escape
    return f'<a href="{e(url, True)}">{e(text or url)}</a>' if url.startswith(("https://", "http://")) else e(text or url)
def rows(parts):
    e = html.escape
    for p in parts:
        texts = ", ".join(f'<a href="{e(urllib.parse.quote(t), True)}">{e(t)}</a>' for t in p["texts"]) or "none"
        yield (f"<tr><td><b>{e(p['name'])}</b><br><small>{e(p['id'])} {e(p['version'])}</small></td><td>{e(p['licence'])}<br><small>Text: {texts}</small></td>"
               f"<td>{e(p['attribution'])}<br><small>{link(p['source'])}</small></td><td>{'yes' if p['share'] == 'yes' else 'no'}<br><small>{e(p['why'])}</small></td></tr>")
def table(parts): return '<div class="w"><table><tr><th>Part<th>Licence<th>Made by, and where it came from<th>May I pass it on?</tr>\n' + "\n".join(rows(parts)) + "\n</table></div>"
def page(parts, offered, pk, src, others):
    e = html.escape; t = ['<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Licences</title>', f"<style>{CSS}</style>",
        "<h1>Licences</h1><p>Every part of this DDayOS folder, with its licence. This is our reading of the publishers' terms, not legal advice.</p>", table(parts)]
    if offered: t += ["<h2>Parts the wizard can add</h2><p>They are not in this pack. The wizard fetches them from their publishers.</p>", table(offered)]
    t += [f"<h2>The Debian system</h2><p>The part that boots is made of packages from <a href=\"https://www.debian.org/\">Debian</a> 13. On the booted system the licence of each is in <code>/usr/share/doc/PACKAGE/copyright</code>.</p><p>{NOTICE}</p>"]
    if pk:
        t.append(f"<details><summary>{len(pk)} packages</summary><div class=\"w\"><table><tr><th>Package<th>Version<th>Built from</tr>" + "".join(
            f"<tr><td>{e(x['package'])}<td>{e(x['version'])}<td>{', '.join(e(a + ' ' + b) for a, b in x['sources'])}</tr>" for x in pk) + "</table></div></details>")
    if src: t.append('<h2>Source code</h2><p>See <a href="SOURCES.md">SOURCES.md</a>.</p>')
    if others: t.append("<h2>All texts here</h2><p>" + ", ".join(f'<a href="{e(urllib.parse.quote(o), True)}">{e(o)}</a>' for o in others) + "</p>")
    return "\n".join(t) + "</html>\n"
def debian_page(name, version): return f"{SNAPSHOT}/package/{urllib.parse.quote(name)}/{urllib.parse.quote(version, safe='')}/"
def sources_md(parts, src, where=""):
    t = ["# Source code", "", "This contains programs under the GNU GPL, LGPL and other free licences. You may have their complete source code, in exactly the versions used here, at no charge.", ""]
    t += [where, ""] if where else []
    t += ["DDayOS itself (MIT licence), with the scripts that put all this together: https://github.com/sayak-brm/DDayOS", "", "## Programs", ""]
    for p in parts:
        if p.get("sources"): t += [f"- **{p['name']}** {p['version']} ({p['licence']}):"] + [f"  - {s['url']}" for s in p["sources"]]
    done = {s for p in parts for s in [p["name"]] if p.get("sources")}
    t += [f"- {' '.join(filter(None, (p['name'], p['version'])))}: {p['source']} ({p['licence']})" for p in parts if p["name"] not in done and p["source"]]
    if src:
        t += ["", "## Debian packages", "", "The packages come unchanged from Debian; our settings are in `image/` of the DDayOS source. Each line is one source package, and what was built from it.", ""]
        t += [f"- [{n} {v}]({debian_page(n, v)}): {', '.join(b)}" for (n, v), b in src.items()]
    return "\n".join(t) + "\n"

# ---- fetching sources
def get(url, attempts=6):
    for k in range(attempts):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "licence-bundle"}), timeout=60) as r: return r.read()
        except urllib.error.HTTPError as x:
            if x.code == 404: return None
            if k == attempts - 1: raise SystemExit(f"{url}: error {x.code}")
        except OSError as x:
            if k == attempts - 1: raise SystemExit(f"{url}: {x}")
        time.sleep(min(30, 2 ** k))
def debian_files(name, version):
    """The files of one source package: name, size, address. The address holds the SHA-1 of the file."""
    b = get(f"{SNAPSHOT}/mr/package/{urllib.parse.quote(name)}/{urllib.parse.quote(version, safe='')}/srcfiles?fileinfo=1")
    if b is None: return []
    d = json.loads(b); return [{"name": os.path.basename(d["fileinfo"][r["hash"]][0]["name"]), "size": d["fileinfo"][r["hash"]][0]["size"], "sha1": r["hash"], "url": f"{SNAPSHOT}/file/{r['hash']}"} for r in d["result"]]
def digest(path, kind):
    h = hashlib.new(kind)
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""): h.update(b)
    return h.hexdigest()
def save(f, path):
    for kind in ("sha1", "sha256"):
        if os.path.exists(path) and f.get(kind) and digest(path, kind) == f[kind]: return
    for k in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(f["url"], headers={"User-Agent": "licence-bundle"}), timeout=60) as r, open(path + ".part", "wb") as o: shutil.copyfileobj(r, o, 1 << 20)
            break
        except OSError as x:
            if k == 5: raise SystemExit(f"{f['url']}: {x}")
            time.sleep(min(30, 2 ** k))
    for kind in ("sha1", "sha256"):
        if f.get(kind) and digest(path + ".part", kind) != f[kind]: raise SystemExit(f"checksum mismatch: {f['url']}")
    os.replace(path + ".part", path)
def check_dsc(folder):
    """The .dsc file of a Debian source names the others with their sha256. The snapshot site may know the same file under another name: put that right."""
    have = {digest(os.path.join(folder, n), "sha256"): n for n in os.listdir(folder)}
    for d in os.listdir(folder):
        if d.endswith(".dsc"):
            with open(os.path.join(folder, d), encoding="utf8", errors="replace") as f: t = f.read()
            m = re.search(r"^Checksums-Sha256:\s*\n((?: .*\n?)+)", t, re.M)
            for want, _, n in (l.split() for l in (m[1].splitlines() if m else [])):
                n = os.path.basename(n)
                if want not in have: raise SystemExit(f"checksum mismatch: {n} in {folder}")
                if have[want] != n: os.replace(os.path.join(folder, have[want]), os.path.join(folder, n))
def fetch_sources(dest, src, parts, download):
    os.makedirs(dest, exist_ok=True); cache = os.path.join(dest, "sources.json"); known = {}
    if os.path.exists(cache): known = {(s["name"], s["version"]): s["files"] for s in load(cache)["debian"] if s["files"]}
    with ThreadPoolExecutor(4) as ex: found = list(ex.map(lambda k: known.get(k) or debian_files(*k), src))
    deb = [{"name": n, "version": v, "for": src[(n, v)], "files": f} for (n, v), f in zip(src, found)]
    other = [{"for": p["id"], **s} for p in parts for s in p.get("sources", [])]; other = list({s["url"]: s for s in other}.values())
    with open(cache, "w", encoding="utf8", newline="\n") as f: json.dump({"debian": deb, "other": other}, f, indent=1)
    for s in deb: print(f"{sum(f['size'] for f in s['files']) / 1e6:9.1f} MB  {s['name']} {s['version']}")
    for s in other: print(f"{s.get('size', 0) / 1e6:9.1f} MB  {s['url']}")
    files = {f["sha1"]: f["size"] for s in deb for f in s["files"]}; missing = [f"{s['name']} {s['version']}" for s in deb if not s["files"]]
    print(f"{len(deb)} Debian source packages with {len(files)} files, {len(other)} other files, {(sum(files.values()) + sum(s.get('size', 0) for s in other)) / 1e9:.2f} GB in all")
    if missing: print("NOT FOUND on snapshot.debian.org: " + ", ".join(missing))
    if download:
        jobs = []
        for s in deb:
            d = os.path.join(dest, "debian", f"{s['name']}_{s['version'].replace(':', '%3a')}"); os.makedirs(d, exist_ok=True); jobs += [(f, os.path.join(d, f["name"])) for f in s["files"]]
        os.makedirs(os.path.join(dest, "other"), exist_ok=True); jobs += [(s, os.path.join(dest, "other", s["name"])) for s in other]
        with ThreadPoolExecutor(4) as ex: list(ex.map(lambda j: save(*j), jobs))
        for d in os.listdir(os.path.join(dest, "debian")) if deb else []: check_dsc(os.path.join(dest, "debian", d))
        print(f"downloaded and checked: {len(jobs)} files in {dest}")
    if missing: raise SystemExit(1)

def bundle(folder, audience="private", live=None, out=None, sources_in="", lock=None, facts=None, texts_dir=None):
    """Writes the pages and returns (parts, packages, sources, remarks). Stops with a list when something is wrong."""
    lock = lock or load(os.path.join(REPO, "manifest.lock"))["items"]; facts = facts or load(os.path.join(REPO, "tools", "licences.json")); texts_dir = texts_dir or os.path.join(REPO, "stick", "licenses")
    pk, bad = live_system(live) if live else ([], []); parts, strangers, more = collect(folder, lock, facts)
    if pk:   # what make-stick.sh puts on the boot partition besides Debian
        for r in facts["parts"]:
            if r.get("boot"): parts.append({"id": r["id"], "name": r["name"], "version": r["version"], "source": r["source"], "licence": r["licence"], "texts": r["texts"], "attribution": r["attribution"], "base-pack": r["base-pack"], "share": r["share"], "why": r.get("why", ""), "known": True, "files": []})
    stop, note = check(audience, parts, strangers, pk, texts_dir, facts, bad + more)
    if stop: raise SystemExit(f"This may not go out as '{audience}' yet. {len(stop)} reasons (see docs/LICENCES.md):\n" + "\n".join("  - " + s for s in stop))
    out = out or os.path.join(folder, "licenses"); os.makedirs(out, exist_ok=True); src = source_list(pk, parts); here = {p["id"] for p in parts}; offered = []
    if audience == "base-pack":
        for i in lock:
            r = rule_for(facts["parts"], i["id"])
            if i["id"] not in here and r: offered.append({"id": i["id"], "name": r.get("name", i["id"]), "version": i["version"], "source": i["url"], "licence": i["licence"] if unclear(i["licence"]) else r["licence"], "texts": r["texts"], "attribution": r.get("attribution", ""), "share": "no" if unclear(i["licence"]) else r["share"], "why": r.get("why", "")})
        offered += [{**{k: r.get(k, "") for k in ("name", "licence", "texts", "attribution", "share", "why")}, "id": "", "version": r["offer"], "source": ""} for r in facts["parts"] if r.get("offer")]
    for t in sorted(os.listdir(texts_dir)):
        a, b = os.path.join(texts_dir, t), os.path.join(out, t)
        if os.path.isfile(a) and not (os.path.exists(b) and os.path.samefile(a, b)): shutil.copyfile(a, b)
    def write(n, t):
        with open(os.path.join(out, n), "w", encoding="utf8", newline="\n") as f: f.write(t)
    others = sorted(t for t in os.listdir(texts_dir) if os.path.isfile(os.path.join(texts_dir, t)))
    write("index.html", page(parts, offered, pk, src or any(p.get("sources") for p in parts), others)); write("SOURCES.md", sources_md(parts, src, sources_in))
    write("index.json", json.dumps({"format": 1, "audience": audience, "parts": parts, "offered": offered, "debian_packages": pk, "debian_sources": [{"name": n, "version": v, "for": b} for (n, v), b in src.items()], "remarks": note, "notice": NOTICE}, ensure_ascii=False, indent=1) + "\n")
    return parts, pk, src, note
def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter); p.add_argument("folder"); p.add_argument("--audience", choices=["private", "base-pack", "share"], default="private")
    p.add_argument("--live"); p.add_argument("--out"); p.add_argument("--sources-in", default=""); p.add_argument("--fetch-sources", metavar="DIR"); p.add_argument("--download", action="store_true"); a = p.parse_args(argv)
    if not os.path.isdir(a.folder): raise SystemExit(f"No such folder: {a.folder}")
    if a.fetch_sources:
        parts, _, _ = collect(a.folder, load(os.path.join(REPO, "manifest.lock"))["items"], load(os.path.join(REPO, "tools", "licences.json"))); pk, bad = live_system(a.live) if a.live else ([], [])
        for b in bad: print("NOTE: " + b, file=sys.stderr)
        return fetch_sources(a.fetch_sources, source_list(pk, parts), parts, a.download)
    parts, pk, src, note = bundle(a.folder, a.audience, a.live, a.out, a.sources_in)
    for n in note: print("NOTE: " + n)
    print(f"licences: {len(parts)} parts, {len(pk)} Debian packages from {len(src)} sources, written for '{a.audience}'")
if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr): getattr(s, "reconfigure", lambda **k: None)(errors="replace")   # a console without all letters must not stop it
    main()
