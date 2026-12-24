"""Make every brand file from the one description below. Needs fonttools and brotli. usage: make_brand.py FONT_DIR [--fonts]
The mark is a D made of two parts: a USB plug (the stem, with its two contact holes) and half a sun coming up behind it. Drawn for DDayOS."""
import os, sys
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset
here = os.path.dirname(os.path.abspath(__file__)); ui = os.path.join(here, "..", "host", "ui"); fonts = sys.argv[1]
GREEN, INK, PAPER = "#35c27a", "#0e1412", "#eef3ef"
# 64 x 64 grid. Stem 12..26, gap 4, half disc from x=30.
STEM = "M14 10h10a2 2 0 0 1 2 2v40a2 2 0 0 1-2 2H14a2 2 0 0 1-2-2V12a2 2 0 0 1 2-2zM16 19v8h6v-8zM16 37v8h6v-8z"
SUN = "M31 10a22 22 0 0 1 0 44z"
def mark(fg): return f'<path fill="{fg}" fill-rule="evenodd" d="{STEM}"/><path fill="{fg}" d="{SUN}"/>'
def tile(bg, fg, r=14): return f'<rect width="64" height="64" rx="{r}" fill="{bg}"/><g transform="translate(6.4 6.4) scale(.8)">{mark(fg)}</g>'
def svg(w, h, body, title="DDayOS"): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="{title}">{body}</svg>\n'
def write(p, t):
    os.makedirs(os.path.dirname(p), exist_ok=True); open(p, "w", encoding="utf8", newline="\n").write(t)
sans = os.path.join(fonts, "AtkinsonHyperlegibleNext[wght].ttf"); mono = os.path.join(fonts, "AtkinsonHyperlegibleMono[wght].ttf")
bold = instantiateVariableFont(TTFont(sans), {"wght": 750}); gs = bold.getGlyphSet(); cmap = bold.getBestCmap(); upm = bold["head"].unitsPerEm; capheight = bold["OS/2"].sCapHeight
def text(s, size, x, y, fill, track=0):
    o = ""; k = size / upm
    for c in s:
        g = cmap[ord(c)]; pen = SVGPathPen(gs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip(".")); gs[g].draw(TransformPen(pen, (k, 0, 0, -k, x, y))); o += f'<path fill="{fill}" d="{pen.getCommands()}"/>'; x += (gs[g].width) * k + track
    return o, x
def lockup(fg, name): b, x = text("DDayOS", 44, 66, 32 + 44 * capheight / upm / 2, name, -.4); return round(x + 4), f'<g>{mark(fg)}</g>{b}'
write(os.path.join(here, "mark.svg"), svg(64, 64, mark(GREEN))); write(os.path.join(here, "icon.svg"), svg(64, 64, tile(GREEN, INK)))
for n, fg, name in (("logo-dark", GREEN, PAPER), ("logo-light", "#0b7a45", INK)): w, b = lockup(fg, name); write(os.path.join(here, n + ".svg"), svg(w, 64, b))
write(os.path.join(ui, "icon.svg"), svg(64, 64, tile(GREEN, INK)))
# Wallpaper and boot background: the half sun, very large, cut by the horizon of the plug. Flat colour, no gradients: small file, no banding.
def wall(w, h):   # no words: desktop icons and the panel would sit on them, and the edges are cut off on other screen shapes
    r = h * .46; cx = w * .60; cy = h * .5; sw = r * .62; b = f'<rect width="{w}" height="{h}" fill="{INK}"/><path fill="#14201b" d="M{cx} {cy-r}a{r} {r} 0 0 1 0 {2*r}z"/><rect x="{cx-r*.22-sw}" y="{cy-r}" width="{sw}" height="{2*r}" rx="{r*.09}" fill="#14201b"/>'
    for k in (-.42, .42): b += f'<rect x="{cx-r*.22-sw*.72}" y="{cy+k*r-r*.18}" width="{sw*.44}" height="{r*.36}" fill="{INK}"/>'
    return svg(w, h, b)
write(os.path.join(here, "wallpaper.svg"), wall(1920, 1080)); write(os.path.join(here, "boot.svg"), wall(1280, 800))
# Limine centres its own text, so only the wordmark is in its picture.
w, b = lockup(GREEN, PAPER); write(os.path.join(here, "limine.svg"), svg(1280, 800, f'<rect width="1280" height="800" fill="{INK}"/><g transform="translate({640 - w * .75} 96) scale(1.5)">{b}</g>'))
# Boot menu parts, drawn as pictures by image/theme: one stretched middle and two ends for each menu row.
def row(n, fill):
    R = 8
    for part, w, h, d in (("nw", R, R, f"M{R} 0A{R} {R} 0 0 0 0 {R}H{R}z"), ("ne", R, R, f"M0 0A{R} {R} 0 0 1 {R} {R}H0z"), ("sw", R, R, f"M0 0A{R} {R} 0 0 0 {R} {R}V0z"), ("se", R, R, f"M0 {R}A{R} {R} 0 0 0 {R} 0H0z"), ("n", 4, R, f"M0 0h4v{R}h-4z"), ("s", 4, R, f"M0 0h4v{R}h-4z"), ("w", R, 4, f"M0 0h{R}v4h-{R}z"), ("e", R, 4, f"M0 0h{R}v4h-{R}z"), ("c", 4, 4, "M0 0h4v4h-4z")):
        write(os.path.join(here, "boot", f"{n}_{part}.svg"), svg(w, h, f'<path fill="{fill}" d="{d}"/>'))
row("select", GREEN); row("item", "#1a2520")
# UI fonts: Latin only, two families with one variable weight axis each.
if "--fonts" in sys.argv:
  for src, out in ((sans, "sans.woff2"), (mono, "mono.woff2")):
      f = TTFont(src, recalcTimestamp=False); s = subset.Subsetter(subset.Options(layout_features=["*"], flavor="woff2")); s.populate(unicodes=[*range(0x20, 0x250), *range(0x2010, 0x2060), 0x20AC, 0x2122, *range(0x2190, 0x2194), 0x2212, 0x2248, 0x2264, 0x2265]); s.subset(f); f.flavor = "woff2"; f.save(os.path.join(ui, out)); print(out, os.path.getsize(os.path.join(ui, out)))
