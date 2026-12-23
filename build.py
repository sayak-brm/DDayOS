#!/usr/bin/env python3
"""Build DDayOS from scratch. Needs Python 3.9+ and Docker (Docker Desktop on Windows and Mac, Docker Engine on Linux).

  python build.py folder     download, check and assemble the DDayOS folder (about 19 GB of downloads)
  python build.py host       build the ddayos program for Windows and Linux, in containers
  python build.py host-mac   optional, not part of "all": the same for macOS. Run it before folder. Never tried on a Mac
  python build.py live       build the bootable Debian system, in a container
  python build.py image      make one 28.6 GiB image file with all three partitions
  python build.py test       boot that image in QEMU with Secure Boot (Linux with KVM, or Docker Desktop on WSL2)
  python build.py all        host, folder, live, image, test

Nothing here writes to a USB stick. See tools/ for that: write-image.* and copy-to-stick.*

Options: --work DIR   where everything goes (default ./work, needs about 60 GB free, plus 22 GB inside Docker for the image step)
         --cache DIR  downloads (default WORK/cache)      --folder DIR  the DDayOS folder (default WORK/folder)
"""
import argparse, hashlib, os, shutil, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))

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
    p.add_argument("step", choices=["folder", "host", "host-mac", "live", "image", "test", "all"]); p.add_argument("boot_steps", nargs="*", help="for test: normal save again clean cpu large")
    p.add_argument("--work", default=os.path.join(HERE, "work")); p.add_argument("--cache"); p.add_argument("--folder")
    a = p.parse_args(); W = os.path.abspath(a.work); cache = os.path.abspath(a.cache or os.path.join(W, "cache")); folder = os.path.abspath(a.folder or os.path.join(W, "folder"))
    host, live, image = (os.path.join(W, d) for d in ("host", "live", "image")); do = lambda s: a.step in (s, "all")
    for d in (W, host, live, image): os.makedirs(d, exist_ok=True)
    if a.step != "folder" and shutil.which("docker") is None: sys.exit("Docker was not found. Install Docker Desktop or Docker Engine first.")
    if do("host"):
        docker("-v", "ddayos-cargo:/t", *mount(os.path.join(HERE, "host"), "/src"), *mount(host, "/out", False), *mount(os.path.join(HERE, "tools"), "/tools"), "rust:1-bookworm", "sh", "/tools/build-host.sh")
    if a.step == "host-mac":
        docker("-v", "ddayos-cargo:/t", *mount(os.path.join(HERE, "host"), "/src"), *mount(host, "/out", False), *mount(os.path.join(HERE, "tools"), "/tools"), "rust:1-bookworm", "bash", "/tools/build-host-mac.sh")
    if do("folder"):
        if not os.path.exists(os.path.join(folder, "manifest.json")): need(42, W)
        r = subprocess.run([sys.executable, os.path.join(HERE, "tools", "build_folder.py"), cache, folder, "--download", "--host", host]).returncode
        if r: sys.exit(r)
    if do("live"):
        need(3, live); docker("--privileged", *mount(os.path.join(HERE, "image"), "/src"), *mount(live, "/out", False), "debian:13", "bash", "/src/build-live.sh")
    if do("image"):
        if not os.path.exists(os.path.join(live, "esp", "live", "filesystem.squashfs")): sys.exit("Run the live step first.")
        if not os.path.exists(os.path.join(folder, "SHA256SUMS")): sys.exit("Run the folder step first.")
        if not os.path.exists(os.path.join(image, "ddayos.img")): need(31, image)
        docker("--privileged", *mount(image, "/w", False), *mount(os.path.join(live, "esp"), "/esp"), *mount(folder, "/data"), *mount(os.path.join(HERE, "image"), "/src"), "debian:13", "bash", "/src/make-stick.sh", "/w/ddayos.img")
        verify(os.path.join(image, "ddayos.img"))
    if do("test"):
        docker("--privileged", *mount(image, "/w", False), *mount(os.path.join(HERE, "image"), "/src"), "debian:13", "bash", "/src/test/boot-test.sh", *(a.boot_steps or ["normal", "save", "again", "clean", "cpu", "large"]))
main()
