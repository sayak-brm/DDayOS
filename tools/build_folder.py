"""Build the DDayOS milestone 1 folder from manifest.lock. Writes only to the folder given; never touches a drive.
usage: build_folder.py CACHE_DIR OUT_DIR [--download] [--host HOST_DIR] [--preset lite|standard|full|none]   HOST_DIR/<win-x64|linux-x64|mac-arm64|mac-x64>/ddayos[.exe], built by build-host-*.sh
Every input is checked against its sha256 before use. Any mismatch stops the build."""
import hashlib, io, json, os, re, shutil, sys, tarfile, time, urllib.error, urllib.request, zipfile
from concurrent.futures import ThreadPoolExecutor
import licence_bundle, make_guides
REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
KEEP = {  # program files taken from each archive; everything else in it is left out
    "kiwix": lambda n: n in ("kiwix-serve", "kiwix-serve.exe") or n.endswith(".dll"),
    "gomp": lambda n: n == "libgomp.so.1",
    "llama": lambda n: n.startswith("LICENSE") or n in ("llama-server", "llama-server.exe", "ggml.dll", "llama.dll", "mtmd.dll", "libomp.dll", "llama-common.dll", "llama-server-impl.dll")
        or (n.startswith(("ggml-", "libggml", "libllama", "libmtmd", "libomp")) and ".exe" not in n and "rpc" not in n and not ("-impl" in n and "server-impl" not in n)
            and n.endswith((".dll", ".dylib", ".so")) or ".so." in n),
}
def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while b := f.read(1 << 22): h.update(b)
    return h.hexdigest()
class Refused(Exception): pass
def download(url, path, size):
    """Resumable. The checksum is compared afterwards, whatever the server sent."""
    part = path + ".part"; os.makedirs(os.path.dirname(path), exist_ok=True)
    for attempt in range(12):
        have = os.path.getsize(part) if os.path.exists(part) else 0
        if have > size: os.remove(part); have = 0
        if have == size: break
        q = urllib.request.Request(url, headers={"User-Agent": "DDayOS-builder", **({"Range": f"bytes={have}-"} if have else {})})
        try:
            with urllib.request.urlopen(q, timeout=60) as r, open(part, "ab" if have and r.status == 206 else "wb") as f:
                while b := r.read(1 << 20): f.write(b)
        except urllib.error.HTTPError as e:
            if e.code in (401, 403, 404, 410): raise Refused(f"the server refuses this download (error {e.code})")
            print(f"  {os.path.basename(path)}: {e}, trying again", flush=True); time.sleep(min(60, 2 ** attempt))
        except OSError as e:
            print(f"  {os.path.basename(path)}: {e}, trying again", flush=True); time.sleep(min(60, 2 ** attempt))
    os.replace(part, path); print(f"  got {os.path.basename(path)}", flush=True)
def place(src, dst):
    """Same disk: a second name for the same file, no extra space. Otherwise a copy."""
    if os.path.exists(dst): os.remove(dst)
    try: os.link(src, dst)
    except OSError: shutil.copyfile(src, dst)
def members(path):
    """name -> bytes, with links resolved: exFAT cannot store links."""
    if path.endswith(".zip"):
        z = zipfile.ZipFile(path); return {os.path.basename(n): z.read(n) for n in z.namelist() if not n.endswith("/")}, {}
    if path.endswith(".deb"):  # an ar archive: take data.tar.* out of it
        b = open(path, "rb").read(); o = 8
        while not b[o:o+8] == b"data.tar": o += 60 + (int(b[o+48:o+58]) + 1) // 2 * 2
        t = tarfile.open(fileobj=io.BytesIO(b[o+60:o+60+int(b[o+48:o+58])]))
    else: t = tarfile.open(path)
    files, links = {}, {}
    for m in t:
        n = os.path.basename(m.name)
        if m.issym(): links[n] = os.path.basename(m.linkname)
        elif m.isfile(): files[n] = t.extractfile(m).read()
    return files, links
def unpack(path, dest, kind):
    files, links = members(path); os.makedirs(dest, exist_ok=True)
    final = lambda n: final(links[n]) if n in links else n
    if links:  # programs ask for libX.so.1 / libX.1.dylib: keep that one name per library, as a real file
        soname = re.compile(r"(.+\.so\.\d+|.+?\.\d+\.dylib)$"); full = re.compile(r"(.+\.so|.+?)\.\d+\.\d+\.\d+(\.dylib)?$")
        for n in list(links):
            if soname.match(n) and not full.match(n): files[n] = files[final(n)]
        for n in list(files):
            if full.match(n): del files[n]
    for n, b in files.items():
        if KEEP[kind](n): open(os.path.join(dest, n), "wb").write(b)
def parts(path, dest, want):
    """Named files, or whole folders (names ending in /), from a tar archive. Every name on the list must be there."""
    left = set(want)
    with tarfile.open(path) as t:
        for m in t:
            k = m.name if m.name in want else next((w for w in want if w.endswith("/") and m.name.startswith(w)), None)
            if not k or not m.isfile(): continue
            rel = want[k] + m.name[len(k):]
            if ".." in rel.split("/") or os.path.isabs(rel): raise SystemExit(f"odd name in {path}: {m.name}")
            left.discard(k); to = os.path.join(dest, *rel.split("/")); os.makedirs(os.path.dirname(to), exist_ok=True); open(to, "wb").write(t.extractfile(m).read())
    if left: raise SystemExit(f"{path} lacks {sorted(left)}")
def main():
    cache, out = sys.argv[1:3]; lock = json.load(open(os.path.join(REPO, "manifest.lock"), encoding="utf8"))
    want = sys.argv[sys.argv.index("--preset") + 1] if "--preset" in sys.argv else "standard"   # none: only programs and pages, for the wizard's base pack
    chosen = {"none": []} | {p["id"]: p["items"] for p in json.load(open(os.path.join(REPO, "presets.json"), encoding="utf8"))["presets"]}
    lock["items"] = [i for i in lock["items"] if i["kind"] not in ("zim", "model", "file") or i["id"] in chosen[want]]
    def fetch(i):
        p = os.path.join(cache, i["cache"])
        if i["kind"] == "zim" and not os.path.exists(p): p = os.path.join(out, i["dest"])   # already moved into place
        if not os.path.exists(p):
            if "--download" not in sys.argv: raise SystemExit(f"missing: {p}")
            try: download(i["url"], p, i["size"])
            except Refused as e:
                how = f"{i['id']}: {e}.\n  Open {i['url']} in a browser and save it as {p}"
                if not i.get("optional"): raise SystemExit(how + "\n  Then run this again.")
                print(how + "\n  It is optional: going on without it. Run this again later to add it.", flush=True); return None
        if os.path.getsize(p) != i["size"] or sha(p) != i["sha256"]: raise SystemExit(f"checksum mismatch: {p}")
        return i, p
    with ThreadPoolExecutor(4) as ex: got = [g for g in ex.map(fetch, lock["items"]) if g]
    print(f"{len(got)} files match manifest.lock")
    shutil.copytree(os.path.join(REPO, "stick"), out, dirs_exist_ok=True); os.makedirs(os.path.join(out, "my-files"), exist_ok=True)
    shutil.rmtree(os.path.join(out, "apps", "shared", "clang"), ignore_errors=True)   # left in folders built before widgets replaced the C sandbox
    make_guides.make(out); known_zims = {os.path.basename(i["dest"]) for i in lock["items"] if i["kind"] == "zim"}
    for n in os.listdir(os.path.join(out, "docs", "zim")) if os.path.isdir(os.path.join(out, "docs", "zim")) else []:
        if n.endswith(".zim") and n not in known_zims: raise SystemExit(f"docs/zim/{n} is not part of this preset (left from an older build?). Move it away and run this again.")
    here = {i["id"] for i, _ in got}
    for i in lock["items"]:
        if i["id"] not in here:   # leave its link out of the start page
            for f in ("START-HERE.html", "docs/html/survival/index.html"):
                f = os.path.join(out, f); t = open(f, encoding="utf8").read(); open(f, "w", encoding="utf8", newline="\n").write("".join(l for l in t.splitlines(True) if os.path.basename(i["dest"]) not in l))
    for i, p in got:
        d = os.path.join(out, i["dest"]); os.makedirs(os.path.dirname(d), exist_ok=True)
        if i["kind"] == "parts": parts(p, d, i["files"])
        elif i["kind"] in KEEP: unpack(p, d, i["kind"])
        elif os.path.abspath(p) != os.path.abspath(d) and not (os.path.exists(d) and os.path.samefile(p, d)): place(p, d)
    own = []
    if "--host" in sys.argv:
        h = sys.argv[sys.argv.index("--host") + 1]
        for plat in ("win-x64", "linux-x64", "mac-arm64", "mac-x64"):
            for n in ("ddayos", "ddayos.exe"):
                f = os.path.join(h, plat, n)
                if os.path.exists(f):
                    shutil.copyfile(f, os.path.join(out, "apps", plat, n)); own.append({"id": "ddayos-" + plat, "dest": f"apps/{plat}/{n}", "size": os.path.getsize(f), "sha256": sha(f), "licence": "DDayOS, with the libraries listed in licenses/rust-libraries.txt"})
        print("host programs:", ", ".join(o["dest"] for o in own) or "none")
        have = {o["dest"].split("/")[1] for o in own}; must = [p for p in ("win-x64", "linux-x64") if p not in have]
        if must: raise SystemExit(f"No ddayos program for {' and '.join(must)} in {h}. Run: python build.py host")
        for plat in ("mac-arm64", "mac-x64"):
            if plat not in have:
                old = os.path.join(out, "apps", plat, "ddayos")
                if os.path.exists(old): os.remove(old)   # left over from an older build, not listed any more
                print(f"NOTE: no ddayos program for {plat}: on such a Mac only the simple version starts. To add it: python build.py host-mac, then folder and image again.")
    m = os.path.join(out, "docs", "maps", "maps.json"); maps = json.load(open(m, encoding="utf8"))["maps"] if os.path.exists(m) else []
    for x in maps:
        if os.path.getsize(os.path.join(out, "docs", "maps", x["file"])) != x["size"]: raise SystemExit(f"The map {x['file']} is not the one in maps.json. Run the maps step again.")
    print("maps:", ", ".join(x["title"] for x in maps) or "none (run: python build.py maps)")
    json.dump({"built_from": "manifest.lock", "items": [{k: i[k] for k in ("id", "version", "dest", "url", "size", "sha256", "sha256_source", "licence")} for i, _ in got], "maps": maps, "built_here": own},
              open(os.path.join(out, "manifest.json"), "w", encoding="utf8", newline="\n"), indent=1)
    done = licence_bundle.bundle(out); print(f"licences: {len(done[0])} parts in licenses/index.html" + "".join("\n  NOTE: " + n for n in done[3]))
    with open(os.path.join(out, "SHA256SUMS"), "w", encoding="utf8", newline="\n") as f:  # lets the stick copy be checked
        known = {i["dest"]: i["sha256"] for i, _ in got if i["kind"] not in KEEP and i["kind"] != "parts"}; known.update({"docs/maps/" + x["file"]: x["sha256"] for x in maps})
        for r, _, fs in os.walk(out):
            for n in sorted(fs):
                rel = os.path.relpath(os.path.join(r, n), out).replace(os.sep, "/")
                if rel != "SHA256SUMS" and not rel.startswith("my-files/"): f.write(f"{known.get(rel) or sha(os.path.join(r, n))}  {rel}\n")
    size = sum(os.path.getsize(os.path.join(r, f)) for r, _, fs in os.walk(out) for f in fs)
    print(f"folder: {size/2**30:.2f} GiB in {out}")
main()
