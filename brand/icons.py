"""Program icons for the wizard, from brand/icon.svg. Needs Playwright, Chrome and Pillow. usage: icons.py"""
import io, os
from PIL import Image
from playwright.sync_api import sync_playwright
here = os.path.dirname(os.path.abspath(__file__)); out = os.path.join(here, "..", "wizard", "app", "icons"); os.makedirs(out, exist_ok=True)
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True); g = b.new_page(viewport={"width": 1024, "height": 1024})
    g.set_content('<style>body{margin:0;background:transparent}svg{display:block;width:1024px}</style>' + open(os.path.join(here, "icon.svg"), encoding="utf8").read()); i = Image.open(io.BytesIO(g.screenshot(omit_background=True))).convert("RGBA"); b.close()
r = lambda n: i.resize((n, n), Image.LANCZOS)
r(32).save(os.path.join(out, "32x32.png")); r(128).save(os.path.join(out, "128x128.png")); r(256).save(os.path.join(out, "128x128@2x.png")); r(512).save(os.path.join(out, "icon.png"))
r(256).save(os.path.join(out, "icon.ico"), sizes=[(n, n) for n in (16, 24, 32, 48, 64, 256)]); r(1024).save(os.path.join(out, "icon.icns"))
