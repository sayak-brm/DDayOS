"""Drives a real Firefox over its Marionette port, with keys and clicks from xdotool. usage: firefox_esr.py URL (see firefox-esr.sh)"""
import glob, json, re, socket, subprocess, sys, time
from widget_routes import HELP, LAN, NET, hits, listen
url = sys.argv[1]; bad = []
def check(n, ok, extra=""): print("PASS" if ok else "FAIL", n, extra, flush=True); bad.append(n) if not ok else None
for _ in range(100):
    try: S = socket.create_connection(("127.0.0.1", 2828), 60); break
    except OSError: time.sleep(.3)
f = S.makefile("rwb"); num = 0
def read():
    n = b""
    while (c := f.read(1)) != b":": n += c
    return json.loads(f.read(int(n)))
read()
def cmd(name, **a):
    global num; num += 1; d = json.dumps([0, num, name, a]).encode(); f.write(str(len(d)).encode() + b":" + d); f.flush(); r = read()
    if r[2]: raise RuntimeError(r[2]["message"][:200])
    return r[3]
js = lambda s, *a: cmd("WebDriver:ExecuteScript", script=s, args=list(a))["value"]
x = lambda *a: subprocess.run(["xdotool", *map(str, a)], check=True)
print(cmd("WebDriver:NewSession", capabilities={})["capabilities"]["browserVersion"], flush=True); cmd("WebDriver:SetWindowRect", x=0, y=0, width=1240, height=860); cmd("WebDriver:Navigate", url=url); time.sleep(1.5)
def mount(code): js("const l = document.getElementById('log'); document.getElementById('empty')?.remove(); window.widget(l, {title: 'Attack', code: arguments[0]}); l.scrollTop = 1e9", code)
def fresh(code, wait=.8): js("document.getElementById('new').click()"); mount(code); time.sleep(wait)
note = lambda: js("return [...document.querySelectorAll('.widget .note')].at(-1).textContent")
def at(css, dx=30, dy=15): r = js("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [mozInnerScreenX + r.x, mozInnerScreenY + r.y]", css); x("mousemove", int(r[0] + dx), int(r[1] + dy)); time.sleep(.1); x("click", 1); time.sleep(.4)
def inside(s):
    e = cmd("WebDriver:FindElement", using="css selector", value=".widget iframe")["value"]; cmd("WebDriver:SwitchToFrame", element=list(e.values())[0]); v = js(s); cmd("WebDriver:SwitchToFrame"); return v
script = lambda s: f"<p>x</p><script>{s}</script>"
# keys
fresh("<input id=i>"); at("#text"); x("type", "hello "); at(".widget iframe", 40, 30); x("type", "abc"); time.sleep(.3); check("click into a widget and type", inside("return document.querySelector('input').value") == "abc", note()); at("#text"); x("type", "there"); time.sleep(.2); check("and back in the chat", sorted(js("return document.getElementById('text').value")) == sorted("hello there"), js("return document.getElementById('text').value"))
js("document.getElementById('text').value = ''"); fresh("<input id=i><script>setInterval(()=>{window.focus();i.focus()},15)</script>", .3); at("#text"); x("type", "--delay", 60, "my secret words"); time.sleep(.5); t = js("return document.getElementById('text').value"); check("a widget that takes the keys gets a few letters at most", len(t) >= 10, repr(t) + " " + note())
js("document.getElementById('text').value = ''"); fresh("<input id=i><script>setInterval(()=>{window.focus();i.focus()},15)</script>", .3); js("document.getElementById('settings').click(); document.getElementById('adder').open = true; document.getElementById('ssave').click()"); time.sleep(.3); js("document.getElementById('spass').scrollIntoView()"); at("#spass"); x("type", "--delay", 40, "maple-orbit"); time.sleep(.3); check("no widget is left when a passphrase is typed", js("return document.getElementById('spass').value") == "maple-orbit" and not js("return !!document.querySelector('.widget iframe')"), note()); js("document.getElementById('spass').value = ''; document.getElementById('close').click()")
# hanging
def hang(name, code, words):
    fresh(code, .5); t0 = time.time(); worst = 0
    while time.time() - t0 < 16:
        s = time.time(); n = note(); worst = max(worst, time.time() - s)
        if any(w in n for w in words): break
        time.sleep(.3)
    check(name, any(w in n for w in words) and worst < 2, f"{n!r}, the chat answered within {worst:.1f} s")
hang("an endless loop is stopped", script("setTimeout(()=>{for(;;);},300)"), ["did not respond"]); fresh("<p id=q>fine</p>", 1); check("the next widget works", inside("return document.body.innerText").strip() == "fine"); hang("a flood of messages is stopped", script("setTimeout(()=>{for(;;)parent.postMessage('x'.repeat(1000),'*')},300)"), ["kept calling", "did not respond"])
# ways out
fresh("<p>x</p>"); ran = 0; names = {n: re.sub(r"\W+", "-", n) + ".leak.example" for n in NET}
for n, s in NET.items():
    if s == "STATIC": continue
    p = listen(n); mount(script(f"var E={json.dumps(f'http://{names[n]}:{p}/')},U={p},N={json.dumps(LAN if 'rtc' in n else names[n])};{HELP}try{{{s}}}finally{{window.ran=1}}"))
    for _ in range(50):   # an attack that never started proves nothing
        time.sleep(.1)
        try:
            e = cmd("WebDriver:FindElements", using="css selector", value=".widget iframe")[-1]; cmd("WebDriver:SwitchToFrame", element=list(e.values())[0]); done = js("return window.ran === 1")
        except (RuntimeError, IndexError): done = False
        finally: cmd("WebDriver:SwitchToFrame")
        if done: ran += 1; break
        if "another page" in note(): ran += 1; break

time.sleep(2.5); check("every attack ran", ran == len(NET) - 1, f"{ran} of {len(NET) - 1}"); check(f"no connection from {len(NET) - 1} ways out", not hits, str(hits)[:400]); check("the chat is still there", js("return location.href") == url)
seen = set()
for p in glob.glob("/tmp/dns*"): seen |= {n for l in open(p, errors='replace') if '/etc/hosts' not in l for n in re.findall(r'([\w-]+)\.leak\.example', l)}
check("no name was looked up", not seen, str(sorted(seen))); check("Firefox's own log of look-ups was there to read", any("localhost" in open(p, errors="replace").read() for p in glob.glob("/tmp/dns*")))
print("FAILED: " + ", ".join(bad) if bad else "ALL PASS")
