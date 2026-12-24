#!/usr/bin/env python3
"""Build DDayOS from scratch. Needs Python 3.9+ and Docker (Docker Desktop on Windows and Mac, Docker Engine on Linux).

  python build.py maps       fetch the world map, and each --region in street detail (see tools/regions.json, or --region list)
  python build.py folder     download, check and assemble the DDayOS folder (about 19 GB of downloads)
  python build.py host       build the ddayos program for Windows and Linux, in containers
  python build.py host-mac   optional, not part of "all": the same for macOS. Run it before folder. Never tried on a Mac
  python build.py live       build the bootable Debian system, in a container
  python build.py image      make one image file with all three partitions, sized for --stick
  python build.py check      look into that image without starting it: menus, signatures, package sources. Also done at the start of test
  python build.py test       boot that image in QEMU with Secure Boot (Linux with KVM, or Docker Desktop on WSL2)
  python build.py all        host, maps, folder, live, image, test

Nothing here writes to a USB stick. See tools/ for that: write-image.* and copy-to-stick.*

Options: --work DIR   where everything goes (default ./work, needs about 60 GB free, plus 22 GB inside Docker for the image step)
         --region R   a country such as india, or Name=west,south,east,north. May be given more than once. Default: only the world map
         --stick S    lite (16 GB stick), standard (32 GB, default) or full (64 GB): sets the size of the image and the contents (presets.json).
         --preset P   contents of another size: lite, standard or full
                      A stick holds up to 7.5% less than its label says, so the image takes at most 92.5% of the label
         --name N     name of the image file (default ddayos). An existing image with this name is replaced
         --menu M     boot menu: grub (default) or limine. With Secure Boot on it is GRUB either way. See README before choosing limine
         --cache DIR  downloads (default WORK/cache)      --folder DIR  the DDayOS folder (default WORK/folder)
"""
import argparse, hashlib, os, re, shutil, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))

STICKS = {"lite": 16, "standard": 32, "full": 64}   # GB on the label
def image_bytes(gb): return gb * 10**9 * 925 // 1000 // 2**20 * 2**20

def docker(*args, env=()):
    cmd = ["docker", "run", "--rm"]
    for e in env: cmd += ["-e", e]
    cmd += list(args)
    print("+ " + " ".join(cmd[:6]) + " ...", flush=True)
    r = subprocess.run(cmd).returncode
    if r: sys.exit(f"This step failed (code {r}).")

def mount(path, to, ro=True): return ["-v", f"{os.path.abspath(path)}:{to}" + (":ro" if ro else "")]
def need(gb, path):
    os.makedirs(path, exist_ok=True); free = shutil.disk_usage(path).free / 1e9
    if free < gb: sys.exit(f"Not enough space in {path}: {free:.0f} GB free, {gb} GB needed.")

def verify(path):
    """Read the finished file outside Docker and compare: a shared folder may have lost something on the way."""
    want = open(path + ".sha256").read().split()[0]; h = hashlib.sha256(); print("checking the finished image", flush=True)
    with open(path, "rb") as f:
        while b := f.read(1 << 24): h.update(b)
    if h.hexdigest() != want: os.remove(path + ".sha256"); sys.exit("The image was damaged while it was copied out of Docker. Run the image step again.")
    print("The image is right: " + want)

def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("step", choices=["folder", "host", "host-mac", "maps", "live", "image", "check", "test", "all"]); p.add_argument("boot_steps", nargs="*", help="for test: normal tools save again clean cpu large, and look for pictures of the desktop")
    p.add_argument("--work", default=os.path.join(HERE, "work")); p.add_argument("--cache"); p.add_argument("--folder")
    p.add_argument("--region", action="append", default=[]); p.add_argument("--map-date"); p.add_argument("--stick", choices=STICKS, default="standard"); p.add_argument("--preset", choices=["lite", "standard", "full", "none"]); p.add_argument("--name", default="ddayos"); p.add_argument("--menu", choices=["grub", "limine"], default="grub")
    a = p.parse_args(); W = os.path.abspath(a.work); cache = os.path.abspath(a.cache or os.path.join(W, "cache")); folder = os.path.abspath(a.folder or os.path.join(W, "folder"))
    host, live, image = (os.path.join(W, d) for d in ("host", "live", "image")); do = lambda s: a.step in (s, "all")
    for d in (W, host, live, image): os.makedirs(d, exist_ok=True)
    if not re.fullmatch(r"[A-Za-z0-9][\w.-]*", a.name): sys.exit("--name: letters, digits, dots and dashes only.")
    if a.step not in ("folder", "maps") and shutil.which("docker") is None: sys.exit("Docker was not found. Install Docker Desktop or Docker Engine first.")
    if do("host"):
        docker("-v", "ddayos-cargo:/t", *mount(os.path.join(HERE, "host"), "/src"), *mount(host, "/out", False), *mount(os.path.join(HERE, "tools"), "/tools"), "rust:1-bookworm", "sh", "/tools/build-host.sh")
    if a.step == "host-mac":
        docker("-v", "ddayos-cargo:/t", *mount(os.path.join(HERE, "host"), "/src"), *mount(host, "/out", False), *mount(os.path.join(HERE, "tools"), "/tools"), "rust:1-bookworm", "bash", "/tools/build-host-mac.sh")
    if do("maps"):
        t = [sys.executable, os.path.join(HERE, "tools", "build_maps.py"), os.path.join(folder, "docs", "maps")]
        r = subprocess.run(t + (["--list"] if a.region == ["list"] else [x for g in a.region for x in ("--region", g)] + (["--date", a.map_date] if a.map_date else []))).returncode
        if r or a.region == ["list"]: sys.exit(r)
    if do("folder"):
        if not os.path.exists(os.path.join(folder, "manifest.json")): need(42, W)
        r = subprocess.run([sys.executable, os.path.join(HERE, "tools", "build_folder.py"), cache, folder, "--download", "--host", host, "--preset", a.preset or a.stick]).returncode
        if r: sys.exit(r)
    if do("live"):
        need(3, live); docker("--privileged", *mount(os.path.join(HERE, "image"), "/src"), *mount(live, "/out", False), "debian:13", "bash", "/src/build-live.sh")
    if do("image"):
        if not os.path.exists(os.path.join(live, "esp", "live", "filesystem.squashfs")): sys.exit("Run the live step first.")
        if not os.path.exists(os.path.join(folder, "SHA256SUMS")): sys.exit("Run the folder step first.")
        size = image_bytes(STICKS[a.stick]); out = os.path.join(image, a.name + ".img")
        if not os.path.exists(out): need(size // 10**9 + 1, image)
        docker("--privileged", *mount(image, "/w", False), *mount(os.path.join(live, "esp"), "/esp"), *mount(folder, "/data"), *mount(os.path.join(HERE, "image"), "/src"), "debian:13", "bash", "/src/make-stick.sh", f"/w/{a.name}.img", str(size), a.menu)
        verify(out)
    if a.step == "check" or do("test"):
        docker("--privileged", *mount(image, "/w"), *mount(os.path.join(HERE, "image"), "/src"), "debian:13", "bash", "/src/test/check-image.sh", f"/w/{a.name}.img")
    if do("test"):
        docker("--privileged", "-e", f"IMAGE={a.name}.img", *mount(image, "/w", False), *mount(os.path.join(HERE, "image"), "/src"), "debian:13", "bash", "/src/test/boot-test.sh", *(a.boot_steps or ["normal", "tools", "save", "again", "clean", "cpu", "large"]))
main()
