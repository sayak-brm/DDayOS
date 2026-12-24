"""make_release.py on a tiny made-up image: does the list of sources name the day of Debian that is in the image? Needs zstd or Docker. No real image is touched."""
import json, os, struct, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__)); TOOL = os.path.join(HERE, "..", "..", "tools", "make_release.py"); MIB = 1 << 20; bad = 0
def image(path, day_files):
    def entry(name, first, last): return b"\x01" * 16 + b"\x02" * 16 + struct.pack("<QQQ", first, last, 0) + name.encode("utf-16-le").ljust(72, b"\0")
    b = bytearray(8 * MIB); b[0:4] = b"boot"; b[34 * 512:34 * 512 + 6] = b"stage2"
    b[1024:1024 + 256] = entry("ddayos-bios", 34, 2047) + entry("ddayos-boot", 2048, 2048 + 4 * 2048 - 1)
    at = MIB + 3 * 512; b[at:at + 512] = f"{'set menu=limine #':<511}\n".encode()
    for k, d in enumerate(day_files): at = 2 * MIB + (5 + k) * 512; t = d.encode(); b[at:at + len(t)] = t
    t = b"text about debian-snapshot=20200101T000000Z\n"; b[3 * MIB:3 * MIB + len(t)] = t   # not at the start of a sector: must not count
    open(path, "wb").write(b)
def live(path, day):
    """What build-live.sh leaves behind, with one package and the boot loaders"""
    os.makedirs(os.path.join(path, "esp", "live"))
    def put(n, t): open(os.path.join(path, n), "w", encoding="utf8", newline="\n").write(t)
    put("packages.status", "Package: busybox\nStatus: install ok installed\nArchitecture: amd64\nSection: utils\nVersion: 1:1.37.0-6+b9\n"); put("copyright.list", "busybox/copyright\n")
    put("lb.log", "".join(f"Setting up {n} ({v}) ...\n" for n, v in (("grub-efi-amd64-unsigned", "2.12-9"), ("grub-efi-amd64-signed", "1+2.12+9"), ("shim-unsigned:amd64", "16.1-2"), ("shim-signed:amd64", "1.51+16.1-2"))))
    if day: put("esp/live/debian-snapshot", day)
    return path
def ok(name, good):
    global bad; print(("PASS " if good else "FAIL ") + name); bad += not good
with tempfile.TemporaryDirectory() as w:
    folder = os.path.join(w, "folder"); os.makedirs(folder); open(os.path.join(folder, "START-HERE.html"), "w").write("x"); img = os.path.join(w, "t.img"); DAY = "debian-snapshot=20261224T143313Z\n"; today = live(os.path.join(w, "live"), DAY)
    def run(out, days, live=today): image(img, days); return subprocess.run([sys.executable, TOOL, img, folder, os.path.join(w, out), "0.0.1", live, "Copies are beside this file."], capture_output=True, text=True)
    r = run("a", ["debian-snapshot=20261224T143313Z\n"]); ok("a dated image becomes a release", r.returncode == 0); print(r.stderr[-300:], end="")
    if r.returncode == 0:
        s = open(os.path.join(w, "a", "SOURCES.md"), encoding="utf8").read()
        ok("sources: packages of that day", "/archive/debian/20261224T143313Z/" in s); ok("sources: security updates of that day", "/archive/debian-security/20261224T143313Z/" in s); ok("no other day", s.count("archive/debian") == 2); ok("sources: where the copies are, and each package", "Copies are beside this file." in s and "busybox 1:1.37.0-6" in s)
        j = json.load(open(os.path.join(w, "a", "release.json"), encoding="utf8")); ok("the menu choice is still found", j["bootmenu_at"] == 3 * 512)
    r = run("b", []); ok("an image without a date is refused", r.returncode != 0 and "which day of Debian" in r.stderr)
    r = run("c", ["debian-snapshot=20261224T143313Z\n", "debian-snapshot=20261201T000000Z\n"]); ok("two dates are refused", r.returncode != 0)
    r = run("d", ["debian-snapshot=20261201T000000Z\n"]); ok("an image and a live folder of different days are refused", r.returncode != 0 and "Make the image again" in r.stderr)
    r = run("e", [DAY], live(os.path.join(w, "old"), "")); ok("a live folder without a date is refused", r.returncode != 0 and "which day of Debian" in r.stderr)
sys.exit(bad != 0)
