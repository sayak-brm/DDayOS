"""Tests for report.sh without a real PC: the parsers, the privacy filter, the pass and fail lines and the time limits, with six made-up PCs. usage: python3 test_report.py [folder for sample reports]"""
import io, json, os, re, sys, time, types
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, here)
import fake_pcs

src = open(os.path.join(here, "report.sh"), encoding="utf-8").read()
code = src.split("<<'PY'\n", 1)[1].rsplit("\nPY\n", 1)[0]
R = types.ModuleType("report"); exec(compile(code, "report.sh", "exec"), R.__dict__)
os.environ["DISPLAY"] = ":0"
bad = 0
def ok(name, value, detail=""):
    global bad
    if not value: bad += 1
    print(("PASS " if value else "FAIL ") + name + ("" if value else "   " + str(detail)))

DISK_COMMANDS = {"mount", "umount", "dd", "cp", "cat", "losetup", "cryptsetup", "blkid", "smartctl", "hdparm", "nvme", "testdisk", "fdisk", "parted"}

def report_of(pc, quick_speeds=None, long=None):
    """What report.sh would write for this PC. The model speeds are made up."""
    secret = pc.run("lsblk", "-J", "-o", "NAME,SERIAL")
    hide = R.Filter(*R.private_values(pc, secret)); d = {"format": 1, "system": "booted", "made": "2026-12-25 10:00", "mode": "long" if long else "quick", "state": "finished", "notes": []}
    R.facts(pc, d)
    d["services"] = {"ddayos": True, "library": True, "chat": True, "browser": True, "chat_model": "Qwen3.5-4B-Q4_K_M.gguf", "chat_on": "processor", "reachable_ports": R.parse_listeners(pc.run("ss", "-Hltn")), "left_after_stop": []}
    d["stick_read"] = {"mb_per_s": 158, "read_mib": 1024, "how": "direct"}; d["graphics"]["list_devices"] = {"result": "ok", "cards": R.parse_devices(pc.list_devices)}
    d["speeds"] = quick_speeds or []; d["out_of_memory"] = False; d["watch"] = {"least_free_mib": 2900, "hottest_cpu_c": 81.0, "times_slowed_by_heat": 3}
    d["disks"]["written_inside_end"] = R.written(pc, d["disks"]["inside"])
    if long: d["long"] = long
    nv = [c for c in d["graphics"]["cards"] if c["id"].startswith("10de:")]
    if nv: d["nvidia"] = R.nvidia(pc, d, nv, "ok", R.parse_devices(pc.list_devices))
    d["kernel_errors"] = [dict(x, line=hide.text(x["line"], True)) for x in R.parse_kernel(R.kernel_log(pc, "err"))]
    d = hide.all(d); d["checks"] = hide.all(R.checks(d)); return d

def run(on, answer, reading, nvidia=False, model="Qwen3.5-4B-Q4_K_M.gguf", **more): return dict({"on": on, "nvidia": nvidia, "model": model, "result": "ok", "right_answer": True, "load_s": 21.0, "reading_tokens": 390, "reading_per_s": reading, "answer_tokens": 48, "answer_per_s": answer, "least_free_mib": 3100, "hottest_cpu_c": 78.0}, **more)
LONG = {"minutes_asked": 30, "minutes": 30.4, "answers": 41, "failed_answers": 0, "library_searches": 41, "library_pages": 41, "failed_library": 0, "model": "Qwen3.5-4B-Q4_K_M.gguf", "device": "processor", "browser_open": True, "library": True, "least_free_mib": 2210, "answer_per_s_first": 6.1, "answer_per_s_last": 5.6, "still_running": True, "result": "ok"}
SPEEDS = [[run("processor", 6.1, 22.0), run("Intel(R) HD Graphics 4400 (HSW GT2)", 0, 0, result="answering took too long", right_answer=None)],
          [run("processor", 14.2, 61.0), run("Intel(R) Arc(tm) Graphics 130V (LNL)", 19.5, 410.0)],
          [run("processor", 12.4, 70.0), run("NVIDIA GeForce RTX 3060 (NVK GA106)", 41.3, 800.0, True)],
          [run("processor", 13.0, 95.0), run("AMD Radeon RX 7600 (RADV NAVI33)", 61.0, 1500.0), run("AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)", 7.0, 90.0)],
          [run("processor", 8.0, 30.0), run("Intel(R) UHD Graphics (ADL GT2)", 5.0, 60.0)], [run("processor", 15.0, 88.0)]]

samples = []
for i, pc in enumerate(fake_pcs.PCS):
    d = report_of(pc, SPEEDS[i], LONG if i in (0, 1) else None); samples.append(d); e = pc.expect; c = {x["id"]: x["result"] for x in d["checks"]}; n = pc.name
    got = dict(secure_boot=d["boot"]["secure_boot"], menu=d["boot"]["menu"], lockdown=d["boot"]["kernel_lockdown"], ram=d["computer"]["memory"]["total_mib"], dimms=len(d["computer"]["memory"]["modules"]), cards=[x["driver"] for x in d["graphics"]["cards"]], wifi=c["wifi"],
               inside=len(d["disks"]["inside"]), newer=d["looks_like_2024_or_newer"], portable=d["computer"]["portable"], on_mains=d["computer"]["on_mains"], health=(d["computer"]["battery"] or [{}])[0].get("health_percent"), untouched=c["untouched"], sound=c["sound"], cores=d["computer"]["cpu"]["cores"],
               third_party=(d["boot"]["firmware_trusts"] or {}).get("third_party_2011"), vulkan=len(d["graphics"]["vulkan"]), firmware=d["missing_firmware"], npu=any(x["kind"] == "AI processor" for x in d["other_parts"]), entry=d["boot"]["menu_entry"], screen=c["screen"], failed=len(d["failed_services"]),
               nvidia="nvidia" in d, driver=c["driver"], firmware_s=d["boot"]["time"].get("firmware_s"), usb=d["disks"]["usb_mbit"])
    wrong = {k: (got[k], v) for k, v in e.items() if got[k] != v}; ok(n + ": %d facts read correctly" % len(e), not wrong, wrong)
    whole = json.dumps(d, ensure_ascii=False) + R.render(d); found = [s for s in pc.secrets if s.lower() in whole.lower()]
    ok(n + ": none of %d private values in the report" % len(pc.secrets), not found and len(pc.secrets) > 3, found)
    ok(n + ": the stick and the other disks are told apart", d["disks"]["stick"]["gb"] == 62 and not any(x["mounted"] for x in d["disks"]["inside"]) and c["only_stick"] == "pass")
    sudo = [a for a in pc.asked if a.startswith("sudo ")]; ok(n + ": administrator rights only for memory type, serial numbers to hide, and kernel log", all(re.match(r"sudo (dmidecode -(s|t)|journalctl -k)", a) for a in sudo), sudo)
    ok(n + ": no program that could open a disk", not DISK_COMMANDS & {a.replace("sudo ", "").split()[0] for a in pc.asked}, pc.asked)

ok("same made-up private values are really in the input (the test can fail)", all(any(s.lower() in (json.dumps(pc.runs, ensure_ascii=False) + json.dumps(pc.files, ensure_ascii=False)).lower() for s in pc.secrets) for pc in fake_pcs.PCS))
v = samples[2]["nvidia"]; ok("NVIDIA: works, compared with the processor", v["nvk_found"] and v["gsp_firmware_used"] and "3.3 times" in v["verdict"], v)
ok("NVIDIA without a driver: said so", "no driver" in samples[5]["nvidia"]["verdict"], samples[5]["nvidia"])
ok("a mounted disk inside the PC is a failure", [x for x in R.checks(dict(samples[0], disks=dict(samples[0]["disks"], inside=[dict(samples[0]["disks"]["inside"][0], mounted=1)]))) if x["id"] == "only_stick"][0]["result"] == "fail")
ok("a short long-test does not pass", [x for x in R.checks(dict(samples[0], long=dict(LONG, minutes=12.0))) if x["id"] == "long"][0]["result"] == "fail")

# the filter by itself
f = R.Filter(["PF0ZK81Q", "To be filled by O.E.M.", "0"], ["Blue Lagoon", "EFI", "Windows", "ab"])
for a, private in (("link 5c:51:4f:99:88:77 up", "5c:51"), ("5C-51-4F-99-88-77", "5C-51"), ("enx5c514f998877 renamed", "5c514f"), ("from 192.168.29.14 port 22", "192.168"), ("2405:201:abcd:1234::17", "2405"), ("fe80::1", "fe80"), ("2001:db8:1:2:3:4:5:6", "2001:db8"), ("id 1f0c2b6e-93a4-4a6e-8f7e-aa11bb22cc33", "1f0c"),
                   ("SerialNumber: 4C5300", "4C5300"), ("Serial No: ZX81", "ZX81"), ("serial=ABC123", "ABC123"), ("wwn-0x5000c500a1b2c3d4", "c500a1"), ("SSID: Casa Verde", "Casa"), ("ssid \"Casa Verde\"", "Verde"), ("/home/anil/x.txt", "anil"), ("/media/Old/y", "Old"), ("/dev/disk/by-label/PHOTOS", "PHOTOS"), ("mail a.b@example.org", "example.org"),
                   ("pf0zk81q", "pf0zk"), ("[PF0ZK81Q]", "PF0ZK")): ok("hidden: " + a, private not in f.text(a), f.text(a))
for a, private in (("joined Blue Lagoon now", "Lagoon"), ('ntfs3: "Tax 2025.xlsx" broken', "Tax"), ("usb 1-4: Product: Anna's phone", "Anna")): ok("hidden in the kernel log: " + a, private not in f.text(a, True), f.text(a, True))
for a in ("iwlwifi 0000:00:14.3: loaded iwlwifi-ty-a0-gf-a0-89.ucode", "6.12.122+deb13-amd64", "Intel(R) Core(TM) i5-4300U CPU @ 1.90GHz", "NVIDIA GeForce RTX 3060 (NVK GA106)", "Mesa 25.0.7-2+deb13u1", "12:34:56 up", "127.0.0.1", "03/27/2020", "Radeon RX 7600/7600 XT", "Windows EFI ab", "rtl_nic/rtl8125b-2.fw", "/media/ddayos/my-files/reports"): ok("kept: " + a, f.text(a, True) == a, f.text(a, True))

# time limits: only where there are signals like on Linux
if os.name == "posix":
    t = time.time(); s = R.limited([sys.executable, "-c", "import signal,time;signal.signal(signal.SIGTERM,signal.SIG_IGN);time.sleep(60)"], 1)[0]; ok("a hanging program is ended", s == "took too long" and time.time() - t < 25, "%s after %.0f s" % (s, time.time() - t))   # it would sleep for 60; the limits add up to 5, a busy PC needs more
    s = R.limited([sys.executable, "-c", "import os;os.kill(os.getpid(),11)"], 5)[0]; ok("a crash is named", s == "crashed (SIGSEGV)", s)
    s = R.limited(["/does/not/exist"], 5)[0]; ok("a missing program is a result", s.startswith("cannot start"), s)
if len(sys.argv) > 1:
    for i, d in enumerate(samples): open(os.path.join(sys.argv[1], "sample-%d.json" % i), "w", encoding="utf-8").write(json.dumps(d, ensure_ascii=False)); open(os.path.join(sys.argv[1], "sample-%d.txt" % i), "w", encoding="utf-8").write(R.render(d))
print("ALL PASS" if not bad else "%d FAILED" % bad); sys.exit(bad > 0)
