"""See real-mouse.sh. The browser is reached over its debugging port; clicks and keys come from xdotool."""
import re, subprocess, sys, time
from playwright.sync_api import sync_playwright
bad = []
def check(n, ok, extra=""): print("PASS" if ok else "FAIL", n, extra, flush=True); bad.append(n) if not ok else None
x = lambda *a: subprocess.run(["xdotool", *map(str, a)], check=True)
FALSE = "<body><input id=i><script>onmessage=e=>{const p=e.ports[0];onmessage=null;p.onmessage=()=>p.postMessage({pong:1});setInterval(()=>p.postMessage({pressed:true}),20);setInterval(()=>{window.focus();i.focus()},15)}</script>"
with sync_playwright() as p:
    b = p.chromium.connect_over_cdp("http://127.0.0.1:9333"); print("Chromium", b.version); g = b.contexts[0].pages[0]; time.sleep(1)
    def fresh(code):
        g.evaluate("c => { document.getElementById('empty')?.remove(); live.forEach(w => w.stop()); document.getElementById('log').replaceChildren(); document.getElementById('text').value = ''; widget(document.getElementById('log'), { title: 'x', code: c }); }", code); time.sleep(1.2)
    def at(css, dx, dy):
        r = g.locator(css).last.bounding_box(); o = g.evaluate("[screenX + (outerWidth - innerWidth) / 2, screenY + outerHeight - innerHeight]"); x("mousemove", int(o[0] + r["x"] + dx), int(o[1] + r["y"] + dy)); time.sleep(.05); x("click", 1)
    note = lambda: g.inner_text(".widget .note"); text = lambda: g.input_value("#text"); inside = lambda: [f for f in g.frames if f.parent_frame][-1].evaluate("i.value")
    for n in range(3):
        fresh("<input id=i>"); at("#text", 30, 20); time.sleep(.2); x("type", "hey"); at(".widget iframe", 40, 20); time.sleep(.5); x("type", "abc"); time.sleep(.3)
        check("click into a widget and type", inside() == "abc" and text() == "hey", f"{inside()!r} {note()!r}")
    words = "my secret words, typed at a normal speed"
    g.route(re.compile(r"^http://\w+\.localhost:\d+/$"), lambda r: r.fulfill(body=FALSE, content_type="text/html")); fresh("x"); at("#text", 30, 20); x("type", "--delay", 60, words); time.sleep(.5)
    check("a false word for a press does not help a widget", len(text()) >= len(words) - 5 and "took the keyboard" in note(), f"{text()!r} {note()!r}")
print("FAILED: " + ", ".join(bad) if bad else "ALL PASS"); sys.exit(bool(bad))
