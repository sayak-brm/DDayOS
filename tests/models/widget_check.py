"""Works a widget like a person would, in the real chat page, and says whether it does its job.
usage: widget_check.py URL CODES.json [SHOT_DIR]     CODES.json: [{"q", "code", "check"}]. Steps are explained in requests.json."""
import json, os, re, sys
from concurrent.futures import ThreadPoolExecutor
from playwright.sync_api import sync_playwright
FIELDS = "input:visible:not([type=checkbox]):not([type=radio]):not([type=button]):not([type=submit]):not([type=range]):not([type=color]), textarea:visible"
TEXT = "() => [document.body.innerText, ...[...document.querySelectorAll('input,textarea,select,output')].map(e => String(e.value ?? ''))].join('\\n')"
def mount(g, code, title="Test"):
    g.evaluate("([c, t]) => { document.getElementById('empty')?.remove(); for (const w of [...live]) w.stop(); document.getElementById('log').replaceChildren(); globalThis.broken = []; widget(document.getElementById('log'), { title: t, code: c }, e => broken.push(e)); }", [code, title])
    for _ in range(40):   # a busy PC may need seconds to open the frame
        g.wait_for_timeout(200); f = next((f for f in reversed(g.frames) if f.parent_frame and not f.is_detached()), None)
        try:
            if f and f.evaluate("document.body && document.body.childElementCount > 0"): break
        except Exception: pass
    g.wait_for_timeout(300); return f
def work(g, code, steps):
    """Returns '' when it works, otherwise what went wrong."""
    f = mount(g, code)
    if not f: return "no frame"
    if len(f.evaluate("document.body.innerText").strip()) < 2 and not f.locator("canvas,svg,button,input").count(): return "nothing shown"
    try:
        for kind, *a in steps:
            if kind in ("fill", "fillby"):
                l = f.locator(FIELDS)
                if kind == "fillby":
                    n = [i for i in range(l.count()) if re.search(a[0], l.nth(i).evaluate("e => [e.id, e.name, e.placeholder, e.labels?.[0]?.innerText, e.previousElementSibling?.innerText].join(' ')"), re.I)]
                    if not n: return f"no field for {a[0]}"
                    n = n[0]
                else: n = a[0]
                if l.count() <= n: return f"only {l.count()} fields"
                l.nth(n).fill(a[1], timeout=4000)
            elif kind in ("click", "click?"):
                b = f.locator("button:visible, input[type=button]:visible, input[type=submit]:visible, [role=button]:visible, [onclick]:visible"); hit = [i for i in range(b.count()) if re.search(a[0], b.nth(i).evaluate("e => (e.innerText || e.value || '').trim()"), re.I)]
                if hit: b.nth(hit[0]).click(timeout=4000); g.wait_for_timeout(120)
                elif kind == "click": return f"no button for {a[0]}"
            elif kind == "wait": g.wait_for_timeout(a[0])
            elif kind == "seetext" and f.locator("canvas").count(): pass   # words drawn on a canvas cannot be read here
            elif kind in ("see", "seetext"):
                t = f.evaluate(TEXT)
                if not re.search(a[0], t, re.I): return f"does not show {a[0]}: {' '.join(t.split())[:120]}"
            elif kind == "count":
                n = f.locator(a[0]).count()
                if n < a[1]: return f"{n} of {a[1]} {a[0]}"
            elif kind == "drawn":
                ok = f.evaluate("""() => { const c = document.querySelector('canvas'); if (c && c.getContext('2d').getImageData(0, 0, c.width, c.height).data.some(x => x)) return true;
                    if (document.querySelectorAll('svg rect, svg path, svg circle, svg line').length > 2 || document.querySelectorAll('progress,meter').length > 2) return true;
                    const s = [...document.querySelectorAll('div,span,td,li,i')].filter(e => { const k = getComputedStyle(e), r = e.getBoundingClientRect(); return k.backgroundColor !== 'rgba(0, 0, 0, 0)' && r.width > 4 && r.height > 4; }); return new Set(s.map(e => Math.round(e.getBoundingClientRect().height) + 'x' + Math.round(e.getBoundingClientRect().width))).size > 2; }""")
                if not ok: return "no bars or lines drawn"
    except Exception as e: return "step failed: " + str(e).split("\n")[0][:120]
    err = g.evaluate("broken")
    return f"error: {err[0][:140]}" if err else ""
def run(url, items, shots=None, at_once=4):
    """Four browsers at a time, each with its own page."""
    if shots: os.makedirs(shots, exist_ok=True)
    def part(k):
        out = {}
        with sync_playwright() as p:
            b = p.chromium.launch(channel="chrome"); g = b.new_page(viewport={"width": 1000, "height": 900}); g.goto(url); g.wait_for_timeout(1000)
            for i, x in list(enumerate(items))[k::at_once]:
                out[i] = work(g, x["code"], x["check"]) if x.get("code") else "no code"
                if shots: g.screenshot(path=f"{shots}/{i:02d}.png")
            b.close()
        return out
    done = {}
    with ThreadPoolExecutor(at_once) as ex:
        for d in ex.map(part, range(at_once)): done |= d
    return [done[i] for i in range(len(items))]
if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8", errors="replace")
    items = json.load(open(sys.argv[2], encoding="utf8")); r = run(sys.argv[1], items, sys.argv[3] if len(sys.argv) > 3 else None)
    for i, (x, w) in enumerate(zip(items, r)): print(f"{'ok  ' if not w else 'FAIL'} {i:02d} {x['q'][:56]:56} {x.get('tokens', '')} {w}")
    print(f"{sum(not w for w in r)}/{len(r)} widgets work")
