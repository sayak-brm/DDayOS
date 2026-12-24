"""Everyday requests through a running DDayOS with a model: does it pick the right action, and does the widget work?
usage: everyday.py URL OUT.json [tune|held] [SHOT_DIR]    Uses the model that is loaded. The requests and what counts as right are in requests.json.
A widget that fails with an error is sent back for repair up to twice, as the chat page does. Needs playwright and Chrome."""
import json, os, re, sys, time, urllib.request
from playwright.sync_api import sync_playwright
from widget_check import work
sys.stdout.reconfigure(encoding="utf8", errors="replace")
url, out = sys.argv[1:3]; which = sys.argv[3] if len(sys.argv) > 3 else "held"; shots = sys.argv[4] if len(sys.argv) > 4 else None
if shots: os.makedirs(shots, exist_ok=True)
OLD = {"Counter": "<output id=n>0</output><button onclick='n.value=++c'>Count</button><script>let c=0;</script>", "Stopwatch": "<output id=t>0</output><button id=b>Start</button><script>let s=0,i;b.onclick=()=>{i?(clearInterval(i),i=0):i=setInterval(()=>t.value=++s,1000)}</script>",
       "Egg timer": "<output id=t>300</output><button id=b>Start</button><script>let s=300;b.onclick=()=>setInterval(()=>{if(s>0)t.value=--s},1000)</script>"}
state = json.load(urllib.request.urlopen(url + "api/status"))["engine"]["state"]
def ask(b):
    r = urllib.request.Request(url + "api/chat", json.dumps(b).encode(), {"Content-Type": "application/json"}); a = {"text": "", "thinking": 0}
    for l in urllib.request.urlopen(r, timeout=900):
        if l.startswith(b"data: "):
            v = json.loads(l[6:]); a["text"] += v.pop("text", ""); a["thinking"] += len(v.pop("thinking", "")); a.update({k: x for k, x in v.items() if k in ("keep", "map", "card", "widget", "error", "sources", "phrases")})
    return a
done = []; t0 = time.time()
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome"); g = b.new_page(viewport={"width": 1000, "height": 900}); g.goto(url); g.wait_for_timeout(1000)
    for r in json.load(open(os.path.join(os.path.dirname(__file__), "requests.json"), encoding="utf8"))[which]:
        m = []; w = None
        if r.get("widget"): m = [{"role": "user", "content": f"Make a {r['widget'].lower()}"}, {"role": "assistant", "content": "WIDGET " + r["widget"]}]; w = {"title": r["widget"], "code": OLD.get(r["widget"], "<p>x</p>")}
        t = time.time(); a = ask({"messages": m + [{"role": "user", "content": r["q"]}], **({"widget": w} if w else {})}); x = {"q": r["q"], "ok": r["ok"], "seconds": round(time.time() - t, 1), "keep": a.get("keep", "")[:80], "text": a["text"][:300], "error": a.get("error")}
        x["action"] = next((k for k in ("SEARCH", "CARD", "MAP", "WIDGET", "CHANGE") if a.get("keep", "").startswith(k)), "ANSWER"); x["right"] = x["action"] in r["ok"]
        if x["action"] == "ANSWER" and a.get("sources"): x["card"] = True
        if r["ok"] in (["WIDGET"], ["CHANGE"]):
            steps = r.get("check", []); code = a.get("widget", {}).get("code", ""); x["first"] = work(g, code, steps) if code else "no widget"; x["repairs"] = 0; x["final"] = x["first"]
            while code and g.evaluate("broken")[:1] and x["repairs"] < 2:
                e = g.evaluate("broken")[0]; x["repairs"] += 1; f = ask({"messages": [{"role": "user", "content": r["q"]}], "widget": {"title": "Widget", "code": code}, "fix": e}); code = f.get("widget", {}).get("code", ""); x["final"] = work(g, code, steps) if code else "no widget after the repair"
            x["code"] = code; x["lines"] = code.count("\n") + 1
            if shots: g.screenshot(path=f"{shots}/{len(done):02d}.png")
        done.append(x); print(f"{'ok   ' if x['right'] else 'WRONG'} {x['seconds']:5.1f} s {x['q'][:52]:52} {x['action']:7}" + (f" {'works' if not x['final'] else 'FAILS: ' + x['final'][:110]}{' after ' + str(x['repairs']) + ' repairs' if x['repairs'] else ''}" if "final" in x else "") + (f" {x['error']}" if x["error"] else ""), flush=True)
        json.dump({"model": state["model"], "device": state["device"], "set": which, "requests": done}, open(out, "w", encoding="utf8"), indent=1, ensure_ascii=False)
    b.close()
w = [x for x in done if "final" in x]
print(f"{state['model']}, {which}: right action {sum(x['right'] for x in done)}/{len(done)}; widgets that work: {sum(not x['first'] for x in w)}/{len(w)} at once, {sum(not x['final'] for x in w)}/{len(w)} after repairs; {time.time() - t0:.0f} s")
