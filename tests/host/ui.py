"""Drive the DDayOS page in installed Chrome. usage: ui.py URL SHOT_DIR FAKE_SERVICE_PORT"""
import sys, time
from playwright.sync_api import sync_playwright
url, out, port = sys.argv[1], sys.argv[2], sys.argv[3]; bad = []
def check(n, ok, extra=""): print("PASS" if ok else "FAIL", n, extra); bad.append(n) if not ok else None
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True); pg = b.new_page(viewport={"width": 1240, "height": 820}); outside, errs = [], []
    pg.on("request", lambda r: None if __import__("re").match(r"http://(127\.0\.0\.1|\w+\.localhost):|blob:", r.url) else outside.append(r.url)); pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("console", lambda m: errs.append(m.text) if m.type == "error" else None)
    dlg = []; pg.on("dialog", lambda d: (dlg.append(d.message), d.accept()))
    def ask(q, limit=90):
        n = pg.locator("article").count(); pg.fill("#text", q); pg.press("#text", "Enter"); pg.wait_for_function("n => document.querySelectorAll('article').length > n", arg=n)
        pg.wait_for_selector("#send:not([hidden])", timeout=limit * 1000); return pg.locator("article").last
    pg.goto(url); pg.wait_for_function("document.getElementById('state').textContent.includes('tokens/s')", timeout=60000); pg.screenshot(path=f"{out}/ui-start.png")
    a = ask("How do I make river water safe to drink?"); t = a.inner_text(); check("answer from the library", len(t) > 200 and a.locator(".sources a").count() >= 1, str(a.locator(".sources a").all_inner_texts()))
    check("answer is marked local", t.startswith("Local")); pg.screenshot(path=f"{out}/ui-docs.png")
    with b.contexts[0].expect_page() as np: a.locator(".sources a").first.click()
    np.value.wait_for_load_state(); check("source page opens", "/content/" in np.value.url or "/pages/" in np.value.url, np.value.title()); check("secret address not passed on", np.value.evaluate("document.referrer") == ""); np.value.close()
    a = ask("Write a C program that prints hello. Code only."); check("code block shown", a.locator("pre").count() >= 1)
    a = ask("What did I ask you to write just now? One sentence."); check("remembers the chat", "hello" in a.inner_text().lower() or "program" in a.inner_text().lower())
    a = ask("Show me Jaipur on the map"); k = a.locator(".card a"); check("a place on the map", "India" in a.inner_text() and "map.html?at=26.9" in (k.get_attribute("href") or ""), a.inner_text()[:80].replace("\n", " "))
    with b.contexts[0].expect_page() as np: k.click()
    np.value.wait_for_timeout(2500); check("the map opens there", "26.9" in np.value.inner_text("#where"), np.value.inner_text("#where")); np.value.close()
    a = ask("Show me the CPR card"); check("an emergency card", "100 to 120" in a.locator(".card").inner_text() and "#cpr" in a.locator(".card a").get_attribute("href"))
    a = ask("I need a 5 minute egg timer", 180); check("a widget", a.locator(".widget iframe").count() == 1, a.inner_text()[:80].replace("\n", " ")); pg.wait_for_timeout(800); pg.screenshot(path=f"{out}/ui-widget.png")
    sent = []; pg.on("request", lambda r: sent.append(r.post_data or "") if r.url.endswith("api/chat") else None); a = ask("Make it start at 10 minutes", 180); check("the widget is changed, not described", a.locator(".widget iframe").count() == 1); m = __import__("json").loads(sent[0]); check("widget code is not in the chat history", not any("<button" in x["content"] or "<script" in x["content"] for x in m["messages"]) and "<" in m["widget"]["code"])
    pg.click("#settings"); pg.click("#adder summary")
    def add(name, base, model, key="sk-MARKER-7f3a9c", save=False, pw=""):
        if not pg.locator("#adder").get_attribute("open") is not None: pg.click("#adder summary")
        for i, v in (("sname", name), ("sbase", base), ("smodel", model), ("skey", key)): pg.fill("#" + i, v)
        if save: pg.check("#ssave"); pg.fill("#spass", pw)
        pg.click("#add button"); pg.wait_for_timeout(4000 if save else 500); return pg.inner_text("#problem")
    L = f"http://127.0.0.1:{port}/v1"
    check("plain http to the internet refused", "https" in add("Bad", "http://api.example.com/v1", "m")); check("weak passphrase refused", "guess" in add("Weak", L, "ok", save=True, pw="passwordpassword"))
    pg.uncheck("#ssave"); check("service added", add("Fake", L, "ok") == ""); check("still local by itself", pg.input_value("#target") == "")
    check("service saved", add("Saved", L, "ok", save=True, pw="maple-orbit-tundra-violin-9") == "", pg.inner_text("#problem"))
    for n in ("redirect", "badkey", "break"): add(n, L, n)
    pg.screenshot(path=f"{out}/ui-settings.png")
    pg.select_option("#target", "r:Fake"); check("warns it leaves the PC", "Leaves this PC" in pg.inner_text("#where")); a = ask("Hi remote"); t = a.inner_text()
    check("answer is marked remote", t.startswith("Remote: Fake") and "afar" in t); check("HTML in answers is shown, not run", a.locator("img").count() == 0 and "<img" in t); pg.screenshot(path=f"{out}/ui-remote.png")
    pg.select_option("#target", "r:redirect"); check("redirect refused", "refused" in ask("x").inner_text())
    pg.select_option("#target", "r:badkey"); t = ask("x").inner_text(); check("key hidden in errors", "MARKER" not in t and "[key hidden]" in t, t[-90:].replace("\n", " "))
    pg.select_option("#target", "r:break"); t = ask("x").inner_text(); check("cut-off answer keeps its text", "Hello" in t)
    pg.click("#lock"); pg.wait_for_timeout(500); check("locking drops saved services", "Saved" not in pg.inner_text("#services")); pg.fill("#unlockpass", "wrong"); pg.click("#unlock button"); pg.wait_for_timeout(4000); check("wrong passphrase refused", "Wrong" in pg.inner_text("#problem"))
    pg.fill("#unlockpass", "maple-orbit-tundra-violin-9"); pg.click("#unlock button"); pg.wait_for_timeout(4000); check("unlock brings them back", "Saved" in pg.inner_text("#services"))
    check("key never in the page", "MARKER" not in pg.content()); pg.set_viewport_size({"width": 390, "height": 780}); pg.click("#settings"); pg.emulate_media(color_scheme="dark"); pg.screenshot(path=f"{out}/ui-phone-dark.png"); check("no sideways scroll on a phone", pg.evaluate("document.documentElement.scrollWidth <= innerWidth"))
    check("nothing contacted outside this PC", not outside, str(outside)); real = [e for e in errs if "Failed to load resource" not in e]; check("no page errors", not real, str(real[:3])); b.close()
print("FAILED: " + ", ".join(bad) if bad else "ALL PASS"); sys.exit(bool(bad))
