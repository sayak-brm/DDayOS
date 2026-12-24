"""Tests for compare.py with made-up reports. usage: python3 test_compare.py"""
import contextlib, copy, io, json, os, subprocess, sys, tempfile
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, here); import compare
bad = 0
def ok(name, value, detail=""):
    global bad
    bad += not value; print(("PASS " if value else "FAIL ") + name + ("" if value else "   " + str(detail)))

with tempfile.TemporaryDirectory() as t:
    subprocess.run([sys.executable, os.path.join(here, "test_report.py"), t], stdout=subprocess.DEVNULL, check=True)
    booted = [json.loads(open(os.path.join(t, "sample-%d.json" % i), encoding="utf-8").read()) for i in range(6)]
    def row(ds, area): return next(l for l in compare.plan(ds).splitlines() if l[6:].startswith(area))
    def checks(**k): return [{"id": i, "text": i, "result": r, "detail": ""} for i, r in k.items()]
    windows = {"format": 1, "system": "windows", "state": "finished", "computer": {"maker": "Acer", "model": "Aspire", "windows": "Windows 11", "administrator_account": False, "cpu": {"name": "x"}, "memory": {"total_mib": 16000}},
               "walls": {"defender_usb_rule": "warns", "smartscreen": "standard", "smart_app_control": "off"}, "start": {"said": ""},
               "speeds": [{"on": "NVIDIA GeForce RTX 3090", "model": "m", "result": "ok", "right_answer": True, "reading_per_s": 900, "answer_per_s": 80}],
               "checks": checks(win_page="pass", win_library="pass", win_chat="pass", loopback="pass", clean_stop="pass")}
    keys = {"format": 1, "system": "keys", "result": "pass", "on": "Windows", "scope": "whole stick, 345 files", "not_searched": ["deleted files (--raw)"]}
    good = booted[:3]

    ok("three good PCs pass the boot row", row(good, "Boot").startswith("PASS"), row(good, "Boot"))
    ok("8 and 16 GB pass the memory row", row(good, "Memory").startswith("PASS"), row(good, "Memory"))
    ok("two PCs are not enough", row(good[:2], "Boot").startswith("OPEN") and "NVIDIA" in row(good[:2], "Boot"), row(good[:2], "Boot"))
    same = row([booted[0]] * 3, "Boot"); ok("the same PC three times is one PC", same.startswith("OPEN") and "1 different" in same, same)
    ok("a failed service or a written disk fails the boot row", row(booted, "Boot").startswith("FAIL"))
    vm = copy.deepcopy(good)
    for d in vm: d["computer"]["virtual_machine"] = "kvm"
    ok("virtual machines do not count", row(vm, "Boot").startswith("OPEN") and row(vm, "Memory").startswith("OPEN") and "0 different" in row(vm, "Boot"), row(vm, "Boot"))
    r = row([booted[0], booted[1], booted[3], windows], "GPU"); ok("a card inside Windows is not a booted card", "NVIDIA: works inside Windows, not tried booted" in r, r)
    ok("a card that fails while the processor works is told", "still worked" in row(good, "GPU"), row(good, "GPU"))
    ok("Windows alone leaves Mac and Ubuntu open", row([windows], "Plugged in").startswith("OPEN"))
    ok("a library that fails inside Windows fails the row", row([dict(windows, checks=checks(win_page="pass", win_library="fail"))], "Plugged in").startswith("FAIL"))
    ok("keys: whole stick passes", row([keys], "Keys").startswith("PASS"), row([keys], "Keys"))
    ok("keys: changed files only stays open", row([dict(keys, scope="changed files only")], "Keys").startswith("OPEN"))
    ok("keys: without the vault stays open", row([dict(keys, not_searched=["saving in the vault"])], "Keys").startswith("OPEN"))
    ok("keys: found is a failure", row([dict(keys, result="fail")], "Keys").startswith("FAIL"))
    ok("keys: not run stays open", row([], "Keys").startswith("OPEN"))

    frozen = {"format": 1, "system": "booted", "state": "UNFINISHED: chat on X. If this is the last state, the PC froze here", "computer": booted[2]["computer"], "checks": []}
    for name, text in (("frozen", json.dumps(frozen)), ("w", json.dumps(windows)), ("k", json.dumps(keys)), ("broken", "{"), ("other", "[1]")):
        with open(os.path.join(t, name + ".json"), "w", encoding="utf-8") as f: f.write(text)
    o, e = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(o), contextlib.redirect_stderr(e): code = compare.main([t])
    o, e = o.getvalue(), e.getvalue()
    ok("a whole folder, with a frozen PC, a broken and a foreign file", code == 0 and "the PC froze here" in o and "broken.json" in e and "other.json" in e, e)
    widths = [len({l.count("|") for l in block.splitlines() if l.startswith("|")}) for block in o.split("\n## ")]
    ok("every table has rows of one width", max(widths) == 1, widths)
    ok("two reports of one model get different names", "report 2" in o)
print("ALL PASS" if not bad else "%d FAILED" % bad); sys.exit(bad > 0)
