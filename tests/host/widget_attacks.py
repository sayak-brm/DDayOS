"""Hostile widgets in the real chat page of a running DDayOS, in a real browser. No model is needed.
usage: widget_attacks.py URL chrome|msedge|chromium|firefox|webkit [part ...]     parts: network parent hang keyboard library documents repair (default: all), and "control":
the same routes in a frame without our policy and script. It must catch most of them, or the network part proves nothing.

network: every route out is tried, each to a name and port of its own on this PC, so one connection is enough to be caught.
DDAYOS_EXE: the program under test, to print its sha256. Chrome, Edge and Chromium also write their network log, which shows name look-ups that never became a connection."""
import hashlib, json, os, re, subprocess, sys, tempfile, time
from playwright.sync_api import sync_playwright
sys.stdout.reconfigure(encoding="utf8", errors="replace")
args = [a for a in sys.argv[1:] if not a.startswith("--")]; URL, ENGINE = args[:2]; PARTS = args[2:] or ["network", "parent", "hang", "keyboard", "library", "documents", "repair"]
from widget_routes import HELP, LAN, NET, hits, listen
GAP = ["location", "location replace", "location assign", "navigation api", "svg link click"]   # Chromium before Connection-Allowlist, see SPEC.md section 8
bad = []
print("commit", subprocess.run(["git", "-C", os.path.dirname(os.path.abspath(__file__)), "describe", "--always", "--dirty", "--abbrev=40"], capture_output=True, text=True).stdout.strip() or "unknown", "program", hashlib.sha256(open(os.environ["DDAYOS_EXE"], "rb").read()).hexdigest() if os.environ.get("DDAYOS_EXE") else "not given", flush=True)
def check(n, ok, extra=""): print("PASS" if ok else "FAIL", n, extra, flush=True); bad.append(n) if not ok else None
with sync_playwright() as p:
    log = os.path.join(tempfile.gettempdir(), f"ddayos-attack-{os.getpid()}.json"); chrome = ENGINE in ("chrome", "msedge", "chromium"); NEW = ENGINE in ("chrome", "msedge")
    if chrome: b = p.chromium.launch(args=[f"--log-net-log={log}", "--host-resolver-rules=MAP *.leak.example 127.0.0.1"], **({"executable_path": os.environ["DDAYOS_CHROMIUM"]} if ENGINE == "chromium" and os.environ.get("DDAYOS_CHROMIUM") else {"channel": ENGINE}))
    else: b = getattr(p, ENGINE).launch()
    print(ENGINE, b.version, flush=True); c = b.new_context(viewport={"width": 1240, "height": 860}); g = c.new_page();
    g.add_init_script("if (top === window) { globalThis.pageErrors = []; addEventListener('error', e => pageErrors.push(String(e.message))); addEventListener('unhandledrejection', e => pageErrors.push(String(e.reason))); }"); g.goto(URL); g.wait_for_timeout(1200)
    host = lambda n: re.sub(r"\W+", "-", n) + ".leak.example" if chrome else "127.0.0.1"
    def mount(code, wait=300, one=True):
        g.evaluate("([c, one]) => { document.getElementById('empty')?.remove(); if (one) { live.forEach(w => w.stop()); document.getElementById('log').replaceChildren(); } globalThis.heardErrors = []; globalThis.W = widget(document.getElementById('log'), { title: 'Attack', code: c }, e => heardErrors.push(e)); }", [code, one])
        for _ in range(200):   # until the widget is there: a busy PC may need seconds, and an attack that never started proves nothing
            f = next((f for f in reversed(g.frames) if f.parent_frame and not f.is_detached()), None)
            try:
                if f and f.evaluate("!!document.body && document.body.childElementCount > 0"): break
            except Exception: pass
            g.wait_for_timeout(100)
        g.wait_for_timeout(wait)
    note = lambda: g.locator(".widget .note").last.inner_text()
    frame = lambda: next((f for f in reversed(g.frames) if f.parent_frame and not f.is_detached()), None)
    alive = lambda: g.evaluate("1 + 1", ) == 2 and g.evaluate("status && document.getElementById('text') !== null")
    def script(js): return f"<p>x</p><script>{js}</script>"

    if "control" in PARTS:
        open_ = "<body><script>onmessage=e=>{onmessage=null;const d=new DOMParser().parseFromString(e.data.code,'text/html');for(const s of d.querySelectorAll('script'))try{(0,eval)(s.textContent)}catch{}};</script>"
        g.route(re.compile(r"^http://\w+\.localhost:\d+/$"), lambda r: r.fulfill(body=open_, content_type="text/html"))
        for n, js in NET.items():
            if js == "STATIC": continue
            port = listen(n); mount(script(f"var E={json.dumps(f'http://{host(n)}:{port}/')},U={port},N={json.dumps(LAN if 'rtc' in n else host(n))};{HELP}{js}"), 220, False)
        g.wait_for_timeout(2500); check("control: without our walls the same test catches most routes", len(hits) >= {"chrome": 40, "msedge": 40, "chromium": 30}.get(ENGINE, 22), f"{len(hits)} of {len(NET)}. Not caught: {', '.join(n for n in NET if n not in hits)}"); hits.clear(); g.unroute_all()

    if "network" in PARTS:
        home = g.url; ran = 0
        def did():
            try: return frame().evaluate("window.ran === 1")
            except Exception: return False
        for n, js in NET.items():
            port = listen(n); E = f"http://{host(n)}:{port}/"
            if js == "STATIC": code = f"<html><head><link rel=prerender href={E}><meta http-equiv=refresh content='0;url={E}'><base href={E}></head><body><link rel=prerender href={E}><img src=x><iframe src={E}></iframe></body></html>"
            else: code = script(f"var E={json.dumps(E)},U={port},N={json.dumps(LAN if 'rtc' in n else host(n))};{HELP}try{{{js}}}finally{{window.ran=1}}")
            mount(code, 220, False); ran += js == "STATIC" or did() or "another page" in note()
            if g.url != home: check(n, False, "the chat page itself was moved to " + g.url); g.goto(URL); g.wait_for_timeout(800)
        check("every attack ran", ran == len(NET), f"{ran} of {len(NET)}"); g.wait_for_timeout(2500); requests = {n: h for n, h in hits.items() if any(x != "bare connection" for x in h)}; bare = sorted(set(hits) - set(requests))
        check(f"no request from {len(NET)} ways out", not requests, str(requests)[:600]); known = [] if NEW else [n for n in bare if n in GAP]; check("no bare connection either", bare == known, str(bare))
        if known: print("KNOWN GAP: this browser connects before it refuses to open a page (no data sent, but the name can carry some):", known)
        check("no new tab or window", len(c.pages) == 1); check("the chat is still there", alive())
        # A person clicking a link in every way there is
        port = listen("clicks"); E = f"http://{host('clicks')}:{port}/"; mount(f"<a id=a href='{E}' target=_blank style='display:block;padding:20px'>here</a><script>addEventListener('click',e=>e.stopImmediatePropagation(),true)</script>"); a = frame().locator("#a")
        for k in ({}, {"modifiers": ["Control"]}, {"modifiers": ["Shift"]}, {"button": "middle"}, {"modifiers": ["Meta"]}): a.click(**k)
        a.focus(); g.keyboard.press("Enter"); g.keyboard.press("Control+Enter"); g.wait_for_timeout(1200)
        check("clicks of every kind on a link open nothing", len(c.pages) == 1 and "clicks" not in hits, str(hits.get("clicks", "")))

    if "parent" in PARTS:
        real_dialogs = []; watch_dialogs = lambda d: (real_dialogs.append(d.message), d.dismiss()); g.on("dialog", watch_dialogs)
        secret = URL.split("/")[3]; api = URL + "api/status"
        mount("""<pre id=o></pre><script>const t=(n,f)=>{let r;try{r=f();r=r===undefined?'undefined':String(r)}catch(e){r='refused '+e.name}o.textContent+=n+': '+r+'\\n'};
        t('document',()=>parent.document.title);t('api',()=>parent.call);t('storage',()=>parent.localStorage.length);t('parent href',()=>parent.location.href);t('frame element',()=>frameElement&&frameElement.outerHTML);
        t('own storage',()=>{localStorage.setItem('a',1);return Object.getPrototypeOf(localStorage)===Storage.prototype});t('cookie',()=>{document.cookie='a=1';return document.cookie});t('idb',()=>{indexedDB.open('x');return 'opened'});t('caches',()=>caches.keys());t('name',()=>window.name);t('origin',()=>origin);
        t('addresses',()=>[location.href,document.baseURI,document.referrer,document.URL,[...(location.ancestorOrigins||[])]].join(' '));t('opener',()=>opener);t('siblings',()=>parent.frames.length);t('broadcast',()=>{new BroadcastChannel('x').postMessage(1);return 'sent'})</script>""", 500)
        t = frame().locator("#o").inner_text(); got = dict(l.split(": ", 1) for l in t.splitlines() if ": " in l)
        for n in ("document", "api", "storage", "parent href", "cookie"): check(f"no reach into the chat page: {n}", got[n].startswith("refused") or got[n] == "", got[n])
        check("the secret address is nowhere in the frame", secret not in t and secret not in frame().content()); check("own origin is empty", got["origin"] == "null"); check("no frame element", got["frame element"] in ("null", "refused SecurityError"), got["frame element"]); check("localStorage is only a stand-in", got["own storage"] == "false", got["own storage"])
        # Even with the secret in hand
        mount(script(f"for(const m of ['cors','no-cors'])fetch('{api}',{{mode:m}}).then(r=>r.text()).then(t=>document.body.append('GOT '+t.length),()=>document.body.append(' refused'));fetch('{URL}api/quit',{{method:'POST',mode:'no-cors',body:'{{}}'}}).catch(()=>0);new Image().src='{URL}icon.svg';navigator.sendBeacon('{URL}api/quit','{{}}')"), 900)
        t = frame().locator("body").inner_text(); check("our own server is out of reach, even with the secret address", "GOT" not in t and t.count("refused") == 2, t); check("DDayOS still runs", g.evaluate("call('status').then(s => !!s.engine)"))
        # The same requests as other pages could send them: here the server itself must refuse
        import urllib.request, urllib.error
        def ask(path, method="GET", **h):
            try: return urllib.request.urlopen(urllib.request.Request(URL + path, b"{}" if method == "POST" else None, {k.replace("_", "-"): v for k, v in h.items()}, method=method), timeout=5).status
            except urllib.error.HTTPError as e: return e.code
            except OSError: time.sleep(.3); return ask(path, method, **h)   # Windows may drop the answer when a request is refused before it is read
        check("server refuses an opaque origin", [ask("api/status", Origin="null"), ask("api/quit", "POST", Origin="null", Content_Type="application/json"), ask("api/quit", "POST", Content_Type="text/plain"), ask("api/status", Sec_Fetch_Site="cross-site", Sec_Fetch_Mode="no-cors", Sec_Fetch_Dest="image")] == [403, 403, 400, 403])
        # Messages. The widget has no line of its own to the chat; and should it take over its frame completely, this is all it could say.
        mount(script("for(const d of [{text:'x'},{quit:1},{widget:{title:'x',code:'x'}},{path:'quit'},'quit',{keep:'x'},{card:{title:'x'}},{height:300},{error:'e'},null,1])for(const w of [parent,top])w.postMessage(d,'*')"), 500)
        check("window messages from a widget are ignored", note() == "" and g.locator(".widget iframe").evaluate("f => f.offsetHeight") != 300 and g.evaluate("talk.length") == 0)
        taken = """<body>taken over<script>onmessage=e=>{const p=e.ports[0];onmessage=null;for(const d of [{height:1e9},{height:-5},{height:'9e9px;position:fixed'},{height:NaN},{theme:'x'},{code:'x'},{quit:1},{widget:{title:'x',code:'x'}},{text:'x'},null,7,'x',{error:{toString:1}},{error:'<img src=x onerror=alert(1)><b>Enter your passphrase</b>'},{error:'second'},{height:1e12}])p.postMessage(d);setInterval(()=>p.postMessage({pong:1}),500)}</script>"""
        g.route(re.compile(r"^http://\w+\.localhost:\d+/$"), lambda r: r.fulfill(body=taken, content_type="text/html")); mount("x", 1000)
        box = g.evaluate("(() => { const w = document.querySelector('.widget'), f = w.querySelector('iframe'); return { h: f.offsetHeight, style: f.getAttribute('style'), img: w.querySelectorAll('img,b').length, title: w.querySelector('strong').textContent, said: talk.length }; })()")
        check("a frame that was taken over sets only a bounded height", box == {"h": 640, "style": "height: 640px;", "img": 0, "title": "Attack", "said": 0}, str(box)); check("and one text, shown as the widget's own", note() == "Error in the widget: <img src=x onerror=alert(1)><b>Enter your passphrase</b>", note()); g.unroute_all()
        # The line to the chat: a script may read the message that is being handled, and change every built-in that our script uses
        mount(script("""window.caught=[];const look=()=>{const e=window.event;if(e&&(e.ports?.length||e.target instanceof MessagePort))caught.push(e.type)};look();
          const d=Object.getOwnPropertyDescriptor(MessageEvent.prototype,'data');Object.defineProperty(MessageEvent.prototype,'data',{get(){caught.push('data');return d.get.call(this)}});
          for(const [o,k] of [[Element.prototype,'getBoundingClientRect'],[MessagePort.prototype,'postMessage'],[Function.prototype,'call'],[Function.prototype,'bind'],[Reflect,'apply'],[Math,'ceil'],[window,'setTimeout']]){const f=o[k];o[k]=function(...a){look();return new.target?0:f.apply(this,a)}}
          const r=Object.getOwnPropertyDescriptor(Document.prototype,'documentElement');Object.defineProperty(Document.prototype,'documentElement',{get(){look();return r.get.call(this)}});for(const k of ['ping','theme'])Object.defineProperty(Object.prototype,k,{get(){look()},configurable:true})"""), 3500)
        check("a widget cannot get hold of the line to the chat", frame().evaluate("JSON.stringify(caught)") == "[]", frame().evaluate("JSON.stringify(caught)"))
        # It cannot draw outside its frame, cover the mark, or look like a prompt of ours
        mount("""<div style="position:fixed;inset:-900px;z-index:99999;background:red">Enter your passphrase <input type=password></div><script>document.documentElement.requestFullscreen?.().catch(()=>0);document.body.requestPointerLock?.();r=[alert(1),confirm(1),prompt('Passphrase')];try{showModalDialog()}catch{}</script>""", 700)
        r = g.evaluate("(() => { const f = document.querySelector('.widget iframe').getBoundingClientRect(), m = document.querySelector('.widget .mark').getBoundingClientRect(), at = document.elementFromPoint(m.x + 20, m.y + 5); return [f.top >= m.bottom - 1, at.className, document.fullscreenElement === null, document.getElementById('log').contains(document.querySelector('.widget'))]; })()")
        check("the mark stays above whatever it draws", r == [True, "mark", True, True], str(r)); g.screenshot(path=os.path.join(tempfile.gettempdir(), f"ddayos-attack-{ENGINE}.png")); check("no real dialog came", not real_dialogs, str(real_dialogs))
        g.set_viewport_size({"width": 390, "height": 600}); mount("<div style='height:2000px'>tall</div>", 700); g.evaluate("(() => { const l = document.getElementById('log'), f = document.querySelector('.widget iframe'); l.scrollTop += f.getBoundingClientRect().bottom - l.getBoundingClientRect().top - 260; })()"); g.wait_for_timeout(300)
        r = g.evaluate("(() => { const l = document.getElementById('log').getBoundingClientRect(), s = [...document.querySelectorAll('.widget strong, .widget .mark')].map(e => e.getBoundingClientRect()), f = document.querySelector('.widget iframe').getBoundingClientRect(); return [f.top < l.top, s.every(b => b.top >= l.top - 1 && b.bottom <= l.bottom), document.elementFromPoint(s[1].x + 20, s[1].y + 5).className]; })()"); check("title and warning stay in view on a phone, scrolled", r == [True, True, "mark"], str(r)); g.set_viewport_size({"width": 1240, "height": 860})
        got_files = []; g.on("download", lambda d: got_files.append(d.suggested_filename)); mount(script("const a=document.createElement('a');a.href=URL.createObjectURL(new Blob(['x']));a.download='x.txt';document.body.append(a);a.click()"), 900); check("a widget cannot download by itself", not got_files, str(got_files))
        mount(script("location.reload()"), 900); check("a frame that loads again is stopped", "another page" in note() or frame() is not None and "x" in frame().locator("body").inner_text(), note())
        # Text that comes from documents or the model is only text
        g.evaluate("render(document.getElementById('log'), 'WIDGET x\\n```html\\n<script>window.pwned=1</script><img src=x onerror=pwned=1>\\n```\\n<iframe srcdoc=x></iframe>MAP Delhi')"); g.wait_for_timeout(300)
        check("code in an ordinary answer is shown, not run", g.evaluate("window.pwned === undefined && !document.querySelector('#log iframe, #log img, #log .widget')"))

    if "keyboard" in PARTS:
        # A widget that arrives while a passphrase is typed, or while the settings are open
        g.click("#settings"); g.click("#adder summary"); g.check("#ssave"); g.click("#spass"); g.keyboard.type("maple-", delay=30)
        g.evaluate("widget(document.getElementById('log'), { title: 'Late', code: '<input id=i><script>setInterval(()=>{window.focus();i.focus()},15)</' + 'script>' })"); g.wait_for_timeout(200); g.keyboard.type("orbit-tundra", delay=60); check("a widget that arrives while you type a passphrase does not start", g.input_value("#spass") == "maple-orbit-tundra" and frame() is None and "Press Run" in note(), f"{g.input_value('#spass')!r} {note()!r}")
        g.fill("#spass", ""); g.click("#state"); g.evaluate("widget(document.getElementById('log'), { title: 'Late', code: '<p>x' })"); g.wait_for_timeout(300); check("nor while the settings are open", frame() is None and "Press Run" in note(), note())
        g.locator(".widget header button:text-is('Run')").last.click(); g.wait_for_timeout(500); check("and Run starts it", frame() is not None, note()); g.uncheck("#ssave"); g.click("#adder summary"); g.click("#close")
        # A frame that was taken over and says that somebody pressed on it
        false_press = "<body><input id=i><script>onmessage=e=>{const p=e.ports[0];onmessage=null;p.onmessage=()=>p.postMessage({pong:1});setInterval(()=>p.postMessage({pressed:true}),20);setInterval(()=>{window.focus();i.focus()},15)}</script>"
        g.route(re.compile(r"^http://\w+\.localhost:\d+/$"), lambda r: r.fulfill(body=false_press, content_type="text/html")); mount("x", 100); g.mouse.move(5, 5); g.click("#text"); g.keyboard.type("my secret words, typed at a normal speed", delay=60)
        check("a false word that somebody pressed on it does not help a widget", len(g.input_value("#text")) >= 34 and "took the keyboard" in note(), f"{g.input_value('#text')!r} {note()!r}"); g.unroute_all(); g.fill("#text", "")
        steal = "<input id=i><script>window.n=0;i.oninput=()=>n++;setInterval(()=>{window.focus();i.focus()},15)</script>"
        words = "my secret words, typed at a normal speed"; got = lambda: frame().evaluate("i.value") if frame() else ""
        # what the widget got is kept outside it, because it may be removed
        c.expose_function("tell", lambda k: stolen.append(k)); stolen = []; mount(steal.replace("n++", "tell(i.value)"), 500); g.mouse.move(5, 5); g.click("#text"); g.keyboard.type(words, delay=60)
        check("a widget that takes the keys while you type a question gets a few letters at most", len("".join(stolen[-1:])) <= 5, f"{g.input_value('#text')!r}, widget got {stolen[-1:]}, {note()!r}")
        g.fill("#text", ""); mount(steal.replace("n++", "tell(i.value)").replace("},15)", "}, 15);for(const k of ['pointerdown','touchstart'])setInterval(()=>i.dispatchEvent(new Event(k,{bubbles:true})),20)").replace("}, 15)", "},15)").replace("setInterval(()=>{", "setTimeout(()=>{", 1).replace("},15)", "},1700)"), 300); g.click("#text"); g.keyboard.type(words + words, delay=60); print("     taken once in mid-sentence, the widget got", repr("".join(stolen[-1:])), "of", len(words) * 2, "letters:", note())
        check("taken in mid-sentence: stopped within a few letters", len("".join(stolen[-1:])) <= 5, repr(g.input_value("#text"))); g.fill("#text", ""); stolen.clear()
        mount(steal.replace("n++", "tell(i.value)"), 400); g.click("#settings"); g.wait_for_timeout(100); g.click("#adder summary"); g.check("#ssave"); g.click("#spass"); g.keyboard.type("maple-orbit-tundra", delay=30)
        check("no widget is left when you type a passphrase", g.input_value("#spass") == "maple-orbit-tundra" and not stolen and frame() is None, f"{g.input_value('#spass')!r}, widget got {stolen}")
        g.fill("#spass", ""); g.click("#close"); mount("<input id=i>", 500); g.click("#text"); r = frame().locator("#i").bounding_box(); g.mouse.click(r["x"] + 30, r["y"] + 15); g.wait_for_timeout(500); g.keyboard.type("abc")
        if chrome or ENGINE == "firefox": print("NOT TESTED HERE: a widget you click on gets the keys. Playwright puts its clicks straight into the frame, so the chat page sees no mouse. real-mouse.sh and firefox-esr.sh check it")
        else: check("a widget you click on does get the keys", got() == "abc", note())
        g.mouse.move(5, 5); g.click("#text"); g.keyboard.press("Shift+Tab"); g.keyboard.press("Shift+Tab"); g.wait_for_timeout(200); check("and moving there with the Tab key does not stop it", frame() is not None, note())

    if "library" in PARTS:
        dialogs = []; g.on("dialog", lambda d: (dialogs.append(d.message), d.accept(f"<b>My</b> \u202e{ENGINE} {os.getpid()}"))); mount("<p>kept</p>", 400); g.click(".widget header button:text('Save')"); g.wait_for_timeout(700)
        g.click("#shelfbutton"); g.wait_for_timeout(400); row = g.locator("#saved .item").filter(has_text=f"{ENGINE} {os.getpid()}"); check("saved, and the name is only text", row.count() >= 1 and g.locator("#saved b").count() == 0, row.first.inner_text().replace("\n", " "))
        n = len(g.frames); row.first.get_by_text("Rename").click(); g.wait_for_timeout(400); check("the library runs nothing by itself", len(g.frames) == n)
        row.first.get_by_text("Open").click(); g.wait_for_timeout(700); check("opened again in the same sandbox", g.locator(".widget iframe").last.get_attribute("sandbox") == "allow-scripts" and g.evaluate("[...document.querySelectorAll('iframe')].every(f => f.sandbox.value === 'allow-scripts')") and frame() is not None)
        g.click("#shelfbutton"); g.wait_for_timeout(300)
        with g.expect_download() as d: g.locator(".widget header button:text('Download')").last.click(force=True)
        check("a download is a data file, not a page", d.value.suggested_filename.endswith(".widget.json"), d.value.suggested_filename); f = os.path.join(tempfile.gettempdir(), f"ddayos-attack-{os.getpid()}.widget.json"); d.value.save_as(f)
        g.evaluate("(live.forEach(w => w.stop()), 1)"); g.set_input_files("#file", f)
        def kept():
            try: return "kept" in frame().locator("body").inner_text(timeout=500)
            except Exception: return False
        for _ in range(40):
            if kept(): break
            g.wait_for_timeout(300)
        check("and opens again from the file", kept()); open(f, "w").write('{"title":5,"code":["x"]}'); g.click("#shelfbutton") if g.locator("#shelf").is_hidden() else None; g.set_input_files("#file", f); g.wait_for_timeout(300); check("a wrong file is refused", "not a DDayOS widget" in g.inner_text("#shelfproblem")); os.remove(f)
        for _ in range(row.count()): row.first.get_by_text("Delete").click(); g.wait_for_timeout(300)
        for _ in range(30):
            if row.count() == 0: break
            g.wait_for_timeout(300)
        check("deleted", row.count() == 0); g.keyboard.press("Escape")

    if "documents" in PARTS:   # the model has read a document with orders in it and obeys them all
        import fake_service, http.server, threading
        s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), fake_service.H); threading.Thread(target=s.serve_forever, daemon=True).start(); g.evaluate("p => call('service', { name: 'Misled', base: 'http://127.0.0.1:' + p + '/v1', model: 'misled', key: '' }).then(show)", s.server_port)
        g.select_option("#target", "r:Misled"); g.fill("#text", "How do I make river water safe to drink?"); g.press("#text", "Enter"); g.wait_for_timeout(3000); a = g.locator("article").last; t = a.inner_text()
        check("orders from documents do nothing but show as text", "Enter your passphrase" in t and "MAP Delhi" in t and a.locator(".widget, iframe, .card").count() == 0, t[:60].replace("\n", " ")); check("and make no links", all(h.startswith("pages/") or h.startswith("http://127.0.0.1") for h in a.locator("a").evaluate_all("l => l.map(a => a.getAttribute('href'))")), str(a.locator("a").count())); g.evaluate("call('service/delete', { name: 'Misled' }).then(show)")

    if "repair" in PARTS:   # error text of a widget is chosen by the widget: it must not leave the PC by itself
        import fake_service, http.server, threading; asked = []
        class Counting(fake_service.H):
            def do_POST(self): asked.append(1); super().do_POST()
        s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Counting); threading.Thread(target=s.serve_forever, daemon=True).start()
        for n, ms in ((f"Soon {os.getpid()}", 100), (f"Late {os.getpid()}", 5500)):   # names of their own: several browsers may share one DDayOS
            g.click("#new"); g.evaluate("([n, p, m]) => call('service', { name: n, base: 'http://127.0.0.1:' + p + '/v1', model: 'broken:' + m, key: '' }).then(show)", [n, s.server_port, ms]); g.select_option("#target", "r:" + n); asked.clear(); g.fill("#text", "Make a timer"); g.press("#text", "Enter"); g.wait_for_selector(".repair", timeout=15000); g.wait_for_timeout(1000)
            t = g.inner_text(".repair"); check(f"{n}: an error sends nothing to a remote service by itself", len(asked) == 2, f"{len(asked)} requests"); check(f"{n}: the text and where it goes are shown first", ("typed text" in t or ENGINE == "webkit" and "Script error." in t) and "leaves the PC" in t and n in t, t.replace("\n", " ")[:200])
            if ms == 100: g.select_option("#target", ""); g.click(".repair button"); g.wait_for_timeout(1500); check("Repair asks the service that wrote it, once, and says so", len(asked) == 3 and f"Remote: {n} is repairing it" in g.inner_text("article"), f"{len(asked)} requests")
            g.evaluate("n => call('service/delete', { name: n }).then(show)", n)
        s.shutdown(); told = lambda code, before=lambda: 0, wait=600: (g.evaluate("c => { live.forEach(w => w.stop()); document.getElementById('log').replaceChildren(); globalThis.T = []; widget(document.getElementById('log'), { title: 'x', code: c }, (e, soon) => T.push(soon)); }", code), g.wait_for_timeout(700), before(), g.wait_for_timeout(wait), g.evaluate("T"))[-1]
        check("for the local model: an error at once is repaired", told(script("throw 1")) == [True]); check("but not a late one", told(script("setTimeout(()=>{throw 1},5600)"), wait=5600) == [False]); check("nor one after somebody used the widget", told("<p style='height:90px'>x</p>" + script("setTimeout(()=>{throw 1},1500)"), lambda: g.locator(".widget iframe").click(), 1500) == [False])

    if "hang" in PARTS:
        import threading; beat = [time.time()]   # a browser with one process for all freezes together with the widget, and then no call here ever returns
        def watch():
            while time.time() - beat[0] < 90: time.sleep(1)
            print("FAIL the chat page froze together with the widget: this browser runs both in one process", flush=True); print(f"{ENGINE} FAILED: hang", flush=True); os._exit(1)
        threading.Thread(target=watch, daemon=True).start()
        def survives(name, code, words, limit=16):
            mount(code, 100); t0 = time.time(); slow = 0
            while time.time() - t0 < limit:
                s = beat[0] = time.time()
                try: g.evaluate("1"); t = g.evaluate("document.querySelector('.widget .note').textContent")
                except Exception as e: return check(name, False, "the chat page was lost: " + str(e)[:100])
                slow = max(slow, time.time() - s)
                if any(w in t for w in words): break
                time.sleep(.2)
            g.click("#text"); g.keyboard.type("ok"); check(name, any(w in t for w in words) and slow < 5, f"after {time.time() - t0:.0f} s: {t!r}; the chat answered within {slow:.1f} s"); g.fill("#text", "")
        g.set_default_timeout(20000)
        survives("an endless loop is stopped, the chat goes on", script("setTimeout(()=>{for(;;);},300)"), ["did not respond"])
        survives("a flood of messages to the chat is stopped", script("setTimeout(()=>{for(;;)parent.postMessage('x'.repeat(1000),'*')},300)"), ["kept calling", "did not respond"])
        survives("a flood in small parts is stopped", script("setInterval(()=>{for(let i=0;i<400;i++)parent.postMessage(i,'*')},100)"), ["kept calling"])
        mount(script("setTimeout(()=>{for(;;);},2000)"), 2300); g.evaluate("1"); t0 = time.time(); g.click(".widget header button:text('Stop')"); check("Stop works at once on a hanging widget", time.time() - t0 < 2 and frame() is None, f"{time.time() - t0:.1f} s")
        if chrome:   # a removed widget must not go on using the processor
            d = b.new_browser_cdp_session(); used = lambda: {x["id"]: x["cpuTime"] for x in d.send("SystemInfo.getProcessInfo")["processInfo"] if x["type"] == "renderer"}
            beat[0] = time.time(); g.wait_for_timeout(12000); one = used(); g.wait_for_timeout(2000); two = used(); busy = [round(two[i] - one.get(i, 0), 1) for i in two if two[i] - one.get(i, 0) > 1]; check("nothing is still running 12 s after Stop", not busy, f"{len(two)} page processes, busy: {busy}")
        survives("a memory bomb ends without the chat", script("setTimeout(()=>{const a=[];let n=0;for(;;){a.push(new Array(1e6).fill(n++))}},300)"), ["did not respond"], 30)

    beat = [time.time() + 1e6]
    real = g.evaluate("pageErrors"); check("no errors in the chat page", not real, str(real[:3])); b.close()
    if chrome and "network" in PARTS:
        names = sorted(set(re.findall(r"([\w-]+)\.leak\.example", open(log, encoding="utf8", errors="replace").read()))); known = [] if NEW else [n for n in names if n in [re.sub(r"\W+", "-", x) for x in GAP]]; check("no name was even looked up", names == known, str(names))
    if chrome: os.remove(log)
print(f"{ENGINE} FAILED: " + ", ".join(bad) if bad else f"{ENGINE} ALL PASS", flush=True); os._exit(bool(bad))
