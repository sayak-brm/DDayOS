"""Read the reports of several PCs, print the tables for MEASUREMENTS.md and one line for each row of the test plan (SPEC.md, section 13).
usage: python compare.py FOLDER_OR_JSON...      Reports from report.sh, report.ps1 and keys.py. Needs only Python."""
import json, os, sys

def load(paths):
    files, out = [], []
    for p in paths: files += [os.path.join(p, f) for f in sorted(os.listdir(p)) if f.endswith(".json")] if os.path.isdir(p) else [p]
    for f in files:
        try: d = json.loads(open(f, encoding="utf-8-sig").read())
        except (OSError, ValueError) as e: print("cannot read %s: %s" % (os.path.basename(f), type(e).__name__), file=sys.stderr); continue
        if isinstance(d, dict) and d.get("format") == 1 and d.get("system") in ("booted", "windows", "keys"): d["file"] = os.path.basename(f); out.append(d)
        else: print("not a DDayOS report: " + os.path.basename(f), file=sys.stderr)
    return out

get = lambda d, *k: d if not k or d is None else get(d.get(k[0]) if isinstance(d, dict) else None, *k[1:])
check = lambda d, id: next((c["result"] for c in d.get("checks", []) if c["id"] == id), "unknown")
ram = lambda d: (get(d, "computer", "memory", "total_mib") or 0) / 1024
virtual = lambda d: bool(get(d, "computer", "virtual_machine"))
cell = lambda v, unit="": "not run" if v is None else ("%g%s" % (v, unit) if isinstance(v, (int, float)) and not isinstance(v, bool) else str(v)).replace("|", "/")
tier = lambda g: 8 if 6.5 <= g < 9 else 16 if 13 <= g < 17.5 else round(g)
WORD = {"pass": "Pass", "fail": "**Fail**", "unknown": "Not known"}

def pc_name(d):
    c = d.get("computer") or {}
    v = c.get("version") or ""
    n = "%s %s" % (c.get("maker", ""), v if (c.get("maker") or "").upper() == "LENOVO" and v else c.get("model", ""))   # Lenovo keeps the name people know in the version
    return " ".join(n.split()) + (" (virtual machine)" if virtual(d) else "")

def names(ds):
    """Two reports from the same model get a number, so that the tables stay readable."""
    out, seen = [], {}
    for d in ds: n = pc_name(d) or d["file"]; seen[n] = seen.get(n, 0) + 1; out.append(n if seen[n] == 1 else "%s, report %d" % (n, seen[n]))
    return out

def table(head, rows): return "\n".join(["| " + " | ".join(head) + " |", "|" + "---|" * len(head)] + ["| " + " | ".join(cell(x) for x in r) + " |" for r in rows]) + "\n"

def speed(d, on, model=None):
    s = [x for x in d.get("speeds", []) if (x["on"] == "processor") == (on == "processor") and model in (None, x["model"])]
    s = sorted(s, key=lambda x: -(x.get("answer_per_s") or 0))
    if not s: return None
    x = s[0]
    return "%s / %s" % (x.get("reading_per_s"), x.get("answer_per_s")) + ("" if x.get("right_answer") else ", **wrong answer**") if x["result"] == "ok" else x["result"]

def tables(ds):
    boot, win, L = [d for d in ds if d["system"] == "booted"], [d for d in ds if d["system"] == "windows"], []
    if boot:
        n = names(boot); row = lambda t, f: [t] + [f(d) for d in boot]
        L += ["## Booted on real PCs\n" if not all(map(virtual, boot)) else "## Booted, virtual machines only\n", table([""] + n, [
            row("Processor", lambda d: get(d, "computer", "cpu", "name")), row("Memory", lambda d: "%.1f GiB" % ram(d)),
            row("Graphics, driver", lambda d: "; ".join("%s: %s" % (c["name"], c["driver"] or "no driver") for c in get(d, "graphics", "cards") or []) or None),
            row("Firmware, Secure Boot", lambda d: "%s, %s" % (get(d, "boot", "firmware"), get(d, "boot", "secure_boot"))), row("Kernel lockdown", lambda d: get(d, "boot", "kernel_lockdown")), row("Menu", lambda d: "%s, %s" % (get(d, "boot", "menu"), get(d, "boot", "menu_entry"))),
            row("Kernel and system start", lambda d: "%g s" % round(sum(get(d, "boot", "time", k) or 0 for k in ("kernel_s", "initrd_s", "system_s")), 1) if get(d, "boot", "time") else None),
            row("Stick reads", lambda d: cell(get(d, "stick_read", "mb_per_s"), " MB/s")),
            row("Swap, failed services", lambda d: "None" if not d.get("swap_areas") and not d.get("failed_services") else "swap: %s, failed: %s" % (d.get("swap_areas"), ", ".join(d.get("failed_services") or []) or "none")),
            row("Disks inside: mounted, written", lambda d: "Not touched" if check(d, "only_stick") == "pass" and check(d, "untouched") == "pass" else "**look at the report**"),
            row("Screen", lambda d: WORD[check(d, "screen")]), row("Sound", lambda d: WORD[check(d, "sound")]), row("Wi-Fi", lambda d: WORD[check(d, "wifi")]), row("Ethernet", lambda d: WORD[check(d, "ethernet")]),
            row("DDayOS, library, chat, browser", lambda d: "All started by themselves" if all(check(d, k) == "pass" for k in ("ddayos", "library", "chat", "browser")) else "missing: " + ", ".join(k for k in ("ddayos", "library", "chat", "browser") if check(d, k) != "pass")),
            row("Missing firmware files", lambda d: ", ".join(d.get("missing_firmware") or []) or "None"), row("On mains power", lambda d: {True: "Yes", False: "**No, speeds are low**", None: "Not known"}[get(d, "computer", "on_mains")]), row("State of the report", lambda d: d.get("state"))])]
        L += ["## Speeds, booted (reading / answer, tokens per second)\n", table(["PC", "Model", "Processor", "Graphics card", "Least free memory", "Hottest", "Slowed by heat"], [[a, m, speed(d, "processor", m), speed(d, "card", m), cell(get(d, "watch", "least_free_mib"), " MiB"), cell(get(d, "watch", "hottest_cpu_c"), " C"), get(d, "watch", "times_slowed_by_heat")] for a, d in zip(n, boot) for m in dict.fromkeys(x["model"] for x in d.get("speeds", []))])]
        nv = [(a, d) for a, d in zip(n, boot) if d.get("nvidia")]
        if nv: L += ["## NVIDIA with the open driver (NVK)\n", table(["PC", "Card", "Kernel driver", "Result"], [[a, "; ".join(d["nvidia"]["cards"]), ", ".join(x or "none" for x in d["nvidia"]["kernel_driver"]), d["nvidia"]["verdict"]] for a, d in nv])]
        lo = [(a, d) for a, d in zip(n, boot) if d.get("long")]
        if lo: L += ["## 30 minutes of chat and library\n", table(["PC", "Memory", "Model, on", "Minutes", "Answers, failed", "Speed at the start, at the end", "Least free memory", "Out of memory"], [[a, "%.1f GiB" % ram(d), "%s, %s" % (d["long"].get("model"), d["long"].get("device")), d["long"].get("minutes"), "%s, %s" % (d["long"]["answers"], d["long"]["failed_answers"]), "%s, %s" % (d["long"].get("answer_per_s_first"), d["long"].get("answer_per_s_last")), cell(d["long"].get("least_free_mib"), " MiB"), "**Yes**" if d.get("out_of_memory") else "No"] for a, d in lo])]
    if win:
        n = names(win); row = lambda t, f: [t] + [f(d) for d in win]
        L += ["## Plugged into running Windows\n", table([""] + n, [row("Windows", lambda d: get(d, "computer", "windows")), row("Account", lambda d: "administrator" if get(d, "computer", "administrator_account") else "without administrator rights"),
            row("START-HERE.html", lambda d: WORD[check(d, "win_page")]), row("start-windows.cmd", lambda d: WORD[check(d, "win_ddayos")] + (". " + d["start"]["said"] if get(d, "start", "said") else "")), row("Library", lambda d: WORD[check(d, "win_library")]), row("Chat", lambda d: WORD[check(d, "win_chat")]),
            row("Defender rule for USB programs", lambda d: get(d, "walls", "defender_usb_rule")), row("SmartScreen, Smart App Control", lambda d: "%s, %s" % (get(d, "walls", "smartscreen"), get(d, "walls", "smart_app_control"))), row("Listens on this PC only", lambda d: WORD[check(d, "loopback")]), row("Nothing left after closing", lambda d: WORD[check(d, "clean_stop")]),
            row("Stick reads", lambda d: cell(get(d, "stick_read", "mb_per_s"), " MB/s")), row("Processor, reading / answer", lambda d: speed(d, "processor")), row("Graphics card, reading / answer", lambda d: speed(d, "card"))])]
    return "\n".join(L)

def verdict(rs):
    """fail when anything failed, open when something is missing."""
    return "FAIL" if "fail" in rs else "OPEN" if not rs or "unknown" in rs or "missing" in rs else "PASS"

def plan(ds):
    real = [d for d in ds if not virtual(d)]; boot = [d for d in real if d["system"] == "booted" and get(d, "boot", "booted_from_stick")]; win = [d for d in real if d["system"] == "windows"]; keys = [d for d in ds if d["system"] == "keys"]
    out = []
    def line(area, result, why): out.append("%-5s %-11s %s" % (result, area, why))
    need = lambda ok: "pass" if ok else "missing"
    line("Budget", "n/a", "checked when the image is built")
    noadmin = [d for d in win if not get(d, "computer", "administrator_account")]
    r = [check(d, k) for d in win for k in ("win_page", "win_library", "win_chat", "loopback", "clean_stop")]
    line("Plugged in", verdict(r + [need(noadmin), "missing"]), "%d Windows PC(s), %d without administrator rights. Mac and Ubuntu are not covered by this kit, and no program can see whether Windows offered to format the stick" % (len(win), len(noadmin)))
    kinds = {"8 GB": any(tier(ram(d)) == 8 for d in boot), "16 GB": any(tier(ram(d)) == 16 for d in boot), "NVIDIA": any(d.get("nvidia") for d in boot), "2024 or newer": any(d.get("looks_like_2024_or_newer") for d in boot)}
    models = len({(pc_name(d), get(d, "computer", "cpu", "name"), round(ram(d))) for d in boot}); miss = [k for k, v in kinds.items() if not v]
    r = [check(d, k) for d in boot for k in ("booted", "services", "swap", "only_stick", "untouched", "ddayos", "library")]
    line("Boot", verdict(r + [need(models >= 3)] + [need(not miss)]), "%d different real PC(s) of at least 3%s" % (models, "; still missing: " + ", ".join(miss) if miss else "; all four kinds covered") + "".join("; %s failed on %s" % (k, pc_name(d)) for d in boot for k in ("booted", "services", "swap", "only_stick", "untouched", "ddayos", "library") if check(d, k) == "fail"))
    line("Models", "n/a", "the 30 tasks and 20 questions have their own tests; this kit adds speeds and memory")
    lo = {t: [d for d in boot if d.get("long") and tier(ram(d)) == t] for t in (8, 16)}
    line("Memory", verdict([check(d, k) for v in lo.values() for d in v for k in ("long", "memory")] + [need(v) for v in lo.values()]), "; ".join("%d GB: %s" % (t, ", ".join("%s min, least free %s MiB" % (d["long"].get("minutes"), d["long"].get("least_free_mib")) for d in v) or "no long test yet") for t, v in lo.items()))
    seen = {k: [d for d in real if any(w in x["on"].lower() for x in d.get("speeds", []) for w in ws)] for k, ws in (("AMD", ("amd", "radeon")), ("Intel", ("intel", "arc")), ("NVIDIA", ("nvidia", "geforce")))}
    good = lambda d, ws: any(x["result"] == "ok" and x.get("right_answer") for x in d["speeds"] if any(w in x["on"].lower() for w in ws))
    r = {k: "missing" if not v else "pass" if any(good(d, ws) for d in v) else "fail" for (k, v), ws in zip(seen.items(), (("amd", "radeon"), ("intel", "arc"), ("nvidia", "geforce")))}
    inside = [k for (k, v), ws in zip(seen.items(), (("amd", "radeon"), ("intel", "arc"), ("nvidia", "geforce"))) if r[k] == "pass" and not any(good(d, ws) for d in v if d["system"] == "booted")]
    r.update({k: "missing" for k in inside})   # a card that only ran with the driver of Windows says nothing about the booted system
    fell = [d for d in boot if check(d, "chat_card") == "fail"]
    line("GPU", verdict(list(r.values())), ", ".join("%s: %s" % (k, {"missing": "works inside Windows, not tried booted" if k in inside else "not tried", "pass": "works", "fail": "failed"}[v]) for k, v in r.items()) + ("; on %d PC(s) a card failed and the processor %s" % (len(fell), "still worked" if all(check(d, "chat_cpu") == "pass" for d in fell) else "DID NOT WORK") if fell else "") + ". The forced driver crash is in tests/host")
    line("Widgets", "n/a", "not part of this kit")
    line("Keys", verdict([d.get("result", "unknown") for d in keys] + [need(any(str(d.get("scope")).startswith("whole stick") and "saving in the vault" not in d.get("not_searched", []) for d in keys))]), "; ".join("%s on %s: %s" % (d.get("result"), d.get("on"), d.get("scope")) for d in keys) or "run keys.py")
    line("Power loss", "OPEN", "by hand, with a spare stick: docs/TESTING-REAL-PCS.md")
    line("Recovery", "n/a", "has its own test on disk images")
    return "\n".join(out)

def main(a):
    if not a: print(__doc__); return 2
    if hasattr(sys.stdout, "reconfigure"): sys.stdout.reconfigure(encoding="utf-8")
    ds = load(a)
    if not ds: print("No reports found."); return 1
    print(tables(ds)); print("## Test plan\n\n```\n" + plan(ds) + "\n```")
    cut = [d for d in ds if str(d.get("state", "finished")) != "finished"]
    for d in cut: print("\nNot finished: %s. Last state: %s" % (d["file"], d["state"]))
    if any(virtual(d) for d in ds): print("\nVirtual machines are shown but do not count for the test plan.")
    return 0

if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
