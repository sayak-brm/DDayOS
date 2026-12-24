"""Turn a build into the files of a GitHub release for the wizard. Publishes nothing and signs nothing.
usage: make_release.py IMAGE FOLDER OUT_DIR VERSION LIVE_DIR [SOURCES_IN]
  IMAGE   an image made with:  build.py image --stick lite --preset none --menu limine --name release
  LIVE_DIR  the folder of the live step: which Debian packages are inside, and from which sources
  SOURCES_IN  one sentence for SOURCES.md: where copies of the source files are
  FOLDER  the folder that went into it (--preset none: programs and pages, without documents, models and maps)
Afterwards sign the list on the computer that holds the key:  minisign -Sm OUT_DIR/release.json"""
import datetime, hashlib, io, json, os, re, shutil, struct, subprocess, sys, tarfile
import licence_bundle
REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."); MIB = 1 << 20
MOST = 1_900_000_000   # GitHub takes less than 2 GiB for one file
def zstd(src, dst, level):
    if shutil.which("zstd"): subprocess.run(["zstd", "-q", "-f", "-T0", f"-{level}", src, "-o", dst], check=True)
    else: d = os.path.dirname(os.path.abspath(src)); subprocess.run(["docker", "run", "--rm", "-v", f"{d}:/w", "debian:13", "sh", "-c", f"apt-get update -qq; apt-get install -y -qq zstd >/dev/null 2>&1; zstd -q -f -T0 -{level} /w/{os.path.basename(src)} -o /w/{os.path.basename(dst)}"], check=True)
def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while b := f.read(1 << 22): h.update(b)
    return h.hexdigest()
def blob(raw, name, out, level):
    size, digest = os.path.getsize(raw), sha(raw); z = os.path.join(out, name + ".zst"); zstd(raw, z, level); os.remove(raw); parts = []
    if os.path.getsize(z) <= MOST: parts = [z]
    else:
        with open(z, "rb") as f:
            while True:
                p = f"{z}.{len(parts) + 1}"; n = 0
                with open(p, "wb") as o:
                    while n < MOST and (b := f.read(min(1 << 24, MOST - n))): o.write(b); n += len(b)
                if not n: os.remove(p); break
                parts.append(p)
        os.remove(z)
    return {"parts": [{"name": os.path.basename(p), "size": os.path.getsize(p), "sha256": sha(p)} for p in parts], "raw_size": size, "raw_sha256": digest}
def main():
    if len(sys.argv) not in (6, 7): sys.exit(__doc__)
    image, folder, out, version, live = sys.argv[1:6]; os.makedirs(out, exist_ok=True)
    if os.listdir(out): sys.exit(f"{out} is not empty.")
    try: built = open(os.path.join(live, "esp", "live", "debian-snapshot"), encoding="ascii").read().strip().rpartition("=")[2]
    except OSError: sys.exit("The live system does not say from which day of Debian it was built. Make it again: build.py live, then build.py image.")
    where = f"The live system was built from Debian 13 as it was at {built}: {licence_bundle.SNAPSHOT}/archive/debian/{built}/ and, for security updates, {licence_bundle.SNAPSHOT}/archive/debian-security/{built}/"
    licence_bundle.bundle(folder, "base-pack", live, sources_in="\n\n".join(filter(None, [sys.argv[6] if len(sys.argv) > 6 else "", where])))   # stops when a part may not be published
    shutil.copyfile(os.path.join(folder, "licenses", "SOURCES.md"), os.path.join(out, "SOURCES.md"))
    with open(image, "rb") as f:
        mbr = f.read(440); f.seek(1024); table = f.read(128 * 128); part = {}
        for i in range(0, len(table), 128):
            e = table[i:i + 128]
            if any(e[:16]): part[e[56:128].decode("utf-16-le").rstrip("\0")] = (struct.unpack("<Q", e[32:40])[0] * 512, (struct.unpack("<Q", e[40:48])[0] + 1) * 512)
        if not any(mbr): sys.exit("The image was not made with --menu limine.")
        a, z = part["ddayos-bios"]; f.seek(a); stage2 = f.read(z - a).rstrip(b"\0"); stage2 += b"\0" * (-len(stage2) % 512)
        # the boot partition up to its last used MiB; the rest is empty and need not be written
        a, z = part["ddayos-boot"]; f.seek(a); raw = os.path.join(out, "ddayos-boot.img"); last = n = 0; menu = None; days = set()
        with open(raw, "wb") as o:
            for k in range((z - a) // MIB):
                b = f.read(MIB)
                if any(b): last = k + 1
                if b"debian-snapshot=" in b: days |= {m[1].decode() for s in range(0, MIB, 512) if (m := re.match(rb"debian-snapshot=(\d{8}T\d{6}Z)\n", b[s:s + 40]))}   # live/debian-snapshot, from build-live.sh
                for s in range(0, MIB, 512) if b"set menu=limine #" in b else ():
                    if b[s:s + 17] == b"set menu=limine #": menu = k * MIB + s if menu is None else sys.exit("The menu choice is there twice."); b = b[:s] + f"{'set menu=grub #':<511}\n".encode() + b[s + 512:]
                o.write(b)
            o.truncate(last * MIB)
        if menu is None: sys.exit("The menu choice was not found.")
        if len(days) != 1: sys.exit("The image does not say from which day of Debian it was built. Make it again: build.py live, then build.py image.")
        if days != {built}: sys.exit(f"The image is from Debian of {days.pop()}, the live folder from {built}. Make the image again: build.py image.")   # the source offer must fit what is in the image
        boot_mib = (z - a) // MIB
    boot = blob(raw, "ddayos-boot.img", out, 3)
    raw = os.path.join(out, "ddayos-programs.tar")
    with tarfile.open(raw, "w", format=tarfile.USTAR_FORMAT) as t:
        def add(name, size, data): i = tarfile.TarInfo(name); i.size = size; i.mode = 0o644; t.addfile(i, data)
        add("limine-stage2.bin", len(stage2), io.BytesIO(stage2))
        for r, ds, fs in os.walk(folder):
            ds.sort()
            for n in sorted(fs):
                p = os.path.join(r, n); rel = os.path.relpath(p, folder).replace(os.sep, "/")
                if rel in ("SHA256SUMS", "manifest.json") or rel.startswith(("my-files/", "docs/maps/")): continue
                if rel.endswith((".zim", ".gguf")): sys.exit(f"{rel} does not belong into the base pack. Build the folder with --preset none.")
                with open(p, "rb") as f: add(rel, os.path.getsize(p), f)
    pack = blob(raw, "ddayos-programs.tar", out, 19)
    lock = json.load(open(os.path.join(REPO, "manifest.lock"), encoding="utf8"))["items"]; pre = json.load(open(os.path.join(REPO, "presets.json"), encoding="utf8")); items = []
    for i in lock:
        if i["id"] not in pre["titles"]: continue
        items.append({**pre["titles"][i["id"]], **{k: i[k] for k in ("id", "size", "sha256", "url", "dest", "licence", "version")}, "private": not licence_bundle.may_share(i), "optional": bool(i.get("optional"))})
    places = [i["dest"].lower() for i in items]
    if twice := sorted({p for p in places if places.count(p) > 1}): sys.exit(f"Two items have the same place on the stick: {', '.join(twice)}")
    numbers = json.load(open(os.path.join(REPO, "wizard", "release-numbers.json"), encoding="utf8"))
    if numbers["notice"]: # the project signs with another key than at first
        for n in ("keys.json", "keys.json.minisig"): shutil.copyfile(os.path.join(REPO, "wizard", n), os.path.join(out, n))
    json.dump({"format": 1, "serial": numbers["serial"], "made": f"{datetime.datetime.now(datetime.timezone.utc):%Y-%m-%d}", "version": version, "boot": boot, "boot_mib": boot_mib, "bootmenu_at": menu, "limine": {"mbr": mbr.hex(), "stage2": "limine-stage2.bin", "stage2_at": part["ddayos-bios"][0]}, "pack": pack, "groups": pre["groups"], "items": items, "presets": pre["presets"],
        "regions": json.load(open(os.path.join(REPO, "tools", "regions.json"), encoding="utf8")), "maps": "https://build.protomaps.com/{date}.pmtiles", "world_mb": 567}, open(os.path.join(out, "release.json"), "w", encoding="utf8", newline="\n"), ensure_ascii=False, separators=(",", ":"))
    for f in sorted(os.listdir(out)): print(f"{os.path.getsize(os.path.join(out, f)) / 1e6:10.1f} MB  {f}")
main()
