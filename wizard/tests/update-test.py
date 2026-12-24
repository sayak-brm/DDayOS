"""A small release, a stick image made from it, and the update of that stick, all with the real program ddayos-stick and ordinary files.
usage: update-test.py DDAYOS-STICK WORK_FOLDER      needs python3, minisign and the zstd program. Touches no drive."""
import hashlib, io, json, os, shutil, struct, subprocess, sys, tarfile, time
exe, work = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]); MIB = 1 << 20; SIZE = 120 * MIB; bad = 0
sha = lambda b: hashlib.sha256(b).hexdigest(); shutil.rmtree(work, ignore_errors=True); os.makedirs(work); os.chdir(work)
def ok(what, right):
    global bad; print("PASS" if right else "FAIL", what, flush=True); bad += not right
def run(*a, say=""): r = subprocess.run([exe, *a], input=say, capture_output=True, text=True, encoding="utf8"); return r.returncode, r.stdout + r.stderr
subprocess.run(["minisign", "-G", "-W", "-f", "-p", "test.pub", "-s", "test.key"], check=True, capture_output=True)
def release(name, serial, version, programs, items, seed):
    d = os.path.join(work, name); os.makedirs(d); t = io.BytesIO(); setting = lambda m: f"{'set menu=' + m + ' #':<511}\n".encode()
    with tarfile.open(fileobj=t, mode="w", format=tarfile.USTAR_FORMAT) as f:
        for n, b in [("limine-stage2.bin", b"two" * 512)] + programs: i = tarfile.TarInfo(n); i.size = len(b); f.addfile(i, io.BytesIO(b))
    boot = bytearray(hashlib.shake_256(seed).digest(9 * MIB)); at = 5 * MIB + 1024; boot[at:at + 512] = setting("grub")
    def blob(n, raw): z = subprocess.run(["zstd", "-q", "-c"], input=raw, capture_output=True, check=True).stdout; open(os.path.join(d, n), "wb").write(z); return {"parts": [{"name": n, "size": len(z), "sha256": sha(z)}], "raw_size": len(raw), "raw_sha256": sha(raw)}
    json.dump({"format": 1, "serial": serial, "made": time.strftime("%Y-%m-%d"), "version": version, "boot": blob("boot.zst", bytes(boot)), "boot_mib": 12, "bootmenu_at": at, "limine": {"mbr": "aa" * 440, "stage2": "limine-stage2.bin", "stage2_at": 17408}, "pack": blob("pack.zst", t.getvalue()), "groups": [], "items": items,
        "presets": [{"id": "standard", "title": "s", "note": "", "stick_gb": 1, "saved_mib": 8, "zoom": 10, "items": [i["id"] for i in items]}], "regions": {}, "maps": "", "world_mb": 0}, open(os.path.join(d, "release.json"), "w"))
    subprocess.run(["minisign", "-S", "-m", os.path.join(d, "release.json"), "-s", "test.key"], check=True, capture_output=True, input=b"\n"); return d
def copy_out(image, to):
    """All files of the exFAT partition the wizard wrote. Each lies in one piece."""
    f = open(image, "rb"); f.seek(1024); e = f.read(128); base = struct.unpack("<Q", e[32:40])[0] * 512; f.seek(base); b = f.read(512); heap, root, spc = struct.unpack("<I", b[88:92])[0], struct.unpack("<I", b[96:100])[0], 1 << b[109]; cl = spc * 512
    def at(c, n): f.seek(base + heap * 512 + (c - 2) * cl); return f.read(n)
    def folder(raw, path):
        os.makedirs(path, exist_ok=True); i = 0
        while i < len(raw) and raw[i]:
            if raw[i] != 0x85: i += 32; continue
            n = raw[i + 1]; s = raw[i + 32:i + 64]; name = b"".join(raw[i + 64 + 32 * k + 2:i + 96 + 32 * k] for k in range(n - 1)).decode("utf-16-le")[:s[3]]; c, size = struct.unpack("<IQ", s[20:32]); p = os.path.join(path, name)
            if raw[i + 4] & 0x10: folder(at(c, size), p)
            else: open(p, "wb").write(at(c, size) if size else b"")
            i += 32 * (n + 1)
    folder(at(root, cl), to)
page = b'<a href="docs/html/one.pdf">\n<a href="docs/html/two.pdf">\n'
a = release("r1", 1, "0.1.0", [("START-HERE.html", page), ("apps/x/prog", b"old"), ("apps/x/gone", b"gone")], [], b"1"); b = release("r2", 2, "0.2.0", [("START-HERE.html", page), ("apps/x/prog", b"new"), ("apps/y/more", b"more")], [], b"2")
key = ["--key", "test.pub", "--cache", "cache", "--settings", "settings"]; c, o = run("make", "--image", "stick.img", "--size", str(SIZE), "--base", a, *key, "--no-world", "--menu", "limine"); ok("a stick is made", c == 0); print(o if c else "", end="")
copy_out("stick.img", "stick"); os.makedirs("stick/my-files", exist_ok=True); open("stick/my-files/letter", "w").write("dear"); raw = open("stick.img", "rb").read(); f = ["--folder", "stick"]
c, o = run("look", *f); ok("look", c == 0 and "DDayOS 0.1.0" in o and "boot menu limine" in o)
c, o = run("check", *f, "--image", "stick.img", "--base", a, *key); ok("a new stick is right, with its boot partition", c == 0 and "Boot partition: good" in o); print(o if c else "", end="")
c, o = run("update", *f, "--image", "stick.img", "--base", b, *key, "--dry-run"); ok("a dry run changes nothing", c == 0 and "nothing was changed" in o and open("stick.img", "rb").read() == raw and open("stick/apps/x/prog").read() == "old")
c, o = run("update", *f, "--image", "stick.img", "--base", b, *key, say="no\n"); ok("it asks first", c == 1 and "Nothing was changed" in o and not os.path.exists("stick/ddayos-update"))
c, o = run("update", *f, "--image", "stick.img", "--base", b, "--cache", "cache", "--settings", "settings", say="yes\n"); ok("a release with another signature is refused", c == 1 and "not signed" in o)
c, o = run("update", *f, "--image", "stick.img", "--base", b, *key, say="yes\n"); ok("update", c == 0 and "Done." in o); print(o if c else "", end="")
new = open("stick.img", "rb").read(); start = SIZE - (1 + 8 + 12) * MIB; ok("nothing outside the boot partition changed", len(new) == SIZE and new[:start] == raw[:start] and new[start + 12 * MIB:] == raw[start + 12 * MIB:] and new[start:start + 9 * MIB] != raw[start:start + 9 * MIB])
ok("the files are the new ones", open("stick/apps/x/prog").read() == "new" and os.path.exists("stick/apps/y/more") and not os.path.exists("stick/apps/x/gone") and open("stick/my-files/letter").read() == "dear" and not os.path.exists("stick/ddayos-update"))
c, o = run("check", *f, "--image", "stick.img", "--base", b, *key); ok("the check is right again", c == 0 and "Boot partition: good" in o); c, o = run("look", *f); ok("it is 0.2.0 now, with its boot menu", "DDayOS 0.2.0" in o and "boot menu limine" in o)
c, o = run("update", *f, "--image", "stick.img", "--base", b, *key); ok("nothing more to do", c == 0 and "up to date" in o); c, o = run("update", *f, "--image", "stick.img", "--base", a, *key); ok("no way back to an older release", c == 1 and "older than one already used on this PC" in o)
c, o = run("update", *f, "--image", "stick.img", "--base", a, *key, "--allow-older"); ok("a stick does not go back even with --allow-older", c == 1 and "from release number 2, which is newer" in o)
c, o = run("update", *f, "--image", "stick.img", "--base", a, *key[:4], "--settings", "other"); ok("nor on a PC that has not seen the newer one", c == 1 and "from release number 2, which is newer" in o)
c, o = run("make", "--image", "no.img", "--size", str(SIZE), "--base", a, *key, "--no-world"); ok("a new stick from an older release is refused", c == 1 and "--allow-older" in o and not os.path.exists("no.img"))
c, o = run("make", "--image", "old.img", "--size", str(SIZE), "--base", a, *key, "--no-world", "--allow-older"); ok("on purpose it is possible, and said", c == 0 and "NOTE: This release is older" in o); print(o if c else "", end="")
for n in os.listdir("settings"): open(os.path.join("settings", n), "w").write("x")
c, o = run("update", *f, "--image", "stick.img", "--base", b, *key); ok("a damaged memory is said, and the wizard goes on", c == 0 and "is damaged" in o and "up to date" in o)
open("stick/apps/x/prog", "w").write("bad"); d = bytearray(new); d[start + 3 * MIB] ^= 1; open("stick.img", "wb").write(d); c, o = run("check", *f, "--image", "stick.img", "--base", b, *key); ok("damage is found", c == 1 and "DAMAGED: apps/x/prog" in o and "Boot partition: damaged" in o)
c, o = run("update", *f, "--image", "stick.img", "--base", b, *key, "--repair", say="yes\n"); ok("repair writes the damaged program again, and says so before", c == 0 and "replaces 1 file" in o and "damaged or changed, and replaced now: apps/x/prog" in o.split("Type  yes")[0] and open("stick.img", "rb").read() == new and open("stick/apps/x/prog").read() == "new"); print(o if c else "", end="")
print("ALL RIGHT" if not bad else f"{bad} WRONG"); sys.exit(bad > 0)
