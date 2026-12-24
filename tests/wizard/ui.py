"""Drive the wizard's window in installed Chrome, with a made-up Rust side (fake.js), sticks, plans and reports.
usage: ui.py SHOT_DIR [paths]      With "paths" it leaves out the round of screenshots at three sizes. The page is served with the same content security policy as in tauri.conf.json.
What this does not test: the real commands, real sticks, and the web views of Windows (WebView2), Linux (WebKitGTK) and macOS."""
import functools, http.server, json, os, re, sys, threading
from playwright.sync_api import sync_playwright
sys.stdout.reconfigure(encoding="utf8"); out = sys.argv[1]; os.makedirs(out, exist_ok=True); HERE = os.path.dirname(os.path.abspath(__file__)); REPO = os.path.dirname(os.path.dirname(HERE)); bad = []
def check(n, ok, extra=""): print("PASS" if ok else "FAIL", n, extra if not ok else "", flush=True); bad.append(n) if not ok else None
def read(*p): return open(os.path.join(REPO, *p), encoding="utf8").read()
CSP = json.loads(read("wizard", "app", "tauri.conf.json"))["app"]["security"]["csp"]
class Pages(http.server.SimpleHTTPRequestHandler):
    def translate_path(self, path): path = path.split("?")[0]; return os.path.join(REPO, "host", "ui", path[8:]) if path.startswith("/shared/") else os.path.join(REPO, "wizard", "app", "ui", path.strip("/") or "index.html")
    def end_headers(self): self.send_header("Content-Security-Policy", CSP); self.send_header("Cache-Control", "no-store"); super().end_headers()
    def log_message(self, *a): pass
    def do_GET(self): (self.send_response(204), self.end_headers()) if self.path == "/favicon.ico" else super().do_GET()   # only browsers ask for it
class Server(http.server.ThreadingHTTPServer): request_queue_size = 128   # with the usual 5, Windows refuses some of the files of a page
server = Server(("127.0.0.1", 0), Pages); threading.Thread(target=server.serve_forever, daemon=True).start(); URL = f"http://127.0.0.1:{server.server_port}/"

# ---- made-up data; the items, presets and regions are the real lists
pre, lock = json.loads(read("presets.json")), json.loads(read("manifest.lock"))["items"]
ITEMS = [{**pre["titles"][i["id"]], **{k: i[k] for k in ("id", "size", "sha256", "url", "dest", "licence", "version")}, "private": i["licence"].startswith("UNKNOWN"), "optional": bool(i.get("optional"))} for i in lock if i["id"] in pre["titles"]]
blob = lambda n, s, raw: {"parts": [{"name": n, "size": s, "sha256": "0" * 64}], "raw_size": raw, "raw_sha256": "0" * 64}
RELEASE = {"format": 1, "version": "2026.12.24", "boot": blob("boot", 21 * 10**8, 24 * 10**8), "boot_mib": 3072, "bootmenu_at": 512, "limine": {"mbr": "", "stage2": "x", "stage2_at": 17408}, "pack": blob("pack", 10**8, 2 * 10**8), "groups": pre["groups"], "items": ITEMS, "presets": pre["presets"], "regions": json.loads(read("tools", "regions.json")), "maps": "https://build.protomaps.com/{date}.pmtiles", "world_mb": 567}
stick = lambda id, name, serial, gb, holds="", problem="", folder="": {"id": id, "name": name, "serial": serial, "size": gb * 10**9, "holds": holds, "problem": problem, "folder": folder}
ONE = [stick("d9", "Fast Stick 32", "AA00BB11", 31, "DDAYOS (exFAT)", folder="E:\\")]
MANY = [stick("d5", "Holiday photos and other things that nobody ever sorted, " * 3, "X" * 60, 62, "PHOTOS (FAT32)", folder="F:\\"), stick("d6", "Backup disk", "77", 900, problem="Larger than 256 GB. Refused, in case it is not a stick."), stick("d7", "Old stick", "1234567", 8, "MUSIC"), stick("d8", "New stick", "ZZ99YY88", 31)]
byid = {i["id"]: i for i in ITEMS}; std = pre["presets"][1]["items"]
def on(id, old=None): i = byid[id]; return {"id": re.sub(r"\d{4}-\d{2}[a-z]?$", old, id) if old else id, "title": i["title"], "version": old or i["version"], "size": i["size"]}
FOUND = {"version": "2026.06.01", "made": "2026-06-02", "items": [on(i, "2026-02" if i.startswith("wikipedia") else None) for i in std if not i.startswith("army")] + [{"id": "old-guide", "title": "A guide that was dropped", "version": "2024", "size": 10**8}],
    "maps": [{"title": "World", "date": "20260601", "size": 567 * 10**6}, {"title": "India", "date": "20260601", "size": 19 * 10**8}], "free": 29 * 10**8, "menu": "grub", "folder": "E:\\", "begun": []}
GOOD = {"good": 1312, "missing": [], "damaged": [], "unlisted": [], "boot": "good"}
BAD = {"good": 1290, "missing": ["docs/zim/water.zim", "docs/maps/india.pmtiles", "programs/windows/dday.exe"], "damaged": ["docs/models/" + "very-long-name-" * 14 + ".gguf"], "unlisted": [f"photos/IMG_{n:04}.jpg" for n in range(620)] + ["<img src=x onerror=alert(1)>.txt"], "boot": "damaged: The boot partition is not as it was written."}

with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True); errs = []; outside = []
    def page(size=(1040, 760), theme="dark", release=RELEASE, touch=False, **f):
        c = b.new_context(viewport={"width": size[0], "height": size[1]}, has_touch=touch); g = c.new_page(); g.set_default_timeout(90000)
        g.on("pageerror", lambda e: errs.append(str(e))); g.on("console", lambda m: errs.append(m.text) if m.type in ("error", "warning") else None); g.on("dialog", lambda d: (errs.append("a dialog: " + d.message), d.dismiss()))
        g.on("request", lambda r: None if r.url.startswith((URL, "data:")) else outside.append(r.url))
        data = {"sticks": ONE, "found": FOUND, "tight": 25 * 10**8, **f}
        c.add_init_script("{const RELEASE=" + json.dumps(release) + ",F=" + json.dumps(data) + ";" + read("tests", "wizard", "fake.js") + "}")
        g.goto(URL); g.wait_for_selector("h1")
        if theme == "light": g.evaluate("document.documentElement.dataset.theme = 'light'")
        return g
    title = lambda g: g.inner_text("h1"); step = lambda g: g.inner_text("#steps [aria-current]")
    def until(g, js, arg=None):   # the policy of the page forbids eval, which wait_for_function needs
        for _ in range(400):
            if g.evaluate(js, arg): return
            g.wait_for_timeout(50)
        raise TimeoutError(f"{js} {arg}, but it is: {step(g)} / {g.inner_text('#screen')[:300]}")
    def to(g, name): until(g, "n => document.querySelector('#steps [aria-current]')?.textContent === n", name)
    def ready(g): g.wait_for_selector("#next:not([disabled])")
    def nxt(g, name): ready(g); g.click("#next"); to(g, name)
    calls = lambda g, name: [a for c, a in g.evaluate("fake.log") if c == name]
    emit = lambda g, n, v=None: g.evaluate("([n, v]) => fake.emit(n, v)", [n, v])
    # No sideways scroll, nothing cut or outside its box, everything named, text strong enough
    LOOK = """() => { const bad = [], seen = e => e.checkVisibility() && !e.closest('.hide');
      for (const e of document.querySelectorAll('html,body,#screen,#over,footer,.rail,dialog[open]')) if (e.scrollWidth > e.clientWidth + 1) bad.push('sideways: ' + (e.id || e.tagName));
      const name = e => (e.getAttribute('aria-label') || (e.labels?.length ? e.labels[0].textContent : '') || (/^(BUTTON|SUMMARY|A)$/.test(e.tagName) ? e.textContent : '') || '').trim();
      for (const e of document.querySelectorAll('button,input,select,summary,a,[tabindex="0"],fieldset')) if (seen(e) && !name(e)) bad.push('no name: ' + e.outerHTML.slice(0, 90));
      for (const e of document.querySelectorAll('button')) if (seen(e) && (e.getBoundingClientRect().height < 30 || e.scrollWidth > e.clientWidth + 1)) bad.push('small or cut button: ' + e.textContent);
      const rgb = c => { const v = c.match(/[\\d.]+/g).map(Number); return v.length < 4 ? [...v, 1] : v; }, lum = c => { const f = c.slice(0, 3).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * f[0] + .7152 * f[1] + .0722 * f[2]; };
      for (const e of document.querySelectorAll('body *')) {
        if (!seen(e) || e.closest('svg') || e.closest(':disabled') || e.querySelector?.(':scope > input:disabled') || e.closest('label:has(:disabled)') || ![...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())) continue;
        let q = e, back = [0, 0, 0, 0]; while (q && back[3] === 0) { back = rgb(getComputedStyle(q).backgroundColor); q = q.parentElement; }
        const x = lum(rgb(getComputedStyle(e).color)), y = lum(back), k = (Math.max(x, y) + .05) / (Math.min(x, y) + .05); if (k < 4.5) bad.push(`contrast ${k.toFixed(1)}: ${e.textContent.slice(0, 40)}`);
        const r = e.getBoundingClientRect(); if (r.right > innerWidth + 1 || r.left < -1) bad.push('outside the window: ' + e.textContent.slice(0, 40));
      } return [...new Set(bad)]; }"""
    where = ""
    def shot(g, name, scroll=None):
        if scroll: g.locator(scroll).first.scroll_into_view_if_needed()
        g.wait_for_timeout(200); v = g.evaluate(LOOK); check(f"{name}{where}: nothing cut, all named, contrast", not v, str(v[:4])); g.screenshot(path=f"{out}/{name}{where}.png")

    # ---- every screen, at two sizes and in both colours
    for size, theme in () if sys.argv[2:] == ["paths"] else (((700, 500), "dark"), ((1280, 800), "dark"), ((1040, 760), "light")):
        where = f"-{size[0]}" + ("-light" if theme == "light" else "")
        g = page(size, theme, sticks=MANY); ready(g); shot(g, "01-welcome"); g.close()
        # make
        g = page(size, theme); nxt(g, "Stick"); ready(g); shot(g, "02-stick"); nxt(g, "Preset"); ready(g); shot(g, "03-preset"); g.check("[name=preset] >> nth=1"); nxt(g, "Contents"); shot(g, "04-contents")
        g.click("text=An area of your own"); m = g.locator("svg.world"); m.scroll_into_view_if_needed(); q = m.bounding_box(); g.mouse.move(q["x"] + q["width"] * .69, q["y"] + q["height"] * .33); g.mouse.down(); g.mouse.move(q["x"] + q["width"] * .75, q["y"] + q["height"] * .5, steps=4); g.mouse.up()
        shot(g, "05-area", "svg.world"); g.fill("form.line input >> nth=0", "My area"); g.click("text=Add area"); g.wait_for_selector("text=My area (own area)")
        g.evaluate("[...document.querySelectorAll('label.row')].find(e => e.textContent.includes('a million articles')).querySelector('input').click()"); g.wait_for_selector("#over:not([hidden])"); shot(g, "06-too-much")
        g.click("#over button"); g.wait_for_selector("#over", state="hidden"); nxt(g, "Check"); shot(g, "07-review", ".bad"); g.fill("#confirm", "bb11"); nxt(g, "Make"); emit(g, "progress", {"phase": "write", "done": 5e9, "total": 22e9, "what": "Wikipedia, the 50,000 top articles"}); shot(g, "08-make"); emit(g, "done"); to(g, "Done"); shot(g, "09-made"); g.close()
        # update
        g = page(size, theme); g.check("[value=update]"); nxt(g, "Stick"); ready(g); nxt(g, "On it now"); ready(g); shot(g, "10-found"); nxt(g, "Contents"); g.evaluate("document.querySelectorAll('details').forEach(d => { if (/Encyclopedia|No longer/.test(d.textContent)) d.open = true; })"); shot(g, "11-update-contents")
        g.evaluate("[...document.querySelectorAll('label.row')].find(e => e.textContent.includes('Arch Linux')).querySelector('input').click()"); nxt(g, "Changes"); g.wait_for_selector(".changes"); shot(g, "12-changes"); shot(g, "12b-changes-end", "text=What stays"); nxt(g, "Update"); emit(g, "progress", {"phase": "ask", "done": 0, "total": 0, "what": "Waiting for your permission to write to the stick"}); shot(g, "13-update"); emit(g, "done"); to(g, "Done"); shot(g, "14-updated"); g.close()
        # check
        g = page(size, theme); g.check("[value=check]"); nxt(g, "Stick"); ready(g); shot(g, "15-check-stick"); nxt(g, "Check"); emit(g, "progress", {"phase": "verify", "done": 5e9, "total": 22e9, "what": "docs/zim/wikipedia_en_top_nopic_2026-12.zim"}); shot(g, "16-check"); emit(g, "done", BAD); to(g, "Report"); shot(g, "17-report-bad"); shot(g, "17b-report-end", ".paths >> nth=-1"); g.close()
        g = page(size, theme); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", GOOD); to(g, "Report"); shot(g, "18-report-good"); g.close()
        g = page(size, theme, look_error="This stick has no DDayOS on it: manifest.json is missing."); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); g.wait_for_selector(".bad"); shot(g, "19-not-ddayos"); g.close()
    where = ""

    # ---- make
    g = page(sticks=MANY); nxt(g, "Stick"); g.wait_for_selector("text=New stick"); check("only usable sticks can be chosen", g.eval_on_selector_all("[name=stick]", "l => l.map(x => x.disabled)") == [False, True, True, False]); shot(g, "20-many-sticks"); g.check("[name=stick] >> nth=3"); nxt(g, "Preset"); ready(g); g.check("[name=preset] >> nth=0"); nxt(g, "Contents")
    g.fill("[type=search]", "aland"); check("search without accents", "Åland" in g.inner_text(".list")); g.fill("[type=search]", ""); nxt(g, "Check"); check("no erase without the serial number", g.is_disabled("#next")); g.fill("#confirm", "yy88"); g.press("#confirm", "Enter"); to(g, "Make")
    a = calls(g, "start")[0]; check("the right stick and selection are sent", a["stick"]["id"] == "d8" and a["selection"]["zoom"] == 13 and set(a["selection"]) == {"items", "regions", "world", "zoom", "saved_mib", "menu"}, str(a)[:200])
    g.click("#next"); g.click("dialog button:text-is('Stop')"); to(g, "Done"); check("stopping", title(g) == "Stopped"); g.click("#next"); to(g, "Check"); g.click("#back"); to(g, "Contents"); g.close()
    g = page(start_error="It is already working."); nxt(g, "Stick"); nxt(g, "Preset"); nxt(g, "Contents"); nxt(g, "Check"); g.fill("#confirm", "BB11"); g.click("#next"); g.wait_for_selector(".failed"); check("an error at the start is shown", "already working" in g.inner_text(".failed") and step(g) == "Check"); g.close()

    # ---- over the limit
    g = page(); nxt(g, "Stick"); nxt(g, "Preset"); ready(g); g.check("[name=preset] >> nth=1"); nxt(g, "Contents"); check("hidden while it fits", g.is_hidden("#over")); g.evaluate("for (const e of document.querySelectorAll('label.row')) if (/a million articles|medical articles, with/.test(e.textContent)) e.querySelector('input').click()")
    g.wait_for_selector("#over button"); check("Next is off over the limit", g.is_disabled("#next")); t = g.inner_text("#over"); check("the largest part is named first, with what it frees", "a million articles" in t.split("Frees")[0] and "Frees" in t, t[:200])
    g.focus("#over button"); n = 0
    while g.is_visible("#over") and n < 9: g.keyboard.press("Enter"); n += 1; g.wait_for_timeout(60)
    check("leaving out by keyboard until it fits", 0 < n < 9 and g.is_enabled("#next") and g.evaluate("document.activeElement.id") == "next", str(n)); check("the ticks follow", not g.evaluate("[...document.querySelectorAll('label.row')].find(e => e.textContent.includes('a million articles')).querySelector('input').checked")); g.close()

    # ---- the map
    g = page(); nxt(g, "Stick"); nxt(g, "Preset"); nxt(g, "Contents"); g.click("text=An area of your own"); m = g.locator("svg.world"); m.scroll_into_view_if_needed(); q = m.bounding_box(); X = lambda lon: q["x"] + 1 + (lon + 180) / 360 * (q["width"] - 2); Y = lambda lat: q["y"] + 1 + (85 - lat) / 145 * (q["height"] - 2)
    f = g.locator("form.line input"); sides = lambda: [f.nth(i).input_value() for i in range(1, 5)]; near = lambda v, w, d=.6: len(v) == 4 and all(x and abs(float(x) - y) <= d for x, y in zip(v, w)); says = lambda: g.inner_text(".says")
    def drag(a, z): g.mouse.move(X(a[0]), Y(a[1])); g.mouse.down(); g.mouse.move(X((a[0] + z[0]) / 2), Y((a[1] + z[1]) / 2)); g.mouse.move(X(z[0]), Y(z[1])); g.mouse.up()
    drag((68, 37), (97, 8)); check("drawing fills the fields", near(sides(), (68, 8, 97, 37)), str(sides())); check("the size is shown live, with the countries", re.search(r"About \d.*[GM]B\. Touches India", says()) is not None, says())
    drag((97, 8), (90, 20)); check("a corner changes the size", near(sides(), (68, 20, 90, 37)), str(sides())); drag((80, 30), (60, 20)); check("the inside moves it", near(sides(), (48, 10, 70, 27)), str(sides()))
    drag((59, 18), (-170, 18)); check("moving stops at 180 degrees", near(sides(), (-180, 10, -158, 27)), str(sides())); drag((-20, 60), (30, 40)); drag((5, 5), (5, 5)); check("a click keeps the box", near(sides(), (-20, 40, 30, 60)), str(sides()))
    drag((30, 40), (-40, 70)); check("a corner can be pulled across", near(sides(), (-40, 60, -20, 70)), str(sides()))
    f.nth(1).fill("68"); f.nth(2).fill("8"); f.nth(3).fill("97,5"); f.nth(4).fill("37"); check("typing moves the box", "97.5° east" in says(), says()); mb = g.evaluate("[boxInfo([68, 6, 97.5, 37]).mb, rel.regions.india.mb, boxInfo([-40, 20, -30, 30]).mb]"); check("estimates are plausible", mb[1] < mb[0] < 4 * mb[1] and mb[2] < 20, str(mb))
    m.focus(); g.keyboard.press("Delete"); check("Delete clears it", sides() == [""] * 4 and "No box" in says()); g.keyboard.press("ArrowRight"); check("a first arrow key makes a box", near(sides(), (-10, 2.5, 10, 22.5)), str(sides())); g.keyboard.press("ArrowRight"); g.keyboard.press("ArrowUp"); g.keyboard.press("Shift+ArrowRight"); g.keyboard.press("Shift+ArrowDown")
    check("arrows move, Shift and arrows resize", near(sides(), (-9, 2.5, 12, 23.5), .01), str(sides())); [g.keyboard.press("+") for _ in range(9)]; check("looking closer stops", g.get_attribute("svg.world", "viewBox").split()[2] == "22.5"); g.keyboard.press("ArrowLeft"); check("steps are finer when close", near(sides(), (-9.1, 2.5, 11.9, 23.5), .01), str(sides())); shot(g, "21-area-close", "svg.world")
    [g.keyboard.press("-") for _ in range(9)]; [g.keyboard.press("ArrowRight") for _ in range(200)]; check("the keyboard stops at 180 too", float(sides()[2]) == 180, str(sides())); g.wait_for_timeout(700); check("one spoken message", "180° east" in g.text_content(".area [role=status]"), g.text_content(".area [role=status]"))
    g.keyboard.press("Tab"); check("Tab leaves the map", g.evaluate("document.activeElement.tagName") == "BUTTON"); alert = lambda: g.inner_text(".in > .no")
    def add(name, *v): [f.nth(i).fill(x) for i, x in enumerate((name, *v))]; g.click("text=Add area"); return alert()
    check("across 180 degrees is refused in plain words", "180 degree line" in add("Fiji", "177", "-20", "-178", "-15")); check("huge numbers refused", add("A", "1e400", "0", "9999", "1") != "" and add("A", "-181", "0", "5", "5") != ""); check("a name is needed", "name" in add("", "1", "1", "2", "2") and "name" in add("a=b,c", "1", "1", "2", "2") and "name" in add("World", "1", "1", "2", "2")); check("the wrong field gets the focus", g.evaluate("document.activeElement.maxLength") == 60)
    check("a good area is added", add("<b>Home</b>", "1", "1", "2", "2") == "" and "<b>Home</b> (own area)" in g.inner_text(".list")); check("the same name twice is refused", "already" in add("b home b", "1", "1", "2", "2")); check("and marked on the map", "M1 -1H2V-2H1z" in g.get_attribute(".chosen", "d")); g.close()
    g = page(touch=True); nxt(g, "Stick"); nxt(g, "Preset"); nxt(g, "Contents"); g.click("text=An area of your own"); m = g.locator("svg.world"); m.scroll_into_view_if_needed(); q = m.bounding_box(); c = g.context.new_cdp_session(g)
    for kind, pt in (("touchStart", (10, 50)), ("touchMove", (20, 45)), ("touchMove", (40, 30)), ("touchEnd", None)): c.send("Input.dispatchTouchEvent", {"type": kind, "touchPoints": [{"x": X(pt[0]), "y": Y(pt[1])}] if pt else []})
    f = g.locator("form.line input"); check("drawing by touch", near(sides(), (10, 30, 40, 50)), str(sides())); g.close()

    # ---- a selection as a file
    def preset(**k): g = page(**k); nxt(g, "Stick"); nxt(g, "Preset"); ready(g); return g
    def load(g, text): g.set_input_files("[type=file]", {"name": "s.json", "mimeType": "application/json", "buffer": text.encode() if isinstance(text, str) else text})
    g = preset(); g.check("[name=preset] >> nth=0"); nxt(g, "Contents"); g.fill("[type=search]", "nepal"); g.click(".list input"); nxt(g, "Check"); g.click("text=Save this selection"); g.wait_for_selector("text=Saved as"); saved = g.evaluate("fake.saved"); s = json.loads(saved); check("the stick is not in the file", "AA00" not in saved and set(s["selection"]) == {"items", "regions", "world", "zoom", "saved_mib", "menu"}); shot(g, "22-saved", ".file"); g.close()
    g = preset(); load(g, saved); to(g, "Contents"); check("the selection comes back", g.evaluate("pick") == s["selection"]); check("the stick stays the chosen one", g.evaluate("stick.id") == "d9"); g.close()
    def file(**k): return json.dumps({**s, "selection": {**s["selection"], **k}})
    refuse = {"broken JSON": saved[:-9], "empty file": "", "a list": "[]", "null": "null", "a number": "7", "no kind": json.dumps({**s, "kind": 1}), "format as text": json.dumps({**s, "format": "1"}), "format true": json.dumps({**s, "format": True}), "format 1.5": json.dumps({**s, "format": 1.5}), "newer format": json.dumps({**s, "format": 2}), "no selection": json.dumps({**s, "selection": []}),
        "items as text": file(items="wikipedia"), "items with numbers": file(items=[1, {}]), "items null": file(items=None), "too many items": file(items=["x"] * 3000), "a very long item": file(items=["x" * 300]), "maps as an object": file(regions={"0": "india"}), "world as text": file(world="yes"), "zoom as text": file(zoom="14"), "zoom 99": file(zoom=99), "zoom 1e400": saved.replace('"zoom":13', '"zoom":1e400'), "zoom negative": file(zoom=-1),
        "saved area huge": file(saved_mib=10**18), "saved area odd": file(saved_mib=1000), "saved area negative": file(saved_mib=-1024), "unknown menu": file(menu="<b>"), "menu __proto__": file(menu="__proto__"), "selection only through __proto__": '{"kind":"DDayOS selection","format":1,"__proto__":' + json.dumps({"selection": s["selection"]}) + "}", "a huge file": " " * 300_000 + saved, "deep nesting": "[" * 100_000, "not text": bytes(range(256)) * 9}
    g = preset(); before = g.evaluate("JSON.stringify(pick)"); wrong = []
    for n, t in refuse.items():
        g.evaluate("document.querySelector('.file .no').textContent = ''"); load(g, t); until(g, "document.querySelector('.file .no')?.textContent || document.querySelector('#steps [aria-current]').textContent !== 'Preset'")
        if step(g) != "Preset": wrong.append(n + ": taken"); g.close(); g = preset(); continue
        e = g.inner_text(".file .no"); wrong.append(f"{n}: {e}") if not re.search(r"^(This file|Something is wrong)[^{}]*\.$", e) or g.evaluate("JSON.stringify(pick)") != before else None
    check(f"{len(refuse)} wrong files are refused and change nothing", not wrong, str(wrong)); load(g, json.dumps({**s, "format": 2})); g.wait_for_selector("text=newer wizard"); shot(g, "23-wrong-file", ".file .no"); g.close()
    odd = json.loads(file(items=["__proto__", "constructor", "<img src=x onerror=alert(1)>", "wikipedia_en_top_nopic_2020-01", "zimgit-water_en_2024-08", "zimgit-water_en_2024-08", "\u202eevil\n" + "y" * 100], regions=["__proto__", "constructor", "india", "india", "Home=1,2,3,4", "home=5,6,7,8", "Fiji=177,-20,-178,-15", "Big=1,2,3,1e400", "Hex=0x1,2,3,4", "India=1,2,3,4", "World=1,2,3,4", "Five=1,2,3,4,5", "<i>Hut</i>=1,1,2,2"], stick={"id": "d1"}, __proto__={"menu": "limine"}))
    odd["stick"] = {"id": "PhysicalDrive0"}; odd["job"] = "update"; g = preset(); load(g, json.dumps(odd)); to(g, "Contents"); k = g.evaluate("pick")
    check("only what the release has is taken", k["items"] == ["wikipedia_en_top_nopic_2026-12", "zimgit-water_en_2024-08"] and k["regions"] == ["india", "Home=1,2,3,4", "<i>Hut</i>=1,1,2,2"] and set(k) == {"items", "regions", "world", "zoom", "saved_mib", "menu"}, str(k)); t = g.inner_text("#screen")
    check("and the person is told", all(x in t for x in ("4 items are not in this release", "<img src=x onerror=alert(1)>", "newer edition", "9 map areas are", "ignored", "stick")), t[:900]); check("a file never sets the stick or the job", g.evaluate("[stick.id, job, ({}).menu]") == ["d9", "make", None]); check("no element from a file", g.locator("#screen img, #screen i:not(.bar i)").count() == 0); shot(g, "24-odd-file"); g.close()
    g = preset(); load(g, file(menu="limine")); g.wait_for_selector("dialog[open]"); shot(g, "25-limine-from-file"); g.keyboard.press("Escape"); to(g, "Contents"); check("Limine from a file asks first", g.evaluate("pick.menu") == "grub"); g.close()
    g = preset(); load(g, file(items=[i["id"] for i in ITEMS])); g.wait_for_selector("#over button"); check("a file that is too large for the stick shows what can go", g.is_disabled("#next")); g.close()

    # ---- update
    g = page(sticks=MANY); g.check("[value=update]"); nxt(g, "Stick"); g.wait_for_selector("text=New stick"); check("a stick without a folder says what to do", "Open the stick once" in g.inner_text("label:has-text('New stick')") and g.is_disabled("[name=stick] >> nth=3")); nxt(g, "On it now"); ready(g); g.close()
    g = page(); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); ready(g); t = g.inner_text("#screen"); check("shows version, items and maps", "2026.06.01, made 2 June 2026" in t and "India" in t and "1 June 2026" in t and "Newest release\n2026.12.24" in t, t[:400]); nxt(g, "Contents"); check("maps are left alone, and it says so", not g.locator("[type=search]").count() and "The maps, the boot menu" in g.inner_text("#screen")); check("the bar counts what is on the stick", "2.9 GB free" in g.inner_text("#sum"), g.inner_text("#sum"))
    k = g.evaluate("pick"); check("starts with everything that is there, in the new edition", "wikipedia_en_top_nopic_2026-12" in k["items"] and "old-guide" in k["items"] and len(k["items"]) == len(FOUND["items"]), str(k)[:300])
    g.evaluate("for (const e of document.querySelectorAll('label.row')) if (/Knots|Army survival|Map reading/.test(e.textContent)) e.querySelector('input').click()"); nxt(g, "Changes"); g.wait_for_selector(".changes"); t = g.inner_text("#screen")
    check("says what is added, replaced, deleted and kept", all(x in t for x in ("Added", "Army survival manual", "Replaced", "2026-02 becomes", "Deleted", "Knots", "part that starts a PC", "Programs, pages", "my-files", "encrypted area")), t); check("says what must go first", "deleted before the new one" in t and "50,000" in t.split("If the update stops")[0], t[:600])
    ready(g); g.click("#next"); to(g, "Update"); a = calls(g, "start_update")[0]; check("the plan and stick are sent as they were shown", a["stick"]["id"] == "d9" and a["plan"] == g.evaluate("plan") and any(c["kind"] == "remove" for c in a["plan"]["changes"])); check("commands get the agreed fields", set(calls(g, "plan_update")[0]) == {"found", "wanted"} and {**calls(g, "plan_update")[0]["found"], **FOUND} == calls(g, "plan_update")[0]["found"] and set(calls(g, "look")[0]) == {"stick", "checked"})
    emit(g, "failed", {"message": "The stick was pulled out.", "stopped": False}); to(g, "Done"); check("a failure is shown", "pulled out" in g.inner_text(".bad")); g.click("#next"); to(g, "On it now"); ready(g); check("trying again looks at the stick again and keeps the choices", len(calls(g, "look")) == 2 and "army-survival-manual" in g.evaluate("pick.items")); g.close()
    g = page(problem="The new parts do not fit on this stick. 1.2 GB are missing."); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); nxt(g, "Contents"); nxt(g, "Changes"); g.wait_for_selector(".bad"); check("a plan with a problem cannot be started", g.is_disabled("#next") and "do not fit" in g.inner_text(".bad")); shot(g, "26-update-problem"); g.close()
    same = {**FOUND, "version": RELEASE["version"], "items": [on(i) for i in std]}; g = page(found=same); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); nxt(g, "Contents"); nxt(g, "Changes"); g.wait_for_selector("text=Nothing. This stick"); ready(g); shot(g, "27-nothing-new"); g.click("#next"); to(g, "Check"); check("nothing to do offers a check", len(calls(g, "start_check")) == 1); emit(g, "done", GOOD); to(g, "Report"); g.close()
    half = {**FOUND, "version": "", "begun": ["zimgit-knots_en_2024-08", "lfm2.5-1.2b", "gone"], "items": FOUND["items"][:3] + [{**on("zimgit-knots_en_2024-08"), "size": 0}]}; g = page(found=half); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); ready(g); t = g.inner_text("#screen"); check("an update that was stopped is taken up again", "did not finish" in t and "version not known" in t and g.evaluate("pick.items") == ["zimgit-knots_en_2024-08", "lfm2.5-1.2b"], t[:300]); check("a listed file that is gone is named", "Not on the stick now" in g.evaluate("document.querySelector('#screen').textContent")); shot(g, "29-go-on")
    nxt(g, "Contents"); nxt(g, "Changes"); nxt(g, "Update"); emit(g, "progress", {"phase": "note", "done": 0, "total": 0, "what": "docs/x.html is not as it was put on the stick, so it was left alone."}); emit(g, "progress", {"phase": "boot", "done": 1e9, "total": 2e9, "what": "the DDayOS system. Do not pull the stick out: until this is done, no PC can start from it"}); 
    def pace(what):
        for k in range(14): emit(g, "progress", {"phase": "update", "done": 1e8 * (k + 1), "total": 9e9, "what": what}); g.wait_for_timeout(15)
        return g.inner_text("#left")
    check("the time left is shown, but not while an old file is read", "left in this part" in pace("Knots") and pace("Knots: looking whether it was changed, before it is replaced or deleted (40%)") == ""); emit(g, "progress", {"phase": "boot", "done": 1e9, "total": 2e9, "what": "x"})
    check("a note does not replace the step", g.inner_text("#phase") == "Writing the part that starts a PC"); emit(g, "done"); to(g, "Done"); check("with notes it does not claim that all is up to date", title(g) == "The update is done" and "Read the notes" in g.inner_text("#screen")); check("notes are shown at the end", "Please note" in g.inner_text("#screen") and "docs/x.html" in g.inner_text("#screen")); shot(g, "30-updated-notes"); g.close()
    evil = {**FOUND, "version": "<b>1</b>", "items": [{"id": "__proto__", "title": "<img src=x onerror=alert(1)>", "version": "<i>", "size": 5}], "maps": [{"title": "__proto__", "date": "<b>", "size": 5}]}; g = page(found=evil); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); ready(g); nxt(g, "Contents"); nxt(g, "Changes"); g.wait_for_selector(".changes"); check("markup from a stick stays text", g.locator("#screen img, #screen b").count() == 0); g.close()

    # ---- check
    n = ["The project signs with a new key: The first key was lost.", "<b>This release is over a year old</b>"]; g = page(release={**RELEASE, "notes": n}); g.wait_for_selector("#screen .warn >> text=new key"); seen = lambda: all(x in g.inner_text("#screen") for x in n)
    check("warnings about the release are shown, as plain text", seen() and g.locator("#screen b >> text=over a year").count() == 0); g.check("[value=update]"); g.wait_for_timeout(100); check("the warnings stay when another job is chosen", seen())
    g = page(load_error="The internet cannot be reached."); g.wait_for_selector(".bad"); check("no release list: making is off, with the reason", g.is_disabled("#next") and "cannot be reached" in g.inner_text(".bad")); shot(g, "28-offline"); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", BAD); to(g, "Report"); t = g.inner_text("#screen")
    check("a check works offline, and names every kind of trouble", all(x in t for x in ("3 missing, 1 damaged", "Missing: 3", "cannot bring back maps", "docs/zim/water.zim", "Damaged: 1", "Not from DDayOS: 621", "and 121 more", "not as it was written")), t[:500]); check("a report without the list leads to the start", (g.click("#next"), step(g))[1] == "Welcome"); g.evaluate("fake.online = true"); g.click("text=Try again"); ready(g); check("trying again loads the list", True); g.close()
    g = page(); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); g.click("#next"); g.wait_for_selector("dialog[open]"); check("stopping a check says nothing changed", "Nothing on the stick was changed" in g.inner_text("dialog")); g.click("dialog >> text=Go on"); check("and can go on", step(g) == "Check" and not calls(g, "stop")); emit(g, "closing"); g.wait_for_selector("dialog[open]"); emit(g, "done", {**GOOD, "unlisted": ["my notes.txt"]}); to(g, "Report"); check("finishing closes the question; own files are no fault", not g.locator("dialog[open]").count() and title(g) == "The stick is in order" and "my notes.txt" in g.inner_text("#screen")); g.close()
    g = page(); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", BAD); to(g, "Report"); g.click("#next"); to(g, "On it now"); ready(g); check("from a bad report to the update", len(calls(g, "look")) == 1); g.close()
    g = page(found=same); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", BAD); to(g, "Report"); g.click("#next"); to(g, "On it now"); nxt(g, "Contents"); nxt(g, "Changes"); g.wait_for_selector(".changes"); shot(g, "31-repair"); nxt(g, "Update"); k = {c["id"]: c["kind"] for c in calls(g, "start_update")[0]["plan"]["changes"]}; check("a repair writes programs and boot part again, in the same version", k["boot"] == "boot" and k["programs"] == "programs"); check("the report goes back whole, and the plan knows which files are damaged", calls(g, "look")[-1]["checked"] == BAD and calls(g, "plan_update")[-1]["found"].get("damaged") == BAD["damaged"]); g.close()
    g = page(); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", {**GOOD, "boot": "not checked: The system does not show the boot partition."}); to(g, "Report"); check("not checked is not a fault, but the stick is not called in order either", title(g) == "All files are right" and "was not checked" in g.inner_text("#screen")); shot(g, "32-boot-not-checked"); g.click("text=Check this part too"); to(g, "Check"); check("only that part is read then", calls(g, "start_check")[1].get("onlyBoot") is True); emit(g, "done", {"good": 0, "missing": [], "damaged": [], "unlisted": [], "boot": "damaged: No PC can start from it."}); to(g, "Report"); t = g.inner_text("#screen"); check("both results together", "1312 files are right" in t and "No PC can start" in t and "wrong" in title(g), t); g.close()

    # ---- the second part of a check does not work: what the first part found stays, with the way to a repair
    g = page(found=same); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", {**BAD, "boot": "not checked: x"}); to(g, "Report"); g.click("text=Check this part too"); to(g, "Check"); emit(g, "failed", {"message": "Permission was not given. Nothing was written.", "stopped": False}); to(g, "Report"); t = g.inner_text("#screen")
    check("a No to the permission keeps the report", "Permission was not given" in t and "3 missing, 1 damaged" in t and "very-long-name" in t and "was not checked" in t, t[:300]); shot(g, "34-no-permission")
    g.click("text=Check this part too"); to(g, "Check"); g.click("#next"); g.click("dialog button:text-is('Stop')"); to(g, "Report"); check("stopping it too", "You stopped it" in g.inner_text("#screen") and "3 missing, 1 damaged" in g.inner_text("#screen"))
    g.evaluate("fake.F.start_error = 'It is already working.'"); g.click("text=Check this part too"); g.wait_for_selector(".failed"); check("and when it does not even begin", "already working" in g.inner_text(".failed") and "3 missing, 1 damaged" in g.inner_text("#screen")); g.evaluate("fake.F.start_error = ''"); g.click("#next"); to(g, "On it now"); ready(g); check("the repair still knows the damage", calls(g, "look")[-1]["checked"]["damaged"] == BAD["damaged"]); g.close()
    g = page(); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); nxt(g, "Contents"); nxt(g, "Changes"); nxt(g, "Update"); emit(g, "progress", {"phase": "note", "done": 0, "total": 0, "what": "a note"}); emit(g, "done"); to(g, "Done"); g.evaluate("fake.F.start_error = 'It is already working.'"); g.click("button:text-is('Check the whole stick')"); g.wait_for_selector(".failed"); check("a check that does not begin after an update leads back to its end", step(g) == "Done" and title(g) == "The update is done" and "a note" in g.inner_text("#screen")); g.close()

    # ---- an update that stopped, and whose choices are taken back: the rest on the stick can be cleared
    for begun in ([on("zimgit-knots_en_2024-08")["id"]], []):
        g = page(found={**same, "begun": begun, "unfinished": True, "waiting": 3 * 10**10, "free": 4 * 10**10, "items": [on("zimgit-knots_en_2024-08")]}); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); ready(g); t = g.inner_text("#screen"); check("what waits on the stick is not called free", "10.0 GB, and 30.0 GB more" in t and "did not finish" in t, t[:400]); nxt(g, "Contents"); nxt(g, "Changes"); g.wait_for_selector("text=30.0 GB of its downloads"); shot(g, "35-tidy-up") if begun else None; nxt(g, "Update")
        check("the tidying is started, with a plan that changes nothing", all(c["kind"] == "keep" for c in calls(g, "start_update")[0]["plan"]["changes"])); emit(g, "done"); to(g, "Done"); check("and it claims no more than that", title(g) == "The stick is tidied up"); g.close()

    # ---- a repair names every file whose present content is lost
    g = page(found=same); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", {**GOOD, "damaged": ["START-HERE.html", "guides/<b>water</b>.html"]}); to(g, "Report"); g.click("#next"); to(g, "On it now"); nxt(g, "Contents"); nxt(g, "Changes"); g.wait_for_selector(".paths"); t = g.inner_text("#screen")
    check("the files a repair replaces are named before it starts", "START-HERE.html" in t and "guides/<b>water</b>.html" in t and "2 files are damaged" in t and "my-files first" in t, t[:500]); shot(g, "36-repair-names"); g.close()

    # ---- the page before erasing shows what is on the stick now, not what was there when it was chosen
    g = page(); nxt(g, "Stick"); nxt(g, "Preset"); nxt(g, "Contents"); g.evaluate("fake.F.sticks = [{ ...fake.F.sticks[0], holds: 'PHOTOS (exFAT)' }]"); nxt(g, "Check"); g.wait_for_selector("#confirm"); check("what came onto the stick meanwhile is shown before it is erased", "PHOTOS" in g.inner_text("#screen")); g.fill("#confirm", "bb11"); nxt(g, "Make"); check("and the yes is for that", calls(g, "start")[0]["stick"]["holds"] == "PHOTOS (exFAT)")
    emit(g, "failed", {"message": "x", "stopped": False}); to(g, "Done"); g.evaluate("s => { fake.F.sticks = [s]; }", {**ONE[0], "serial": "CC22DD33"}); g.click("#next"); to(g, "Check"); g.wait_for_selector(".bad"); check("another stick in its place cannot be erased", "not in its place any more" in g.inner_text(".bad") and not g.locator("#confirm").count()); shot(g, "37-gone"); g.close()

    # ---- another stick comes into the place of the first one: its choices and its damage do not count for the new one
    A, B = ONE[0], {**ONE[0], "serial": "CC22DD33", "name": "Second stick"}; few = {**same, "volume": "a", "items": same["items"][:2]}; many = {**same, "volume": "b"}; knots = "zimgit-knots_en_2024-08"
    def swap(g, s): g.evaluate("s => { fake.F.sticks = [s]; }", s); until(g, "s => stick?.serial === s", s["serial"])
    def back(g, name): g.click("#back"); to(g, name); ready(g)
    def contents_of(g): ready(g); g.click("#next"); to(g, "On it now"); ready(g); nxt(g, "Contents"); nxt(g, "Changes"); return calls(g, "plan_update")[-1]
    g = page(on={A["serial"]: few, B["serial"]: many}); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); nxt(g, "Contents"); back(g, "On it now"); back(g, "Stick"); swap(g, B); a = contents_of(g)
    check("a second stick starts with all of its own documents ticked", a["found"]["volume"] == "b" and set(a["wanted"]) == {i["id"] for i in many["items"]}, str(a["wanted"])); g.wait_for_selector("text=Nothing. This stick"); check("so nothing of it is deleted", "Deleted" not in g.inner_text("#screen")); g.close()
    g = page(on={A["serial"]: few, B["serial"]: many}); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", {**BAD, "volume": "a"}); to(g, "Report"); g.click("#next"); to(g, "On it now"); ready(g); check("the damage of the first stick is known for the first", calls(g, "look")[-1]["checked"]["damaged"] == BAD["damaged"]); back(g, "Stick"); swap(g, B); a = contents_of(g)
    check("the damage of the first stick is not repaired on the second", calls(g, "look")[-1]["checked"] is None and a["found"]["damaged"] == [] and g.evaluate("plan.changes.every(c => c.kind === 'keep')"), str(g.evaluate("plan.changes"))[:300]); g.close()
    g = page(on={A["serial"]: few}); g.check("[value=update]"); nxt(g, "Stick"); nxt(g, "On it now"); nxt(g, "Contents"); g.evaluate("id => ticks.get(id).click()", few["items"][0]["id"]); back(g, "On it now"); back(g, "Stick"); g.evaluate("f => { fake.F.on.AA00BB11 = f; }", {**few, "items": same["items"][:4]}); a = contents_of(g)
    check("the same stick keeps its choices, and what came onto it meanwhile stays", set(a["wanted"]) == {i["id"] for i in same["items"][1:4]}, str(a["wanted"])); back(g, "Contents"); back(g, "On it now"); g.evaluate("f => { fake.F.on.AA00BB11 = f; }", {**many, "volume": "c"}); back(g, "Stick"); ready(g); g.click("#next"); to(g, "On it now"); ready(g)
    check("a twin with the same serial number is another stick, and that is said", "not the stick that was here before" in g.inner_text("#screen") and len(g.evaluate("pick.items")) == len(many["items"])); shot(g, "33-another-stick"); g.close()
    g = page(found=same, changed=["models/x.gguf"]); g.check("[value=check]"); nxt(g, "Stick"); nxt(g, "Check"); emit(g, "done", BAD); to(g, "Report"); g.click("#next"); to(g, "On it now"); ready(g); check("files that changed after the check are named", "Since the check, 1 file was changed or replaced: models/x.gguf" in g.inner_text("#screen")); g.close()

    # ---- keyboard only: every path from start to end, without the mouse
    def tab(g, want, most=90):
        for _ in range(most):
            if g.evaluate("w => { const e = document.activeElement; return e.id === w || e.value === w || e.textContent.startsWith(w); }", want): return True
            g.keyboard.press("Tab")
        return False
    def press(g, name): ready(g); ok = tab(g, "next"); g.keyboard.press("Enter"); to(g, name); return ok
    g = page(); ready(g); ok = press(g, "Stick") and press(g, "Preset"); ready(g); ok = ok and press(g, "Contents"); ok = ok and tab(g, "An area of your own"); g.keyboard.press("Enter"); g.wait_for_selector("svg.world"); g.keyboard.press("Tab"); ok = ok and g.evaluate("document.activeElement.classList.contains('world')")
    g.keyboard.press("ArrowUp"); [g.keyboard.press("Tab") for _ in range(9) if g.evaluate("document.activeElement.maxLength") != 60]; g.keyboard.type("Test"); g.keyboard.press("Enter"); ok = ok and "Test (own area)" in g.inner_text(".list"); ok = ok and tab(g, "next", 200); g.keyboard.press("Enter"); to(g, "Check"); g.keyboard.type("bb11"); g.keyboard.press("Enter"); to(g, "Make"); check("keyboard only: make a stick, with an area", ok)
    for value, path in (("update", ("Stick", "On it now", "Contents", "Changes")), ("check", ("Stick",))):
        g.close(); g = page(); ready(g); tab(g, "make"); g.keyboard.press("ArrowDown"); g.keyboard.press("ArrowDown") if value == "check" else None; ok = g.evaluate("document.activeElement.value") == value
        for x in path: ready(g); g.focus("#screen"); ok = tab(g, "next") and ok; g.keyboard.press("Enter"); to(g, x)
        ready(g); ok = tab(g, "next") and ok; g.keyboard.press("Enter"); g.wait_for_selector("#phase"); check(f"keyboard only: {value} a stick", ok)
    g.close()
    check("nothing asked outside this PC", not outside, str(outside)); check("no page errors, nothing refused by the policy", not errs, str(errs[:4])); b.close()
print("FAILED: " + ", ".join(bad) if bad else "ALL PASS"); sys.exit(bool(bad))
