"""Check the phrasebook in installed Chrome: every language has every phrase, the right lang and dir, and fits. usage: phrases.py PAGE_URL OUT_DIR
PAGE_URL is survival/phrases.html as made by tools/make_guides.py, from file:// or from the program. Looks and wording need a person."""
import os, re, sys
from concurrent.futures import ThreadPoolExecutor
from playwright.sync_api import sync_playwright
url, out = sys.argv[1:3]; os.makedirs(out, exist_ok=True); sys.stdout.reconfigure(encoding="utf8"); bad = []
GROUPS = [9, 12, 8, 6, 8]; SCALES = {20: 11, 42: 10}   # phrases per group; phrase number: how many numbers to point at
# language: (lang attribute, letters every phrase must have, one of them)
SCRIPT = {"ar": ("ar", "\u0600-\u06ff"), "bn": ("bn", "\u0980-\u09ff"), "zh": ("zh-Hans", "\u4e00-\u9fff"), "en": ("en", "A-Za-z"), "fr": ("fr", "A-Za-zÀ-ÿ"), "gu": ("gu", "\u0a80-\u0aff"), "hi": ("hi", "\u0900-\u097f"),
    "id": ("id", "A-Za-z"), "kn": ("kn", "\u0c80-\u0cff"), "ml": ("ml", "\u0d00-\u0d7f"), "mr": ("mr", "\u0900-\u097f"), "or": ("or", "\u0b00-\u0b7f"), "pt": ("pt", "A-Za-zÀ-ÿ"), "es": ("es", "A-Za-zÀ-ÿ"), "ta": ("ta", "\u0b80-\u0bff"), "te": ("te", "\u0c00-\u0c7f"), "ur": ("ur", "\u0600-\u06ff")}
def check(ok, what): None if ok else bad.append(what)
def width(w):
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome", headless=True)
        g = b.new_page(viewport={"width": w, "height": 740}); g.on("pageerror", lambda e: bad.append(f"script error {e}")); g.on("request", lambda r: check(r.url.split("/")[2] == url.split("/")[2], f"outside request {r.url}")); g.goto(url)
        show = g.locator("select").nth(1); have = show.locator("option").evaluate_all("l => l.map(o => o.value)")
        check(sorted(have) == sorted(SCRIPT), f"languages: {have}"); check("No native speaker" in g.inner_text(".unchecked"), "the warning is missing")
        for l in have:
            show.select_option(l); at = f"{l} at {w}"; lang, letters = SCRIPT[l]; d = "rtl" if l in ("ar", "ur") else "ltr"
            check(g.evaluate("[...document.querySelectorAll('.phrases')].map(e => e.children.length)") == GROUPS, f"{at}: number of phrases")
            t = g.evaluate("[...document.querySelectorAll('.phrases b')].map(e => [e.textContent, e.lang, e.dir])")
            for i, (s, la, di) in enumerate(t):
                check((la, di) == (lang, d), f"{at}: phrase {i} has lang {la}, dir {di}"); check(re.search(f"[{letters}]", s), f"{at}: phrase {i} is empty or in the wrong script: {s!r}")
                check(re.findall(r"\d+", s) == (["0", "10"] if i == 20 else []), f"{at}: phrase {i} has the wrong numbers")
            check(len({s for s, *_ in t}) == sum(GROUPS), f"{at}: a phrase is there twice")
            check(g.evaluate("document.documentElement.scrollWidth <= innerWidth && document.querySelector('.page').scrollWidth <= document.querySelector('.page').clientWidth + 1"), f"{at}: scrolls sideways")
            g.screenshot(path=f"{out}/list-{l}-{w}.png")
            for i in range(sum(GROUPS)):
                g.locator(".phrases button").nth(i).click(); r = g.evaluate("(() => { const d = document.querySelector('dialog'), h = d.querySelector('.huge'); return [d.scrollWidth <= d.clientWidth + 1, h.textContent, h.lang, h.dir, d.querySelectorAll('.scale b').length] })()")
                check(r == [True, t[i][0], lang, d, SCALES.get(i, 0)], f"{at}: large card {i}: {r}")
                if i in (20, 33): g.screenshot(path=f"{out}/card-{l}-{i}-{w}.png")
                g.click("dialog button")
        g.locator("select").nth(0).select_option("ur"); show.select_option("ta"); g.reload(); check(g.evaluate("[...document.querySelectorAll('select')].map(s => s.value)") == ["ur", "ta"], "the choice was not kept"); b.close()
with ThreadPoolExecutor(2) as ex: list(ex.map(width, (360, 1280)))
print("\n".join(sorted(set(bad))) or f"ALL PASS: {len(SCRIPT)} languages, {sum(GROUPS)} phrases each"); sys.exit(bool(bad))
