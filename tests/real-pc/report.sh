#!/bin/sh
# DDayOS report for a real PC. One file, nothing to install.
#
#   sh /media/ddayos/my-files/report.sh          about 5 minutes, up to 10 on a slow PC
#   sh /media/ddayos/my-files/report.sh --long   about 45 minutes: 30 minutes of chat and library, then the speeds
#
# It writes two files to my-files/reports on the stick: a .txt to read and a .json for compare.py.
# It never opens, mounts or writes to a disk inside the PC. It leaves out serial numbers, network addresses and names.
# Administrator rights are used for two things only: reading the memory type and reading the kernel log.
command -v python3 >/dev/null 2>&1 || { echo "  python3 is missing. This script is made for the booted DDayOS."; exit 1; }
REPORT_SELF=$(cd "$(dirname "$0")" && pwd) || exit 1
export REPORT_SELF
exec python3 -I -B - "$@" <<'PY'
import glob, json, mmap, os, re, shutil, signal, socket, subprocess, sys, tempfile, threading, time, urllib.request

FORMAT = 1
MIB, GIB = 1 << 20, 1 << 30

# ---------------------------------------------------------------- privacy
# Two walls. First: only named fields are collected. Second: every text goes through this filter before it is written.
JUNK = {"", "0", "none", "n/a", "na", "null", "unknown", "default string", "default", "not specified", "not applicable", "not available", "to be filled by o.e.m.",
        "system serial number", "chassis serial number", "base board serial number", "serial number", "o.e.m.", "oem", "empty", "123456789", "0123456789", "1234567890"}
COMMON = {"windows", "windows re tools", "recovery", "system", "system reserved", "boot", "efi", "esp", "data", "root", "home", "swap", "linux", "local disk", "new volume",
          "persistence", "ddayos", "ddayboot", "ddayos-data", "ddayos-boot", "ddayos-saved", "ddaytest", "dday", "live", "localhost", "wired connection 1", "lo", "os", "basic data partition", "efi system partition",
          "microsoft reserved partition", "wifi", "wlan", "ethernet", "intel", "nvidia", "amd", "realtek", "lenovo", "dell", "asus", "acer", "msi", "error", "kernel"}
HIDE = [
    (r"(?i)\b(?:[0-9a-f]{2}[:-]){5,7}[0-9a-f]{2}\b", "[address hidden]"),                                   # MAC
    (r"(?i)\b(enx|wlx|wwx)[0-9a-f]{12}\b", r"\1[address hidden]"),                                           # names made from a MAC
    (r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b", "[id hidden]"),                # UUID
    (r"\b(?!127\.\d|0\.0\.0\.0\b)(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b(?!\.\d)", "[address hidden]"),  # IPv4
    (r"(?i)(?<![0-9a-f:.])(?:[0-9a-f]{1,4}:){4,7}[0-9a-f]{1,4}(?![0-9a-f:])", "[address hidden]"),           # IPv6, long
    (r"(?i)(?<![0-9a-z:])(?:[0-9a-f]{1,4}:){1,6}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,5})?(?![0-9a-z:])", "[address hidden]"),  # IPv6, short
    (r"(?i)(serial(?:[ _-]?(?:number|no\.?|num|nr))?\s*[:=#]\s*)(?:\"[^\"]*\"|\S+)", r"\1[hidden]"),
    (r"(?i)\b(ssid\s*[:=]?\s*)(?:\"[^\"]*\"|'[^']*'|\S+)", r"\1[hidden]"),
    (r"(?i)\b((?:host ?name|user ?name|user|label|volume name|partlabel)\s*[:=]\s*)(?:\"[^\"]*\"|'[^']*'|\S+)", r"\1[hidden]"),
    (r"(?i)\b(?:wwn|wwid|naa|eui|t10)[-.:=][^\s\"',]+", "[id hidden]"),
    (r"(?i)\b0x5[0-9a-f]{15}\b", "[id hidden]"),
    (r"(/dev/disk/by-[a-z]+/)[^\s\"',;]+", r"\1[hidden]"),
    (r"(/(?:home|Users|root)/)[^\s\"',;:]+", r"\1[hidden]"),
    (r"(/(?:media|mnt|run/media)/)(?!ddayos\b)[^\s\"',;:]+", r"\1[hidden]"),
    (r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", "[address hidden]"),
]
HIDE = [(re.compile(a), b) for a, b in HIDE]


class Filter:
    """known: private values read from this PC, only to be able to remove them. They are never stored."""
    def __init__(self, strong=(), weak=()):
        def words(vals, least):
            out = set()
            for v in vals:
                v = " ".join(str(v or "").split())
                if len(v) >= least and v.lower() not in JUNK and v.lower() not in COMMON and len(set(v)) > 1: out.add(v)
            out = sorted(out, key=len, reverse=True)
            return re.compile(r"(?i)(?<![0-9a-z])(?:%s)(?![0-9a-z])" % "|".join(map(re.escape, out))) if out else None
        self.strong, self.weak = words(strong, 4), words(weak, 3)

    def text(self, t, free=False):
        t = "".join(c if c.isprintable() else " " for c in str(t))
        if self.strong: t = self.strong.sub("[hidden]", t)
        if free:   # the kernel log: here also names, which can be ordinary words, and anything in quotes, which can be a file name
            if self.weak: t = self.weak.sub("[hidden]", t)
            t = re.sub(r"\"[^\"]*\"|(?<!\w)'[^']*'(?!\w)", '"[hidden]"', t)
            t = re.sub(r"\b(Product|Manufacturer|name): .*", r"\1: [hidden]", t)
        for a, b in HIDE: t = a.sub(b, t)
        return t

    def all(self, o):
        if isinstance(o, dict): return {self.text(k): self.all(v) for k, v in o.items()}
        if isinstance(o, (list, tuple)): return [self.all(v) for v in o]
        return self.text(o) if isinstance(o, str) else o


# ---------------------------------------------------------------- asking the PC
class PC:
    def read(self, path, limit=1 << 18):
        try:
            with open(path, "rb") as f: return f.read(limit).decode("utf-8", "replace").strip("\0\n ")
        except OSError: return ""
    def glob(self, pattern): return sorted(glob.glob(pattern))
    def exists(self, path): return os.path.exists(path)
    def real(self, path): return os.path.realpath(path)
    def run(self, *args, limit=10, root=False):
        """Text a program prints, or nothing when it is missing, fails or takes too long."""
        if root and os.geteuid() != 0: args = ("sudo", "-n") + args
        return limited(args, limit)[1]


def limited(args, limit, env=None, cwd=None, both=False):
    """Run with a hard time limit. A program that hangs inside a driver cannot be ended even by the system: do not wait for it."""
    with tempfile.TemporaryFile() as out:
        try: p = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=out, stderr=out if both else subprocess.DEVNULL, start_new_session=True, env=env, cwd=cwd)
        except OSError as e: return "cannot start: " + (e.strerror or "error"), ""
        state = wait_for(p, limit)
        out.seek(0)
        return state, out.read(1 << 20).decode("utf-8", "replace")


def wait_for(p, limit):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        if p.poll() is not None: return how_it_ended(p.returncode)
        time.sleep(0.05)
    return "took too long" if stop(p) else "hangs and cannot be ended"


def how_it_ended(code):
    if code == 0: return "ok"
    return "crashed (%s)" % (signal.Signals(-code).name if -code in set(signal.Signals) else -code) if code < 0 else "ended with error %d" % code


def stop(p):
    for sig, wait in ((signal.SIGTERM, 4), (signal.SIGKILL, 4)):
        try: os.killpg(p.pid, sig)
        except OSError: pass
        try: p.wait(wait); return True
        except subprocess.TimeoutExpired: pass
    return False


# ---------------------------------------------------------------- reading the answers. Each takes text and gives plain values.
def number(t, default=None):
    m = re.search(r"-?\d+(?:\.\d+)?", str(t or ""))
    return default if not m else (float(m.group()) if "." in m.group() else int(m.group()))


KINDS = {"0300": "graphics", "0302": "graphics", "0380": "graphics", "0280": "wifi or other network", "0200": "ethernet", "0403": "sound", "0401": "sound", "0480": "multimedia", "1200": "AI processor",
         "0104": "disk controller in RAID mode", "0108": "NVMe disk controller", "0106": "SATA disk controller"}

def parse_lspci(t):
    out = []
    for block in re.split(r"\n(?=\S)", t.strip()):
        m = re.match(r"\S+ (.+?) \[([0-9a-f]{4})\]: (.+?) \[([0-9a-f]{4}:[0-9a-f]{4})\]", block)
        if not m or m[2] not in KINDS: continue
        d = re.search(r"Kernel driver in use: (\S+)", block)
        mods = re.search(r"Kernel modules: (.+)", block)
        out.append({"kind": KINDS[m[2]], "name": m[3], "id": m[4], "driver": d[1] if d else None, "possible_drivers": mods[1].split(", ") if mods else []})
    return out


def parse_memory(t):
    """dmidecode -t memory. Serial and part numbers are not read."""
    sticks = []
    for b in re.split(r"\n\s*\n", t):
        if "Memory Device" not in b: continue
        f = {k.strip(): v.strip() for k, v in (l.split(":", 1) for l in b.splitlines() if ":" in l)}
        size = re.match(r"(\d+) ([MG])i?B", f.get("Size", ""))
        if not size: continue
        sticks.append({"mib": int(size[1]) * (1024 if size[2] == "G" else 1), "type": f.get("Type"), "form": f.get("Form Factor"), "speed": f.get("Configured Memory Speed") or f.get("Configured Clock Speed") or f.get("Speed")})
    return sticks


def parse_cpu(t):
    f = {k.strip(): v.strip() for k, v in (l.split(":", 1) for l in t.splitlines() if ":" in l)}
    flags = set(f.get("Flags", "").split())
    cores = (number(f.get("Core(s) per socket"), 0) or 0) * (number(f.get("Socket(s)"), 1) or 1)
    return {"name": f.get("Model name"), "cores": cores or None, "threads": number(f.get("CPU(s)")), "max_mhz": number(f.get("CPU max MHz")),
            "vector_units": [x for x in ("sse4_2", "avx", "avx2", "fma", "f16c", "avx_vnni", "avx512f", "avx512_vnni", "amx_int8") if x in flags],
            "virtual_machine": f.get("Hypervisor vendor")}


def parse_boot_time(t):
    out = {}
    for part, name in ((r"firmware", "firmware"), (r"loader", "boot_menu"), (r"kernel", "kernel"), (r"initrd", "initrd"), (r"userspace", "system")):
        m = re.search(r"((?:\d+min )?[\d.]+m?s) \(%s\)" % part, t)
        if m: out[name + "_s"] = seconds(m[1])
    return out

def seconds(t):
    m = re.match(r"(?:(\d+)min )?([\d.]+)(m?s)", t)
    return round((int(m[1] or 0) * 60) + float(m[2]) / (1000 if m[3] == "ms" else 1), 1)


def parse_certificates(t):
    """mokutil --db: which signers the firmware accepts."""
    t = t.lower()
    return {"windows_2011": "windows production pca 2011" in t, "windows_2023": "windows uefi ca 2023" in t,
            "third_party_2011": "microsoft corporation uefi ca 2011" in t, "third_party_2023": "microsoft uefi ca 2023" in t} if "issuer" in t or "subject" in t else None


def parse_disks(t, stick):
    """lsblk as JSON. Only size, connection and file system kind: no model, name, label or serial of a disk inside the PC."""
    try: top = json.loads(t).get("blockdevices", [])
    except ValueError: return None, []
    def walk(d):
        yield d
        for c in d.get("children") or []: yield from walk(c)
    mine, others = None, []
    for d in top:
        if d.get("type") != "disk" or re.match(r"zram|ram|loop|fd", d.get("name", "")): continue
        parts = list(walk(d))
        info = {"name": d["name"], "gb": round((number(d.get("size"), 0) or 0) / 1e9), "connection": d.get("tran") or ("nvme" if d["name"].startswith("nvme") else "mmc" if d["name"].startswith("mmc") else None),
                "spinning": bool(d.get("rota")), "removable": bool(d.get("rm")), "file_systems": sorted({p["fstype"] for p in parts if p.get("fstype")}),
                "mounted": sum(1 for p in parts for m in (p.get("mountpoints") or []) if m)}
        if d["name"] == stick: mine = dict(info, model=d.get("model"))
        else: others.append(info)
    return mine, others


def parse_network(t):
    """nmcli -t -f TYPE,STATE device"""
    rows = [l.split(":", 1) for l in t.splitlines() if ":" in l]
    return [{"kind": k, "state": s.split(" (")[0]} for k, s in rows if k in ("wifi", "ethernet", "gsm", "bt")]


def parse_sound(t):
    """aplay -l"""
    out = []
    for m in re.finditer(r"^card \d+: .*?\[(.*?)\], device \d+: (.*?)(?: \[|$)", t, re.M):
        row = "%s: %s" % (m[1], m[2])
        if row not in out: out.append(row)
    return out


def parse_screens(t):
    out = []
    for m in re.finditer(r"^(\S+) connected ?(primary)? ?(\d+x\d+)?\S* ?.*?(?:(\d+)mm x (\d+)mm)?$((?:\n\s+.*)*)", t, re.M):
        modes = re.findall(r"^\s+(\d+x\d+i?)\s+(.*)$", m[6] or "", re.M)
        now = next(((s, re.search(r"([\d.]+)\*", r)) for s, r in modes if "*" in r), (m[3], None))
        best = next((s for s, r in modes if "+" in r), modes[0][0] if modes else None)
        out.append({"output": m[1], "mode": now[0], "hz": float(now[1][1]) if now[1] else None, "own_mode": best, "size_mm": [int(m[4]), int(m[5])] if m[4] else None})
    return out


def parse_listeners(t):
    """ss -Hltn: ports that other computers could reach."""
    out = set()
    for l in t.splitlines():
        f = l.split()
        if len(f) < 4: continue
        a, _, port = f[3].rpartition(":")
        a = a.strip("[]").split("%")[0]
        if not (a.startswith("127.") or a in ("::1", "::ffff:127.0.0.1")): out.add(int(port))
    return sorted(out)


def parse_devices(t):
    """llama-server --list-devices, the same rules as host/src/engine.rs"""
    out = []
    for l in t.splitlines():
        m = re.match(r"^  (\S+): (.+) \((\d+) MiB, (\d+) MiB free\)", l)
        if not m or re.match(r"CPU|BLAS", m[1]) or re.search(r"(?i)llvmpipe|swiftshader|basic render", m[2]): continue
        out.append({"id": m[1], "name": m[2], "total_mib": int(m[3]), "free_mib": int(m[4]), "nvidia": bool(re.search(r"(?i)nvidia|geforce|quadro|\bnvk\b|tesla", m[2]))})
    return out


def parse_vulkan(t):
    """vulkaninfo --summary. The device and driver ids are left out."""
    out = []
    for b in re.split(r"(?m)^GPU\d+:", t)[1:]:
        f = {k.strip(): v.strip() for k, v in (l.split("=", 1) for l in b.splitlines() if "=" in l)}
        if "llvmpipe" in f.get("deviceName", ""): continue
        out.append({"name": f.get("deviceName"), "driver": f.get("driverName"), "driver_version": f.get("driverInfo"), "vulkan": (f.get("apiVersion") or "").split(" ")[0], "kind": (f.get("deviceType") or "").replace("PHYSICAL_DEVICE_TYPE_", "").lower()})
    return out


def parse_missing_firmware(t):
    out = []
    for n in re.findall(r"(?:failed to load|firmware load for|unable to load firmware) (\S+)", t, re.I):
        n = n.rstrip(".,:;")
        if ("/" in n or "." in n or "-" in n) and n not in out: out.append(n)
    return out[:30]


def parse_kernel(t, most=40):
    """The same line many times becomes one line with a count."""
    count, order = {}, []
    for l in t.splitlines():
        l = l.strip()
        if not l or l.startswith("-- "): continue
        k = re.sub(r"0x[0-9a-f]+|\d+", "#", l)
        if k not in count: count[k] = [0, l]; order.append(k)
        count[k][0] += 1
    return [{"times": count[k][0], "line": count[k][1][:220]} for k in order[:most]]


def parse_failed(t):
    """Names of failed units. The name of a mount or a disk check is made from a disk label or id, so only its kind is kept."""
    out = []
    for l in t.splitlines():
        u = (l.split() or [""])[0]
        if u: out.append("[hidden]." + u.rsplit(".", 1)[1] if re.search(r"\.(mount|automount|device|swap)$", u) else re.sub(r"@.*\.", "@[hidden].", u))
    return out


def looks_new(cpu):
    """A 2024 or newer PC, judged by the processor name. A guess: the owner's note counts."""
    return bool(re.search(r"Core\(TM\) Ultra|Core Ultra|i\d-14\d{3}|Ryzen AI|Ryzen \d (?:PRO )?(?:8|9)\d{3}|Core\(TM\) [3579] \d{3}[A-Z]*\b|Snapdragon", cpu or ""))


# ---------------------------------------------------------------- facts
def private_values(pc, disks):
    strong, weak = [], [pc.read("/etc/hostname"), socket.gethostname()]
    for p in pc.glob("/sys/class/net/*/address"): strong.append(pc.read(p))
    for p in pc.glob("/sys/class/power_supply/*/serial_number"): strong.append(pc.read(p))
    for k in ("system-serial-number", "system-uuid", "baseboard-serial-number", "chassis-serial-number", "chassis-asset-tag", "baseboard-asset-tag"):
        strong += pc.run("dmidecode", "-s", k, root=True, limit=5).splitlines()
    for m in re.finditer(r"(?:Serial Number|Asset Tag): (.+)", pc.run("dmidecode", "-t", "memory", root=True, limit=5)): strong.append(m[1])
    strong += re.findall(r"inet6? ([0-9a-f.:]+)", pc.run("ip", "-o", "addr"))
    try:
        def walk(d):
            yield d
            for c in d.get("children") or []: yield from walk(c)
        for top in json.loads(disks).get("blockdevices", []):
            for d in walk(top):
                strong += [d.get("serial"), d.get("wwn"), d.get("uuid"), d.get("partuuid"), d.get("ptuuid")]
                weak += [d.get("label"), d.get("partlabel")]
    except ValueError: pass
    for l in pc.run("nmcli", "-t", "-e", "no", "-f", "SSID", "device", "wifi", "list", "--rescan", "no").splitlines(): weak.append(l)
    for l in pc.run("nmcli", "-t", "-e", "no", "-f", "NAME", "connection", "show").splitlines(): weak.append(l)
    strong = [s for s in strong if s and not re.fullmatch(r"127\.0\.0\.1|::1|(?:00:)*00", s.strip())]
    return strong, weak


DISK_FIELDS = "NAME,TYPE,SIZE,ROTA,RM,TRAN,FSTYPE,MOUNTPOINTS,MODEL"

def stick_disk(pc):
    """The disk the system was started from, for example sda. Nothing when this is not a booted stick."""
    src = pc.run("findmnt", "-nro", "SOURCE", "/run/live/medium").strip()
    if not src: return None
    src = pc.real(src)
    up = pc.run("lsblk", "-nro", "PKNAME", src).split()
    return up[0] if up else os.path.basename(src)


def boot(pc):
    line = pc.read("/proc/cmdline")
    efi = pc.exists("/sys/firmware/efi")
    sb = pc.run("mokutil", "--sb-state")
    lock = re.search(r"\[(\w+)\]", pc.read("/sys/kernel/security/lockdown"))
    words = line.split()
    entry = "safe graphics, processor only" if "ddayos.cpu" in words else "with saved data" if "persistence" in words else "normal, nothing saved"
    live = "boot=live" in words
    return {"booted_from_stick": live, "firmware": "UEFI" if efi else "old BIOS, no UEFI",
            "secure_boot": "on" if "SecureBoot enabled" in sb else "off" if efi and "SecureBoot disabled" in sb else "not there" if not efi else "unknown", "setup_mode": "Setup Mode" in sb,
            "firmware_trusts": parse_certificates(pc.run("mokutil", "--db", limit=15)) if efi else None, "kernel_lockdown": lock[1] if lock else "unknown",
            "menu": ("GRUB" if "BOOT_IMAGE=" in line else "Limine") if live else None, "menu_entry": entry if live else None, "kernel": pc.run("uname", "-r").strip(), "time": parse_boot_time(pc.run("systemd-analyze", "time"))}


def computer(pc):
    d = lambda n: pc.read("/sys/class/dmi/id/" + n)
    chassis = number(d("chassis_type"), 0)
    virt = pc.run("systemd-detect-virt").strip()
    cpu = parse_cpu(pc.run("lscpu"))
    mem = {k: int(v) for k, v in re.findall(r"^(\w+): +(\d+)", pc.read("/proc/meminfo"), re.M)}
    sticks = parse_memory(pc.run("dmidecode", "-t", "memory", root=True))
    bat = []
    for p in pc.glob("/sys/class/power_supply/*"):
        if pc.read(p + "/type") != "Battery" or pc.read(p + "/scope") == "Device": continue
        full, new = (number(pc.read(p + "/energy_" + k)) or number(pc.read(p + "/charge_" + k)) for k in ("full", "full_design"))
        bat.append({"charge_percent": number(pc.read(p + "/capacity")), "state": pc.read(p + "/status"), "health_percent": round(100 * full / new) if full and new else None})
    ac = [pc.read(p + "/online") for p in pc.glob("/sys/class/power_supply/*") if pc.read(p + "/type") in ("Mains", "USB")]
    return {"maker": d("sys_vendor"), "model": d("product_name"), "version": d("product_version"), "board": (d("board_vendor") + " " + d("board_name")).strip(), "firmware_version": d("bios_version"), "firmware_date": d("bios_date"),
            "portable": chassis in (8, 9, 10, 11, 14, 30, 31, 32) or bool(bat), "virtual_machine": virt if virt not in ("", "none") else None, "cpu": cpu,
            "memory": {"total_mib": mem.get("MemTotal", 0) // 1024, "available_mib": mem.get("MemAvailable", 0) // 1024, "modules": sticks},
            "battery": bat, "on_mains": ("1" in ac) if ac else (None if bat else True)}


def graphics(pc, pci, screens):
    cards = [c for c in pci if c["kind"] == "graphics"]
    used = [os.path.basename(pc.real(p)) for p in pc.glob("/sys/class/drm/card*/device/driver")]
    return {"cards": cards, "screen_driver": sorted(set(used)), "vulkan": parse_vulkan(pc.run("vulkaninfo", "--summary", limit=15)), "screens": screens,
            "gpu_program_access": any(os.access(p, os.R_OK | os.W_OK) for p in pc.glob("/dev/dri/renderD*"))}


def network(pc, pci):
    known = parse_network(pc.run("nmcli", "-t", "-f", "TYPE,STATE", "device"))
    seen = pc.run("nmcli", "-t", "-f", "SIGNAL", "device", "wifi", "list", limit=25).split()   # signal strengths only, never the names
    drivers = {}
    for p in pc.glob("/sys/class/net/*"):
        if not pc.exists(p + "/device"): continue
        kind = "wifi" if pc.exists(p + "/wireless") or pc.exists(p + "/phy80211") else "ethernet"
        drivers.setdefault(kind, []).append(os.path.basename(pc.real(p + "/device/driver")))
    blocked = [l.split() for l in pc.run("rfkill", "-n", "-o", "TYPE,SOFT,HARD").splitlines()]
    hw = [c for c in pci if c["kind"] in ("ethernet", "wifi or other network")]
    return {"hardware": hw, "without_driver": [c["name"] for c in hw if not c["driver"]], "drivers": drivers, "devices": known, "wifi_networks_seen": len(seen),
            "switched_off": sorted({r[0] + (" by a switch or key" if r[2] == "blocked" else " by software") for r in blocked if len(r) == 3 and "blocked" in r[1:]})}


def written(pc, disks):
    """Bytes written to each disk inside the PC since switching on, from the kernel's own counters."""
    out = {}
    for d in disks:
        f = pc.read("/sys/block/%s/stat" % d["name"]).split()
        out[d["name"]] = int(f[6]) * 512 if len(f) > 6 else None
    return out


def usb_speed(pc, disk):
    p = pc.real("/sys/block/" + disk)
    while p.count("/") > 3:
        p = os.path.dirname(p)
        v = pc.read(p + "/speed")
        if v and pc.exists(p + "/idVendor"): return number(v)
    return None


def kernel_log(pc, level, since=None):
    a = ["journalctl", "-k", "-b", "-o", "cat", "--no-pager", "-p", level] + (["--since", "@%d" % since] if since else [])
    return pc.run(*a, root=True, limit=20)


def facts(pc, R):
    """Everything about the PC that needs no model. Gives the name of the stick's disk and the other disks."""
    log = kernel_log(pc, "warning")
    pci = parse_lspci(pc.run("lspci", "-nnk"))
    R["computer"], R["boot"] = computer(pc), boot(pc)
    R["graphics"] = graphics(pc, pci, parse_screens(pc.run("xrandr", "--current")) if os.environ.get("DISPLAY") else [])
    R["other_parts"] = [x for x in pci if x["kind"] not in ("graphics", "ethernet", "wifi or other network")]
    R["sound"] = parse_sound(pc.run("aplay", "-l")); R["network"] = network(pc, pci)
    R["missing_firmware"] = parse_missing_firmware(log)
    R["failed_services"] = parse_failed(pc.run("systemctl", "--failed", "--plain", "--no-legend"))
    R["swap_areas"] = max(0, len(pc.read("/proc/swaps").splitlines()) - 1)
    name = stick_disk(pc); stick, inside = parse_disks(pc.run("lsblk", "-J", "-b", "-o", DISK_FIELDS), name)
    R["disks"] = {"stick": stick, "usb_mbit": usb_speed(pc, name) if name else None, "inside": inside, "written_inside": written(pc, inside)}
    if R["graphics"]["cards"] and not R["graphics"]["gpu_program_access"]: R.setdefault("notes", []).append("Programs may not use the graphics card: /dev/dri/renderD* is missing or closed to this user.")
    fsck = pc.read("/run/ddayos-fsck.log"); R["stick_check"] = "clean" if ": clean" in fsck else "had errors" if fsck else "not known"
    R["looks_like_2024_or_newer"] = looks_new(R["computer"]["cpu"]["name"])
    return name, inside


# ---------------------------------------------------------------- watching memory and heat
class Watch(threading.Thread):
    CPU = ("coretemp", "k10temp", "zenpower", "cpu_thermal")
    GPU = ("amdgpu", "nouveau", "radeon", "i915", "xe")
    def __init__(self, pc):
        super().__init__(daemon=True); self.pc, self.lock, self.on = pc, threading.Lock(), True
        self.sensors = [(p, pc.read(p + "/name")) for p in pc.glob("/sys/class/hwmon/hwmon*")]
        self.freqs = pc.glob("/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq"); self.start_throttle = self.throttle(); self.whole = {}; self.part = {}
    def throttle(self): return sum(number(self.pc.read(p), 0) or 0 for p in self.pc.glob("/sys/devices/system/cpu/cpu*/thermal_throttle/core_throttle_count"))
    def look(self):
        v = {}
        m = re.search(r"MemAvailable: +(\d+)", self.pc.read("/proc/meminfo"))
        if m: v["least_free_mib"] = int(m[1]) // 1024
        for names, key in ((self.CPU, "hottest_cpu_c"), (self.GPU, "hottest_card_c")):
            t = [number(self.pc.read(q), 0) / 1000 for p, n in self.sensors if n in names for q in self.pc.glob(p + "/temp*_input")]
            t = [x for x in t if 0 < x < 130]
            if t: v[key] = round(max(t), 1)
        f = [number(self.pc.read(p), 0) / 1000 for p in self.freqs]
        if f: v["mhz"] = max(f)
        return v
    def note(self):
        v = self.look()
        with self.lock:
            for d in (self.whole, self.part):
                for k, x in v.items():
                    if k == "mhz": d.setdefault("mhz_all", []).append(x)
                    else: d[k] = min(d.get(k, x), x) if k.startswith("least") else max(d.get(k, x), x)
    def run(self):
        while self.on: self.note(); time.sleep(0.5)
    @staticmethod
    def tidy(d):
        d = dict(d); f = d.pop("mhz_all", None)
        if f: d["fastest_core_mhz_average"] = round(sum(f) / len(f))
        return d
    def fresh(self):
        with self.lock: self.part = {}
    def taken(self):
        self.note()   # a very short run can end before the first look
        with self.lock: return self.tidy(self.part)
    def total(self):
        with self.lock: d = self.tidy(self.whole)
        d["times_slowed_by_heat"] = self.throttle() - self.start_throttle
        return d


# ---------------------------------------------------------------- the model programs
OPEN = urllib.request.build_opener(urllib.request.ProxyHandler({}))   # never through a proxy

def ask_http(url, body=None, limit=10):
    r = urllib.request.Request(url, None if body is None else json.dumps(body).encode(), {"Content-Type": "application/json"})
    with OPEN.open(r, timeout=max(limit, 0.5)) as f: return f.read(8 << 20).decode("utf-8", "replace")

# The same text on every PC, so that the speeds can be compared.
TEXT = """Water from a river, a lake or a shallow well can carry germs even when it looks clear. Boiling is the surest way to make it safe. If the water is cloudy, let it
settle first and pour it through a clean cloth, a paper towel or a coffee filter. Then bring it to a full rolling boil for one minute. Above two thousand metres, boil it for three
minutes, because water boils at a lower temperature there. Let it cool by itself and keep it in clean containers with tight covers. Boiled water tastes flat. Pour it from one
container to another a few times, or add a small pinch of salt for each litre. If boiling is not possible, use plain household bleach without scent. Look at the label for the
strength. With six percent bleach, add eight drops to a gallon of clear water, stir, and let it stand for thirty minutes. It should smell slightly of chlorine. If it does not, add
the same amount again and wait another fifteen minutes. Bleach does not remove fuel, salt, heavy metals or other chemicals, and boiling does not remove them either. Do not drink
water that smells of fuel. Store at least four litres for each person and day, half of it for drinking and half for washing and cooking. Hot weather, illness, children and nursing
mothers need more. Write the date on each container and change the water every six months.

A short summary for a family, in plain words:"""


class Server:
    """Our own copy of llama-server with one model, on this PC only."""
    def __init__(self, bin, model, device, work):
        with socket.socket() as s: s.bind(("127.0.0.1", 0)); port = s.getsockname()[1]
        key = os.urandom(16).hex()
        self.base, self.log = "http://127.0.0.1:%d/%s" % (port, key), os.path.join(work, "server.log")
        env = {"PATH": "/usr/bin:/bin", "HOME": work, "LD_LIBRARY_PATH": bin, "LLAMA_ARG_API_PREFIX": "/" + key}
        for k in ("XDG_RUNTIME_DIR", "VK_DRIVER_FILES", "VK_ICD_FILENAMES", "LANG"):
            if k in os.environ: env[k] = os.environ[k]
        args = [os.path.join(bin, "llama-server"), "-m", model, "--host", "127.0.0.1", "--port", str(port), "--cors-origins", "localhost", "--no-ui", "--offline", "--no-slots", "-np", "1",
                "-c", "8192", "--cache-ram", "0", "--load-mode", "none"]
        args += ["--reasoning-budget", "3000"] if "inkling" in model.lower() else ["--reasoning", "off"]
        with open(self.log, "wb") as f: self.p = subprocess.Popen(args + ["--device", device], stdin=subprocess.DEVNULL, stdout=f, stderr=f, start_new_session=True, env=env, cwd=bin)
    def ready(self, limit):
        end = time.monotonic() + limit
        while time.monotonic() < end:
            if self.p.poll() is not None: return how_it_ended(self.p.returncode)
            try: ask_http(self.base + "/health", limit=2); return "ok"
            except OSError: time.sleep(0.25)
        return "took too long"
    def close(self): return stop(self.p)
    def said(self):
        t = ""
        try:
            with open(self.log, "rb") as f: t = f.read(1 << 20).decode("utf-8", "replace")
        except OSError: pass
        keep = [l.strip() for l in t.splitlines() if re.search(r"(?i)ggml_vulkan: \d+ =|offloaded|out of ?(?:device)?memory|\berror\b|failed|device lost|terminate|abort", l)]
        return [re.sub(r"/\S+/", "", l)[:220] for l in keep[:12]]


def speeds(t):
    t = t.get("timings") or {}
    return {"reading_tokens": t.get("prompt_n"), "reading_per_s": round(t.get("prompt_per_second") or 0, 1), "answer_tokens": t.get("predicted_n"), "answer_per_s": round(t.get("predicted_per_second") or 0, 1)}


def measure(bin, model, device, work, load_limit, ask_limit, watch):
    """Load, one question with a known answer, then the fixed text. Every way to fail is a result."""
    r = {"model": os.path.basename(model), "result": "ok"}
    watch.fresh(); t = time.monotonic()
    try: s = Server(bin, model, device, work)
    except OSError as e: return dict(r, result="cannot start: " + (e.strerror or "error"))
    try:
        state = s.ready(load_limit); r["load_s"] = round(time.monotonic() - t, 1)
        if state != "ok": r["result"] = "loading " + state
        else:
            try:
                end = time.monotonic() + ask_limit
                a = json.loads(ask_http(s.base + "/v1/chat/completions", {"messages": [{"role": "user", "content": "Capital of France? One word."}], "max_tokens": 400 if "inkling" in model.lower() else 24, "temperature": 0}, ask_limit))
                r["right_answer"] = "paris" in (a["choices"][0]["message"].get("content") or "").lower()
                a = json.loads(ask_http(s.base + "/completion", {"prompt": TEXT, "n_predict": 48, "ignore_eos": True, "cache_prompt": False, "temperature": 0}, end - time.monotonic()))
                r.update(speeds(a))
                if not r["answer_per_s"]: r["result"] = "answered without speeds"
            except (OSError, ValueError, KeyError, IndexError, TypeError) as e:
                time.sleep(0.5)
                r["result"] = "answering " + (how_it_ended(s.p.returncode) if s.p.poll() is not None else "took too long" if "timed out" in str(e) else "failed")
    finally:
        if not s.close(): r["result"] += ", and the program cannot be ended"
        r["program_said"] = s.said(); r.update(watch.taken())
    return r


def bench_tool(bin, model, device, limit):
    """llama-bench, if a later stick has it."""
    exe = os.path.join(bin, "llama-bench")
    if not os.path.exists(exe): return None
    state, t = limited([exe, "-m", model, "-p", "256", "-n", "32", "-r", "2", "-o", "json", "-dev", device], limit, env={"PATH": "/usr/bin:/bin", "LD_LIBRARY_PATH": bin, "HOME": "/tmp"}, cwd=bin)
    r = {"result": state}
    try:
        for x in json.loads(t[t.index("["):]): r["reading_per_s" if x.get("n_prompt") else "answer_per_s"] = round(x["avg_ts"], 1)
    except (ValueError, KeyError, TypeError): r["result"] = state if state != "ok" else "gave no numbers"
    return r


def running(pc):
    """The DDayOS programs that run now: program number and command line."""
    out = {"ddayos": [], "kiwix-serve": [], "llama-server": [], "firefox": []}
    for p in pc.glob("/proc/[0-9]*/cmdline"):
        a = pc.read(p, 1 << 14).split("\0")
        name = os.path.basename(a[0]) if a and a[0] else ""
        if name.startswith("firefox"): name = "firefox"
        if name in out: out[name].append((int(p.split("/")[2]), a))
    return out


def port_of(pc, pid):
    m = re.search(r"127\.0\.0\.1:(\d+)\s.*pid=%d," % pid, pc.run("ss", "-Hltnp"))
    return int(m[1]) if m else None


def chat_of_ddayos(pc):
    """Where the model of the running DDayOS listens. The secret part of the address is used here and never written down."""
    for pid, a in running(pc)["llama-server"]:
        if "-m" not in a: continue
        port = port_of(pc, pid)
        key = next((x.split("=", 1)[1] for x in pc.read("/proc/%d/environ" % pid, 1 << 16).split("\0") if x.startswith("LLAMA_ARG_API_PREFIX=")), "")
        base = "http://127.0.0.1:%s%s" % (port, key)
        try: ask_http(base + "/health", limit=3)
        except OSError: port = None
        on = "processor" if "--device" in a and a[a.index("--device") + 1] == "none" else "graphics card"
        return {"pid": pid, "ready": bool(port), "base": base, "model": os.path.basename(a[a.index("-m") + 1]), "device": on}
    return None


# ---------------------------------------------------------------- the stick
def read_speed(path, limit_s, most=1 << 30):
    """Read a large file past the memory cache."""
    how, buf = "direct", mmap.mmap(-1, 4 * MIB)
    try: fd = os.open(path, os.O_RDONLY | os.O_DIRECT)
    except OSError:
        how, fd = "cache dropped", os.open(path, os.O_RDONLY); os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
    try:
        t, n = time.monotonic(), 0
        while n < most and time.monotonic() - t < limit_s:
            k = os.readv(fd, [buf])
            if not k: break
            n += k
        s = time.monotonic() - t
        return {"mb_per_s": round(n / 1e6 / s) if s and n else None, "read_mib": n // MIB, "how": how}
    finally: os.close(fd)


def find_folder(pc, self_dir):
    if pc.exists("/usr/local/sbin/ddayos-mount") and not os.path.ismount("/media/ddayos"): pc.run("/usr/local/sbin/ddayos-mount", root=True, limit=60)
    d, tries = self_dir, ["/media/ddayos"]
    while d != "/": tries.append(d); d = os.path.dirname(d)
    return next((x for x in tries if os.path.isdir(x + "/apps/linux-x64")), None)


def models_in(folder):
    m = [p for p in glob.glob(folder + "/models/*.gguf") if not os.path.basename(p).startswith(("._", "mmproj"))]
    return sorted(m, key=os.path.getsize)


# ---------------------------------------------------------------- 30 minutes of chat and library
QUESTIONS = ["How do I make river water safe to drink?", "What should I do first for a deep cut that will not stop bleeding?", "How do I treat a burn from boiling water?", "Explain how to find north without a compass.",
             "What are the signs of heat stroke and what helps?", "How do I purify water with bleach?", "Write a packing list for three days without power.", "How do I recover deleted files from a USB stick on Linux?",
             "What is dehydration and how is it treated?", "How do I store rice and beans for a year?", "Explain how a hand crank radio works.", "How do I splint a broken forearm?"]
WORDS = ["water purification", "bleeding", "burns", "compass", "heat stroke", "chlorine", "power outage", "file system", "dehydration", "food storage", "radio", "fracture"]

def long_test(pc, watch, minutes, say):
    r = {"minutes_asked": minutes, "answers": 0, "failed_answers": 0, "library_searches": 0, "library_pages": 0, "failed_library": 0}
    chat = chat_of_ddayos(pc)
    if not chat or not chat["ready"]: return dict(r, result="not run: the chat of DDayOS was not ready")
    kiwix = next((port_of(pc, pid) for pid, _ in running(pc)["kiwix-serve"]), None)
    r.update(model=chat["model"], device=chat["device"], browser_open=bool(running(pc)["firefox"]), library=bool(kiwix))
    if kiwix and r["browser_open"] and os.environ.get("DISPLAY"):   # one more page in the browser that is already open
        subprocess.Popen(["firefox-esr", "http://127.0.0.1:%d/" % kiwix], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    awake = None
    try: awake = subprocess.Popen(["systemd-inhibit", "--what=idle:sleep:handle-lid-switch", "--who=DDayOS", "--why=memory test", "sleep", str(minutes * 60 + 600)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    except OSError: pass
    watch.fresh(); start = time.monotonic(); talk, rates, i, told = [], [], 0, 0
    try:
        while time.monotonic() - start < minutes * 60:
            q, extra = QUESTIONS[i % len(QUESTIONS)], ""
            if kiwix:
                try:
                    x = ask_http("http://127.0.0.1:%d/search?pattern=%s&books.filter.lang=eng&format=xml&pageLength=5" % (kiwix, WORDS[i % len(WORDS)].replace(" ", "+")), limit=90); r["library_searches"] += 1
                    links = re.findall(r"<link>(/content/[^<]+)</link>", x)
                    if links:
                        page = ask_http("http://127.0.0.1:%d%s" % (kiwix, links[i // len(WORDS) % len(links)].replace("&amp;", "&").replace(" ", "%20")), limit=60); r["library_pages"] += 1
                        extra = "\n\nFrom the library:\n" + re.sub(r"\s+", " ", re.sub(r"(?s)<(script|style).*?</\1>|<[^>]+>", " ", page))[:2400]
                except OSError: r["failed_library"] += 1
            talk.append({"role": "user", "content": q + extra})
            try:
                a = json.loads(ask_http(chat["base"] + "/v1/chat/completions", {"messages": talk, "max_tokens": 400, "temperature": 0.3}, 900))
                talk.append({"role": "assistant", "content": a["choices"][0]["message"].get("content") or "."}); r["answers"] += 1
                s = speeds(a); rates.append(s["answer_per_s"])
                if sum(len(m["content"]) for m in talk) > 15000: talk = []   # about 5,000 tokens; DDayOS gives the model 8,192
            except (OSError, ValueError, KeyError, IndexError):
                r["failed_answers"] += 1; talk = []; time.sleep(5)
                chat = chat_of_ddayos(pc) or chat
                if r["failed_answers"] > 20: break
            i += 1
            if time.monotonic() - told > 20: told = time.monotonic(); say("    %d of %d minutes, %d answers, least free memory %s MiB" % ((time.monotonic() - start) / 60, minutes, r["answers"], watch.taken().get("least_free_mib")), again=True)
    finally:
        if awake: stop(awake)
    now = running(pc)
    r.update(watch.taken()); r["minutes"] = round((time.monotonic() - start) / 60, 1); k = max(1, len(rates) // 5)
    if rates: r["answer_per_s_first"], r["answer_per_s_last"] = round(sum(rates[:k]) / k, 1), round(sum(rates[-k:]) / k, 1)
    r["still_running"] = bool(now["ddayos"] and any("-m" in a for _, a in now["llama-server"]) and (now["kiwix-serve"] or not kiwix))
    r["result"] = "ok" if r["still_running"] and r["answers"] and not r["failed_answers"] else "problems"
    return r


# ---------------------------------------------------------------- pass or fail
def checks(R):
    out = []
    def add(id, text, ok, detail=""): out.append({"id": id, "text": text, "result": "unknown" if ok is None else "pass" if ok else "fail", "detail": str(detail)})
    b, c, d, n, g = (R.get(k) or {} for k in ("boot", "computer", "disks", "network", "graphics"))
    ram = (c.get("memory") or {}).get("total_mib", 0)
    live = b.get("booted_from_stick")   # on another Linux most of this says nothing about DDayOS
    if b:
        add("booted", "The stick starts this PC", live or None, "%s, Secure Boot %s, %s menu" % (b["firmware"], b["secure_boot"], b["menu"]) if live else "this system was not started from the stick")
        add("lockdown", "With Secure Boot on, the kernel is locked", (b["kernel_lockdown"] != "none") if b["secure_boot"] == "on" and b["kernel_lockdown"] != "unknown" else None, b["kernel_lockdown"])
    if "failed_services" in R: add("services", "No system service failed", not R["failed_services"] if live else None, ", ".join(R["failed_services"]))
    if "swap_areas" in R: add("swap", "No swap, so nothing from memory lands on a disk", R["swap_areas"] == 0 if live else None)
    if d:
        add("only_stick", "Only the stick is mounted", None if d["stick"] is None else not any(x["mounted"] for x in d["inside"]), "%d disk(s) inside this PC" % len(d["inside"]))
        w = d.get("written_inside_end", d.get("written_inside"))
        add("untouched", "Nothing was written to a disk inside this PC", None if not live or not w or None in w.values() else not any(w.values()), "no disk inside" if not w else "%d bytes" % sum(x or 0 for x in w.values()))
    if g:
        add("driver", "The graphics card has a driver", bool(g["cards"]) and all(x["driver"] for x in g["cards"]) if g["cards"] else None, "; ".join("%s: %s" % (x["name"], x["driver"] or "none") for x in g["cards"]))
        add("screen", "The screen runs in its own mode", all(s["mode"] == s["own_mode"] for s in g["screens"]) if g["screens"] else None, "; ".join("%s %s of %s" % (s["output"], s["mode"], s["own_mode"]) for s in g["screens"]))
    if "sound" in R: add("sound", "A sound output is there", bool(R["sound"]), "; ".join(R["sound"][:3]))
    if n:
        wifi = [x for x in n["devices"] if x["kind"] == "wifi"]; hw = [x for x in n["hardware"] if x["kind"].startswith("wifi")]
        add("wifi", "Wi-Fi works", None if not hw and not wifi else bool(wifi) and n["wifi_networks_seen"] > 0, "%d networks seen" % n["wifi_networks_seen"] + (", " + ", ".join(n["switched_off"]) if n["switched_off"] else ""))
        eth = [x for x in n["hardware"] if x["kind"] == "ethernet"]
        add("ethernet", "Ethernet has a driver", all(x["driver"] for x in eth) if eth else None)
    s = R.get("services")
    if s:
        for k, t in (("ddayos", "DDayOS started by itself"), ("library", "The library runs"), ("chat", "The chat is ready"), ("browser", "The browser is open")): add(k, t, s.get(k) if live else None)
        add("loopback", "No program can be reached from other computers", not s["reachable_ports"], ", ".join(map(str, s["reachable_ports"])))
        if "left_after_stop" in s: add("clean_stop", "Stopping DDayOS leaves nothing behind", not s["left_after_stop"], ", ".join(s["left_after_stop"]))
    if R.get("stick_read"): add("stick_speed", "The stick reads at least 100 MB/s", (R["stick_read"].get("mb_per_s") or 0) >= 100 if R["stick_read"].get("mb_per_s") else None, "%s MB/s" % R["stick_read"].get("mb_per_s"))
    sp = R.get("speeds") or []
    cpu = [x for x in sp if x["on"] == "processor" and x["result"] == "ok"]; card = [x for x in sp if x["on"] != "processor"]
    if sp: add("chat_cpu", "The chat works on the processor", bool(cpu) and cpu[0].get("right_answer") if any(x["on"] == "processor" and not x["result"].startswith("skipped") for x in sp) else None, "%s tokens/s" % cpu[0].get("answer_per_s") if cpu else "")
    tried = [x for x in card if not x["result"].startswith("skipped")]
    if tried: add("chat_card", "The chat works on the graphics card", all(x["result"] == "ok" and x.get("right_answer") for x in tried), "; ".join("%s: %s" % (x["on"], "%s tokens/s%s" % (x.get("answer_per_s"), "" if x.get("right_answer") else ", but a WRONG ANSWER") if x["result"] == "ok" else x["result"]) for x in tried))
    elif (g.get("list_devices") or {}).get("result", "ok") != "ok": add("chat_card", "The chat works on the graphics card", False, "looking for cards: %s. The processor is used" % g["list_devices"]["result"])
    if R.get("nvidia"): add("nvk", "The chat works on the open NVIDIA driver", any(x["result"] == "ok" and x.get("right_answer") for x in tried if x.get("nvidia")) if any(x.get("nvidia") for x in tried) or R["nvidia"].get("finished") else None, R["nvidia"].get("verdict", ""))
    if "out_of_memory" in R: add("memory", "Memory never ran out", not R["out_of_memory"], "least free %s MiB of %d" % ((R.get("watch") or {}).get("least_free_mib"), ram))
    l = R.get("long")
    if l: add("long", "30 minutes of chat and library", l["result"] == "ok" and l.get("minutes", 0) >= 29.5 and not R.get("out_of_memory") if "minutes" in l else None, "%s min, %s answers, least free %s MiB" % (l.get("minutes"), l["answers"], l.get("least_free_mib")))
    return out


def show(v, unit=""): return "?" if v is None else "%s%s" % (v, unit)

def render(R):
    c, b, g, n, d = (R.get(k) or {} for k in ("computer", "boot", "graphics", "network", "disks"))
    L = ["DDayOS report: %s %s %s" % (c.get("maker", ""), c.get("model", ""), c.get("version", "")), "Made %s, %s test. State: %s" % (R["made"], R["mode"], R["state"]), ""]
    if c.get("virtual_machine"): L += ["THIS IS A VIRTUAL MACHINE (%s), NOT A REAL PC." % c["virtual_machine"], ""]
    for x in checks(R): L.append("  %-7s  %s%s" % ({"pass": "ok", "fail": "PROBLEM", "unknown": "?"}[x["result"]], x["text"], ": " + x["detail"] if x["detail"] else ""))
    L += ["", "PC"]
    if c:
        L += ["  Processor: %s, %s cores, %s threads" % (c["cpu"]["name"], c["cpu"]["cores"], c["cpu"]["threads"]),
              "  Memory: %.1f GiB. %s" % (c["memory"]["total_mib"] / 1024, ", ".join("%d MiB %s %s" % (m["mib"], m["type"], m["speed"]) for m in c["memory"]["modules"])),
              "  Power: %s" % ("mains" if c["on_mains"] else "battery (this makes a PC slower)" if c["on_mains"] is False else "unknown") + "".join(", battery %s%%, health %s%%" % (x["charge_percent"], x["health_percent"]) for x in c["battery"]),
              "  Firmware: %s of %s" % (c["firmware_version"], c["firmware_date"])]
    if b: L += ["  Start: %s, kernel %s, %s" % (b["menu_entry"], b["kernel"], ", ".join("%s %s s" % (k[:-2].replace("_", " "), v) for k, v in b["time"].items()))]
    for x in g.get("cards", []): L.append("  Graphics: %s, driver %s" % (x["name"], x["driver"] or "none"))
    for x in g.get("vulkan", []): L.append("  Vulkan: %s, %s %s" % (x["name"], x["driver"], x["driver_version"]))
    for x in R.get("other_parts", []): L.append("  %s: %s, driver %s" % (x["kind"], x["name"], x["driver"] or "none"))
    for x in n.get("hardware", []): L.append("  Network: %s, driver %s" % (x["name"], x["driver"] or "none"))
    if d.get("stick"): L.append("  Stick: %s, %s GB, USB link %s Mbit/s" % (d["stick"].get("model"), d["stick"]["gb"], d.get("usb_mbit")))
    for x in d.get("inside", []): L.append("  Disk inside: %s GB, %s, %s" % (x["gb"], x["connection"], ", ".join(x["file_systems"]) or "nothing readable"))
    if R.get("missing_firmware"): L += ["", "Firmware files that were asked for and are not there (harmless when the part works: some drivers try several versions)"] + ["  " + x for x in R["missing_firmware"]]
    if R.get("as_used"): u = R["as_used"]; L += ["", "Chat as DDayOS started it", "  %s on the %s: reads %s, answers %s tokens/s" % (u.get("model"), u.get("device"), u.get("reading_per_s"), u.get("answer_per_s")) if u.get("result") == "ok" else "  " + str(u.get("result"))]
    if R.get("speeds"):
        L += ["", "Speeds with the fixed text (tokens per second)"]
        for x in R["speeds"]: L.append("  %-44s %-26s %s" % (x["on"][:44], x["model"][:26], "reads %s, answers %s, loaded in %s s, least free %s MiB, processor up to %s" % (x.get("reading_per_s"), x.get("answer_per_s"), x.get("load_s"), x.get("least_free_mib"), show(x.get("hottest_cpu_c"), " C")) + ("" if x.get("right_answer") else ". WRONG ANSWER") if x["result"] == "ok" else x["result"]))
    if R.get("nvidia"): L += ["", "NVIDIA", "  " + R["nvidia"].get("verdict", "not finished")]
    if R.get("long"): L += ["", "Long test"] + ["  %s: %s" % (k.replace("_", " "), v) for k, v in R["long"].items()]
    if R.get("watch"): L += ["", "Whole run: least free memory %s MiB, processor up to %s, slowed by heat %s times" % (R["watch"].get("least_free_mib"), show(R["watch"].get("hottest_cpu_c"), " C"), R["watch"].get("times_slowed_by_heat"))]
    if R.get("kernel_errors"): L += ["", "Errors in the kernel log"] + ["  %dx %s" % (x["times"], x["line"]) for x in R["kernel_errors"]]
    if R.get("notes"): L += ["", "Notes"] + ["  " + x for x in R["notes"]]
    return "\n".join(L) + "\n"


# ---------------------------------------------------------------- the run
class Report:
    def __init__(self, folder, name, hide):
        self.folder, self.name, self.hide = folder, name, hide
        self.data = {"format": FORMAT, "system": "booted", "made": time.strftime("%Y-%m-%d %H:%M"), "mode": "", "state": "", "notes": []}
    def save(self, state):
        """After every step, and forced onto the stick: if the PC freezes in the graphics test, the rest is already there."""
        self.data["state"] = state
        d = self.hide.all(self.data); d["checks"] = self.hide.all(checks(d))
        for end, text in ((".json", json.dumps(d, indent=1, ensure_ascii=False) + "\n"), (".txt", render(d))):
            p = os.path.join(self.folder, self.name + end)
            with open(p + ".new", "w", encoding="utf-8", newline="\n") as f: f.write(text); f.flush(); os.fsync(f.fileno())
            os.replace(p + ".new", p)
        fd = os.open(self.folder, os.O_RDONLY)
        try: os.fsync(fd)
        except OSError: pass
        finally: os.close(fd)


def say(t, again=False): print(("\r" if again and sys.stdout.isatty() else "") + t + ("   " if again else ""), end="" if again and sys.stdout.isatty() else "\n", flush=True)


def main(argv):
    minutes = 30
    if "--minutes" in argv[:-1]: i = argv.index("--minutes"); minutes = number(argv[i + 1], 30); del argv[i:i + 2]   # for trying out this script; under 30 never counts as a pass
    if any(a not in ("--long", "--no-models") for a in argv): print("  usage: sh report.sh [--long] [--no-models]"); return 2
    long, pc, began = "--long" in argv, PC(), time.monotonic()
    budget = 7200 if long else 290                       # seconds
    left = lambda: budget - (time.monotonic() - began)
    say("\n  DDayOS report. It looks at this PC and tries the chat%s.\n  Disks inside this PC are not opened. No serial numbers, addresses or names are written down.\n" % (" for 30 minutes" if long else ", about 5 minutes, up to 10 on a slow PC"))
    folder = find_folder(pc, os.environ.get("REPORT_SELF", "/"))
    out = os.path.join(folder, "my-files", "reports") if folder else os.path.join(os.environ.get("REPORT_SELF", "/tmp"), "reports")
    try: os.makedirs(out, exist_ok=True); open(out + "/.try", "w").close(); os.remove(out + "/.try")
    except OSError: say("  The stick cannot be written to. The report goes to %s, which is LOST when you switch off." % (out := tempfile.mkdtemp(prefix="ddayos-report-")))
    secret = pc.run("lsblk", "-J", "-o", "NAME,SERIAL,WWN,UUID,PARTUUID,PTUUID,LABEL,PARTLABEL")
    hide = Filter(*private_values(pc, secret)); del secret
    me = re.sub(r"[^A-Za-z0-9]+", "-", hide.text(pc.read("/sys/class/dmi/id/product_name"), True)).strip("-")[:24] or "pc"
    rep = Report(out, "ddayos-%s-%s" % (time.strftime("%Y%m%d-%H%M%S"), me), hide); R = rep.data; R["mode"] = "long" if long else "quick"
    watch = Watch(pc); watch.start(); asleep = int(time.time())

    say("  1. This PC")
    name, inside = facts(pc, R)
    rep.save("the PC is described, the chat is not tried yet")

    say("  2. DDayOS on it")
    wait = time.monotonic() + (900 if long else 45); chat = chat_of_ddayos(pc)
    while folder and R["boot"]["booted_from_stick"] and not (chat and chat["ready"]) and time.monotonic() < wait and "--no-models" not in argv: time.sleep(2); chat = chat_of_ddayos(pc)
    now = running(pc)
    R["services"] = {"ddayos": bool(now["ddayos"]), "library": bool(now["kiwix-serve"]), "chat": bool(chat and chat["ready"]), "browser": bool(now["firefox"]), "seconds_after_start": round(number(pc.read("/proc/uptime"), 0)),
                     "chat_model": chat["model"] if chat else None, "chat_on": chat["device"] if chat else None, "reachable_ports": parse_listeners(pc.run("ss", "-Hltn"))}
    if chat and not chat["ready"]: R["notes"].append("The chat was still loading. For a full result, start the report again when the chat says that it is ready.")
    models = models_in(folder) if folder else []
    if "--no-models" not in argv:
        if long:
            say("     30 minutes of chat and library. You can leave the PC alone; keep it on mains power.")
            R["long"] = long_test(pc, watch, minutes, say); say(""); rep.save("the long test is done, speeds not yet")
        elif chat and chat["ready"]:
            watch.fresh(); u = {"model": chat["model"], "device": chat["device"], "result": "ok"}
            try: u.update(speeds(json.loads(ask_http(chat["base"] + "/completion", {"prompt": TEXT, "n_predict": 48, "ignore_eos": True, "cache_prompt": False, "temperature": 0}, min(80, left())))))
            except (OSError, ValueError) as e: u["result"] = "took too long" if "timed out" in str(e) else "no answer"
            u.update(watch.taken()); R["as_used"] = u
    rep.save("DDayOS was looked at, speeds not yet")
    if models:
        say("  3. The stick")
        try: R["stick_read"] = read_speed(models[-1], 8)
        except OSError as e: R["stick_read"] = {"mb_per_s": None, "how": e.strerror}
    if models and "--no-models" not in argv: try_models(pc, rep, watch, folder, models, long, left, now)
    R["speeds"] = R.get("speeds", [])
    end_state = "finished"
    R["watch"] = watch.total(); watch.on = False
    log = kernel_log(pc, "err"); R["kernel_errors"] = [dict(x, line=hide.text(x["line"], True)) for x in parse_kernel(log)]
    R["out_of_memory"] = bool(re.search(r"(?i)out of memory|oom-kill", kernel_log(pc, "warning", asleep)))
    R["disks"]["written_inside_end"] = written(pc, inside)
    _, after = parse_disks(pc.run("lsblk", "-J", "-b", "-o", DISK_FIELDS), name)
    for a, b in zip(R["disks"]["inside"], after): a["mounted"] = max(a["mounted"], b["mounted"])
    R["minutes"] = round((time.monotonic() - began) / 60, 1)
    rep.save(end_state)
    say("\n" + open(os.path.join(out, rep.name + ".txt"), encoding="utf-8").read())
    say("  Finished. The report is in %s:\n    %s.txt and .json\n  Switch the PC off from the menu, plug the stick into your own PC and copy the folder my-files/reports." % (out, rep.name))
    if R.get("services", {}).get("left_after_stop") is not None: say("  DDayOS was closed for the speed test. Start it again from its icon if you want to go on using it.")
    return 0


def try_models(pc, rep, watch, folder, models, long, left, before):
    R = rep.data; work = tempfile.mkdtemp(prefix="ddayos-test-"); bin = folder + "/apps/linux-x64"
    R["speeds"] = []
    try:
        if before["ddayos"]:
            say("  4. Speeds. DDayOS is closed for this, so that the memory is free.")
            for pid, _ in before["ddayos"]:
                try: os.kill(pid, signal.SIGTERM)
                except OSError: pass
            for _ in range(40):
                now = running(pc)
                if not (now["ddayos"] or now["kiwix-serve"] or now["llama-server"]): break
                time.sleep(0.5)
            R["services"]["left_after_stop"] = [k for k in ("ddayos", "kiwix-serve", "llama-server") if now[k]] + (["temporary folder"] if glob.glob("/tmp/ddayos-????????") else [])
        else: say("  4. Speeds")
        if limited([bin + "/llama-server", "--version"], 20, env={"LD_LIBRARY_PATH": bin, "PATH": "/usr/bin:/bin"}, cwd=bin)[0].startswith("cannot start"):
            shutil.copytree(bin, work + "/bin"); bin = work + "/bin"          # some systems do not run programs from a stick
            for f in glob.glob(bin + "/*"): os.chmod(f, 0o755)
        free = lambda: (watch.look().get("least_free_mib") or 0)
        need = lambda m: os.path.getsize(m) // MIB + 1400 + 700
        todo = models if long else models[:1]
        def one(model, device, label, nvidia=False, extra=0):
            if free() < need(model): r = {"model": os.path.basename(model), "result": "skipped: %d MiB free, %d needed" % (free(), need(model))}
            elif left() + extra < 45: r = {"model": os.path.basename(model), "result": "skipped: no time left in the quick test"}
            else: r = measure(bin, model, device, work, *((900, 600) if long else (min(110, left() + extra - 20), min(90, max(30, left() + extra - 30)))), watch)
            R["speeds"].append(dict({"on": label, "nvidia": nvidia}, **r)); return r
        for m in todo: say("     processor, %s" % os.path.basename(m)); one(m, "none", "processor"); rep.save("the processor is measured, the graphics card not yet")

        # Graphics last, NVIDIA very last: a driver fault can freeze the whole PC. What was measured so far is already on the stick.
        nv = [c for c in R["graphics"]["cards"] if c["id"].startswith("10de:")]
        rep.save("UNFINISHED: looking for graphics cards. If this is the last state, the PC froze here")
        t0 = int(time.time())
        state, text = limited([bin + "/llama-server", "--list-devices"], 20 if nv else 10, env=dict({"LD_LIBRARY_PATH": bin, "PATH": "/usr/bin:/bin", "HOME": work}, **{k: v for k, v in os.environ.items() if k == "XDG_RUNTIME_DIR"}), cwd=bin, both=True)
        cards = parse_devices(text); R["graphics"]["list_devices"] = {"result": state, "cards": cards}
        for card in sorted(cards, key=lambda c: c["nvidia"]):
            for m in todo:
                say("     graphics card %s, %s" % (card["name"], os.path.basename(m)))
                rep.save("UNFINISHED: chat on %s. If this is the last state, the PC froze here" % card["name"])
                r = one(m, card["id"], card["name"], card["nvidia"], 180 if card["nvidia"] else 60)
                bad = kernel_log(pc, "warning", t0); words = r"(?i)nouveau|nvkm|gsp|amdgpu|radeon|i915|\bxe\b|drm|gpu"
                r2 = R["speeds"][-1]; r2["kernel_said"] = [rep.hide.text(x["line"], True) for x in parse_kernel("\n".join(l for l in bad.splitlines() if re.search(words, l)), 12)]
                if card["nvidia"] and "skipped" not in r["result"]:
                    b = bench_tool(bin, m, card["id"], 180)
                    if b: r2["llama_bench"] = b
                t0 = int(time.time())
        if nv: R["nvidia"] = nvidia(pc, R, nv, state, cards)
        rep.save("the graphics card is measured")
    finally: shutil.rmtree(work, ignore_errors=True)


def nvidia(pc, R, nv, state, cards):
    """The open question of the plan: how fast is the chat on Debian's open NVIDIA driver (nouveau and NVK)?"""
    log = pc.run("journalctl", "-k", "-b", "-o", "cat", "--no-pager", root=True, limit=20)
    vk = [v for v in R["graphics"]["vulkan"] if re.search(r"(?i)nvidia|nvk|geforce|quadro", "%s %s" % (v["name"], v["driver"]))]
    runs = [x for x in R["speeds"] if x.get("nvidia") and not x["result"].startswith("skipped")]
    cpu = next((x for x in R["speeds"] if x["on"] == "processor" and x["result"] == "ok"), None)
    good = next((x for x in runs if x["result"] == "ok"), None)
    r = {"finished": True, "cards": [c["name"] for c in nv], "kernel_driver": [c["driver"] for c in nv], "nvk_found": any("nvk" in ("%s %s" % (v["name"], v["driver"])).lower() for v in vk), "vulkan": vk,
         "gsp_firmware_used": bool(re.search(r"(?i)nouveau.*gsp.*(?:RM version|loaded)|gsp: RM", log)), "list_devices": state, "in_list": any(c["nvidia"] for c in cards)}
    if any(c["driver"] == "nvidia" for c in nv): v = "This is NVIDIA's own driver, not NVK. DDayOS does not contain it."
    elif not any(c["driver"] for c in nv): v = "The kernel has no driver for this card. The chat uses the processor."
    elif state != "ok": v = "Looking for cards %s with NVK. The chat uses the processor." % state
    elif not r["in_list"]: v = "The card is not offered to the chat program (NVK %s). The chat uses the processor." % ("found it" if r["nvk_found"] else "did not find it")
    elif not runs: v = "NVK lists the card, but there was no time or memory to try it."
    elif not good: v = "NVK lists the card, but the chat failed: %s. The chat uses the processor." % runs[0]["result"]
    else:
        v = "NVK works: %s tokens/s" % good["answer_per_s"]
        if cpu and cpu.get("answer_per_s"): v += ", processor %s, so the card is %.1f times as fast" % (cpu["answer_per_s"], good["answer_per_s"] / cpu["answer_per_s"])
        if not good.get("right_answer"): v += ". BUT the answer to a simple question was wrong: do not trust this driver"
    r["verdict"] = v
    return r


if __name__ == "__main__":
    try: sys.exit(main(sys.argv[1:]))
    except KeyboardInterrupt: print("\n  Stopped. What was found so far is in my-files/reports."); sys.exit(130)
PY
