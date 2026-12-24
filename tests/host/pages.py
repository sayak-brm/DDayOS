"""Open every DDayOS page in installed Chrome at several widths, dark and light. usage: pages.py URL OUT_DIR [map place]
Fails on sideways scrolling, script errors, missing files, requests that leave this PC, small touch targets, or light mode as default."""
import os, sys
from concurrent.futures import ThreadPoolExecutor
from playwright.sync_api import sync_playwright
url, out = sys.argv[1:3]; place = sys.argv[3] if len(sys.argv) > 3 else "Delhi"; os.makedirs(out, exist_ok=True); sys.stdout.reconfigure(encoding="utf8")
G = "pages/survival/"; PAGES = {"chat": "", "map": "map.html", "guides": G + "index.html", "cards": G + "cards.html", "radio": G + "radio.html", "pfa": G + "pfa.html", "phrases": G + "phrases.html", "checklists": G + "checklists.html", "supplies": G + "supplies.html", "recovery": "pages/disk-recovery.html"}
SMALL = """() => [...document.querySelectorAll('button,.go,select,input:not([type=checkbox])')].filter(e => e.offsetParent && e.getBoundingClientRect().height < 30 && !e.closest('.maplibregl-ctrl')).map(e => e.textContent.trim().slice(0, 30) || e.id)"""
def settle(g):   # the pages forbid eval, which wait_for_function needs
    for _ in range(150):
        if g.evaluate("!!globalThis.dday && dday.loaded()"): return
        g.wait_for_timeout(200)
def width(w):
    bad = []
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome", headless=True, args=["--use-angle=default"]); c = b.new_context(viewport={"width": w, "height": 740 if w < 700 else 860}, permissions=["clipboard-read", "clipboard-write"])
        for name, path in PAGES.items():
            g = c.new_page(); at = f"{name} at {w}"
            g.on("console", lambda m: bad.append(f"{at}: {m.type} {m.text[:160]}") if m.type == "error" else None); g.on("pageerror", lambda e: bad.append(f"{at}: script error {e}"))
            g.on("response", lambda r: bad.append(f"{at}: {r.status} {r.url[-60:]}") if r.status >= 400 else None)
            g.on("request", lambda r: None if r.url.startswith((url[:17], "data:", "blob:")) else bad.append(f"{at}: outside request {r.url}"))
            g.goto(url + path); g.wait_for_timeout(500)
            if g.evaluate("document.documentElement.dataset.theme") != "dark": bad.append(f"{at}: not dark by default")
            if name == "map":
                settle(g); g.fill("#q", place); g.wait_for_selector("#hits li[aria-selected]"); g.press("#q", "Enter"); g.wait_for_timeout(300); settle(g); g.wait_for_timeout(700)
                n = g.evaluate("dday.queryRenderedFeatures().length"); print(f"map at {w}: {n} things drawn at zoom {g.evaluate('dday.getZoom()')}, {g.inner_text('#where')}")
                if n < 100: bad.append(f"{at}: the map is nearly empty")
            over = g.evaluate("document.documentElement.scrollWidth - innerWidth"); inner = g.evaluate("[...document.querySelectorAll('.page,#log,main')].some(e => e.scrollWidth > e.clientWidth + 1)")
            if over > 0 or inner: bad.append(f"{at}: scrolls sideways")
            s = g.evaluate(SMALL)
            if s: bad.append(f"{at}: small targets {s[:4]}")
            g.screenshot(path=f"{out}/{name}-{w}.png")
            if name in ("chat", "map", "cards") and w in (390, 1280):
                g.evaluate("document.querySelector('[data-theme-button]').click()"); g.wait_for_timeout(1500 if name == "map" else 300)
                if g.evaluate("document.documentElement.dataset.theme") != "light": bad.append(f"{at}: light mode does not switch on")
                g.screenshot(path=f"{out}/{name}-{w}-light.png"); g.evaluate("document.querySelector('[data-theme-button]').click()")
            if name == "chat":
                g.click("#shelfbutton"); g.wait_for_timeout(400); g.screenshot(path=f"{out}/widgets-{w}.png"); g.keyboard.press("Escape"); g.click("#settings"); g.wait_for_timeout(250); g.screenshot(path=f"{out}/settings-{w}.png"); g.click("#close")
            if name == "phrases": g.click(".phrases button"); g.wait_for_timeout(200); g.screenshot(path=f"{out}/phrase-{w}.png")
            if name == "supplies":
                g.fill(".fields input", "Water 5 L"); g.fill("input[type=date]", "2020-01-01"); g.click(".fields .main"); g.reload(); g.wait_for_timeout(300)
                if "1 expired" not in g.inner_text("#app"): bad.append(f"{at}: the list was not kept")
            g.close()
        b.close()
    return bad
with ThreadPoolExecutor(4) as ex: bad = sum(ex.map(width, (360, 390, 820, 1280, 1920)), [])
print("\n".join(sorted(set(bad))) or "ALL PASS"); sys.exit(bool(bad))
