"""Program mode in the page: the model writes C, the sandbox runs it, errors go back. usage: ui_program.py URL SHOT_DIR"""
import sys
from playwright.sync_api import sync_playwright
url, out = sys.argv[1:3]; bad = []
def check(n, ok, extra=""): print("PASS" if ok else "FAIL", n, extra); ok or bad.append(n)
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True); pg = b.new_page(viewport={"width": 1240, "height": 900}, bypass_csp=True); errs = []; pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("dialog", lambda d: d.accept())
    pg.goto(url); pg.wait_for_function("document.getElementById('state').textContent.includes('tokens/s') && !document.getElementById('program').disabled", timeout=90000)
    def ask(q):
        n = pg.locator("article").count(); pg.fill("#text", q); pg.press("#text", "Enter"); pg.wait_for_function("n => document.querySelectorAll('article').length > n", arg=n); pg.wait_for_selector("#send:not([hidden])", timeout=240000); return pg.locator("article").last
    pg.check("#program"); pg.fill("#stdin", "3 1 2\n"); a = ask("Read integers until end of input, print them sorted, one per line, and also write them to /work/sorted.txt."); t = a.inner_text()
    check("program ran", "It ran in the sandbox" in t, f"tries shown: {t.count('fixing it')}"); check("right output", "1\n2\n3" in t); check("file offered", "sorted.txt" in t); pg.screenshot(path=f"{out}/ui-program.png")
    a.get_by_text("Save to my-files").click(); pg.wait_for_timeout(1000); check("file saved", "Saved in my-files/program-" in a.inner_text())
    pg.click("#new"); pg.uncheck("#program"); a = ask("Show a C program with an endless loop: int main with while(1){}, including stdio.h. Only code."); r = a.get_by_text("Run in sandbox").first; check("run button on any C code", r.count() == 1)
    if r.count(): r.click(); [pg.wait_for_timeout(1000) for _ in range(90) if "Compiling and running" in a.inner_text()]; check("endless loop stopped", "Stopped after 30" in a.inner_text())
    check("no page errors", not errs, str(errs)); b.close()
print("FAILED: " + ", ".join(bad) if bad else "ALL PASS"); sys.exit(bool(bad))
