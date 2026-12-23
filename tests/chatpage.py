"""Open the chat page in installed Chrome with a fresh profile, ask one question, report any address outside this PC it tries.
usage: chatpage.py CHAT_URL SCREENSHOT.png"""
import sys, time
from playwright.sync_api import sync_playwright
url, shot = sys.argv[1:3]
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True); pg = b.new_page(viewport={"width": 1200, "height": 800})
    outside = []; pg.on("request", lambda r: None if r.url.startswith(("http://127.0.0.1", "data:", "blob:")) else outside.append(r.url))
    errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(url); box = pg.get_by_role("textbox").first; box.wait_for(timeout=15000)
    box.click(); pg.keyboard.type("What is the capital of France? Answer with the city name only."); pg.keyboard.press("Enter")
    ok = False
    for _ in range(80):
        time.sleep(0.5); t = pg.inner_text("body")
        if t.count("Paris") > 0: ok = True; break
    time.sleep(1); pg.screenshot(path=shot); b.close()
print("answer shown:", ok, "| outside requests:", outside, "| page errors:", errs[:3]); sys.exit(not ok)
