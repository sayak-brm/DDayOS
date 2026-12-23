"""Open the document library in installed Chrome, search one book and open an article. Reports addresses outside this PC.
usage: docspage.py DOCS_URL SCREENSHOT.png"""
import sys
from playwright.sync_api import sync_playwright
url, shot = sys.argv[1:3]
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True); pg = b.new_page(viewport={"width": 1200, "height": 800}); outside = []
    pg.on("request", lambda r: None if r.url.startswith(("http://127.0.0.1", "data:", "blob:")) else outside.append(r.url))
    pg.goto(url); pg.wait_for_selector(".book__title, .book", timeout=20000); print("library:", pg.inner_text("body")[:200].replace("\n", " "))
    import re, urllib.request
    names = re.findall(r'href="/content/([^"]+)"', urllib.request.urlopen(url + "catalog/v2/entries?count=-1").read().decode())
    print("books:", len(names))
    for prefix, q in (("wikipedia_en_top", "photosynthesis chlorophyll"), ("wikipedia_en_medicine", "tourniquet"), ("zimgit-water", "water")):
        n = next(x for x in names if x.startswith(prefix)); pg.goto(f"{url}search?content={n}&pattern={q}"); hits = pg.locator(".results a")
        print(prefix, "hits on page:", hits.count(), "| first:", hits.first.inner_text() if hits.count() else None)
        if prefix == "wikipedia_en_top": hits.first.click(); pg.wait_for_load_state(); pg.wait_for_timeout(1500); pg.screenshot(path=shot)
    b.close()
print("outside requests:", outside)
