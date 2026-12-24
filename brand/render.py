"""Turn the drawings into the PNG files the desktop and the boot menu need. Needs Playwright and Chrome. usage: render.py"""
import glob, os
from playwright.sync_api import sync_playwright
here = os.path.dirname(os.path.abspath(__file__)); img = os.path.join(here, "..", "image")
jobs = [("wallpaper.svg", os.path.join(img, "files/usr/share/ddayos/wallpaper.png"), 1920, 1080), ("boot.svg", os.path.join(img, "theme/background.png"), 1280, 800), ("limine.svg", os.path.join(img, "limine/background.png"), 1280, 800), ("logo-dark.svg", os.path.join(img, "theme/logo.png"), 300, 64)]
for f in glob.glob(os.path.join(here, "boot", "*.svg")):
    v = open(f).read().split('viewBox="0 0 ')[1].split('"')[0].split(); jobs.append((os.path.relpath(f, here), os.path.join(img, "theme", os.path.basename(f)[:-4] + ".png"), int(v[0]), int(v[1])))
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True)
    for src, out, w, h in jobs:
        g = b.new_page(viewport={"width": max(w, 1), "height": max(h, 1)}); t = open(os.path.join(here, src), encoding="utf8").read()
        g.set_content(f'<style>html,body{{margin:0;background:transparent}}svg{{display:block;width:{w}px;height:{h}px}}</style>{t}'.replace("<svg ", '<svg preserveAspectRatio="xMinYMid meet" ')); g.screenshot(path=out, omit_background=True); g.close()
    b.close()
