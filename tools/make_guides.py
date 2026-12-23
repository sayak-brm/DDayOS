"""Turn guides/ into finished pages in the DDayOS folder, and the emergency cards into cards the chat reads first.
Called by build_folder.py. usage: make_guides.py OUT_DIR"""
import glob, html, json, os, re, shutil, sys
REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
def read(*p): return open(os.path.join(REPO, *p), encoding="utf8").read()
def write(p, t): os.makedirs(os.path.dirname(p), exist_ok=True); open(p, "w", encoding="utf8", newline="\n").write(t)
def page(meta, body, up, name):
    icon = lambda i: f'<svg class="icon"><use href="#i-{i}"/></svg>'; here = ' aria-current="page"' if name == "survival/index.html" else ""
    return f"""<!doctype html>
<html lang="en" data-theme="dark">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{meta['title']}. DDayOS</title><link rel="icon" href="{up}style/icon.svg"><link rel="stylesheet" href="{up}style/base.css"><link rel="stylesheet" href="{up}style/guides.css"><script src="{up}style/theme.js"></script><script src="{up}style/frame.js" defer></script>
</head>
<body>
{read('host', 'ui', 'icons.html').strip()}
<div class="frame">
<nav class="rail" aria-label="DDayOS">
  <a class="brand" href="{up}survival/index.html"><svg><use href="#i-mark"/></svg>DDayOS</a>
  <a class="go" data-app="" hidden>{icon('chat')}Chat</a>
  <a class="go" data-app="map.html" hidden>{icon('map')}Maps</a>
  <a class="go" href="{up}survival/index.html"{here}>{icon('aid')}Emergency</a>
  <div class="foot"><button class="go" type="button" data-theme-button>{icon('theme')}<span>Light</span></button></div>
</nav>
<div class="page"><article>
<h1>{meta['title']}</h1>
{f'<p class="lead">{meta["lead"]}</p>' if meta.get('lead') else ''}
{'<p class="noprint"><button type="button" data-print>Print this page</button></p>' if meta.get('print') else ''}
{body.strip()}
</article></div>
</div>
</body>
</html>
"""
FRAME = '''"use strict";
// Opened through DDayOS the pages link back to the chat and the maps. Opened as plain files there is no program to link to.
if (location.protocol === "http:") document.querySelectorAll("[data-app]").forEach(a => { a.href = location.pathname.split("/pages/")[0] + "/" + a.dataset.app; a.hidden = false; });
document.querySelectorAll("[data-print]").forEach(b => { b.onclick = () => print(); });
'''
def text(h):
    h = re.sub(r"<dt>(.*?)</dt>\s*<dd>", r"\n\1: ", h, flags=re.S); h = re.sub(r"\s*\n\s*", " ", h); h = re.sub(r"<(li|p|dl|ul|ol|dd|dt)\b[^>]*>", "\n", h)
    return re.sub(r"\n\s*\n+", "\n", html.unescape(re.sub(r"<[^>]+>", "", h))).strip()
def make(out):
    docs = os.path.join(out, "docs"); base = os.path.join(docs, "html")
    for f in glob.glob(os.path.join(REPO, "guides", "**", "*.*"), recursive=True):
        rel = os.path.relpath(f, os.path.join(REPO, "guides")).replace(os.sep, "/")
        if rel == "guides.css": continue
        to = os.path.join(base, *rel.split("/")); os.makedirs(os.path.dirname(to), exist_ok=True)
        if not rel.endswith(".html"): shutil.copyfile(f, to); continue
        s = open(f, encoding="utf8").read(); m = re.match(r"<!--(\{.*?\})-->", s); write(to, page(json.loads(m[1]), s[m.end():], "../" * rel.count("/"), rel))
    st = os.path.join(base, "style"); os.makedirs(st, exist_ok=True); shutil.copyfile(os.path.join(REPO, "guides", "guides.css"), os.path.join(st, "guides.css")); write(os.path.join(st, "frame.js"), FRAME)
    for n in ("base.css", "theme.js", "icon.svg", "sans.woff2", "mono.woff2"): shutil.copyfile(os.path.join(REPO, "host", "ui", n), os.path.join(st, n))
    n = 0
    for i, ask, title, body in re.findall(r'<section id="([\w-]+)" data-ask="([^"]*)"><h2>(.*?)</h2>(.*?)</section>', read("guides", "survival", "cards.html"), re.S):
        write(os.path.join(docs, "cards", f"card-{i}.txt"), f"title: {text(title)}\nsource: DDayOS emergency cards\nlink: docs/html/survival/cards.html#{i}\nkeywords: {ask}\n\n{text(body)}\n"); n += 1
    print(f"guides made, {n} emergency cards for the chat")
if __name__ == "__main__": make(sys.argv[1])
