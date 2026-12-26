"use strict";
// Runs inside the sandboxed frame, before the widget. The walls are the frame's sandbox and the policy sent by widget.rs.
// This script adds two things: it closes gaps that some browsers leave open, and it makes ordinary small web code work here.
(() => {
  document.currentScript.remove(); // the widget finds an empty page
  if (parent === window || parent !== top) return; // only directly inside the chat
  // Kept from before the widget: it can replace every built-in later.
  const soon = setTimeout.bind(window), dataOf = Function.prototype.call.bind(Object.getOwnPropertyDescriptor(MessageEvent.prototype, "data").get);
  const own = Object.defineProperty, def = (o, k, value) => own(o, k, { value, writable: true, configurable: true });

  // ---- gaps. WebRTC is not covered by any page policy, and Chromium without Connection-Allowlist lets <link rel=prerender> out.
  for (const k of ["RTCPeerConnection", "webkitRTCPeerConnection", "mozRTCPeerConnection", "RTCIceGatherer", "RTCDataChannel", "WebTransport", "XSLTProcessor", "customElements", "CustomElementRegistry", "documentPictureInPicture"]) def(window, k, undefined);
  const BAD = "link,meta,base,iframe,frame,frameset,object,embed,portal,fencedframe", bad = new Set(BAD.split(","));
  const tags = new RegExp(`<(?=(?:[^\\s<>/]*:)?(?:${BAD.replaceAll(",", "|")})(?:[\\s/>]|$))`, "gi"), clean = h => String(h).replace(tags, "<x-");
  const D = Document.prototype, make = D.createElement, makeNS = D.createElementNS, parse = DOMParser.prototype.parseFromString;
  const name = n => { n = String(n); return bad.has(n.replace(/^.*:/, "").toLowerCase()) ? "x-" + n.replace(/^.*:/, "") : n; };
  def(D, "createElement", function (n, o) { return make.call(this, name(n)); });
  def(D, "createElementNS", function (ns, n) { return makeNS.call(this, ns, name(n)); });
  def(DOMParser.prototype, "parseFromString", function (h, t) { return parse.call(this, clean(h), t === "image/svg+xml" ? t : "text/html"); });
  const add = h => document.body.insertAdjacentHTML("beforeend", h);
  def(D, "write", (...h) => add(h.join(""))); def(D, "writeln", (...h) => add(h.join("") + "\n")); def(D, "open", () => document); def(D, "close", () => {}); def(D, "execCommand", () => false);
  def(DOMImplementation.prototype, "createDocument", undefined); if (Document.parseHTMLUnsafe) def(Document, "parseHTMLUnsafe", undefined);
  for (const [o, k] of [[Element, "innerHTML"], [Element, "outerHTML"], [ShadowRoot, "innerHTML"]]) {
    const d = Object.getOwnPropertyDescriptor(o.prototype, k), set = d.set; own(o.prototype, k, { ...d, set(h) { set.call(this, clean(h ?? "")); } });
  }
  for (const [o, k, at] of [[Element, "insertAdjacentHTML", 1], [Element, "setHTMLUnsafe", 0], [ShadowRoot, "setHTMLUnsafe", 0], [Range, "createContextualFragment", 0]]) {
    const f = o.prototype[k]; if (f) def(o.prototype, k, function (...a) { a[at] = clean(a[at]); return f.apply(this, a); });
  }
  // Links stay where they are, also with the middle button or the menu. Moving the frame itself is refused by the policy of the chat page.
  for (const k of ["click", "auxclick", "contextmenu", "dragstart"]) addEventListener(k, e => { if (e.composedPath().some(n => n.localName === "a" || n.localName === "area")) e.preventDefault(); }, true);

  // ---- the line to the chat page. It believes nothing that arrives there.
  let send = () => {}, errors = 0;
  const report = e => { if (errors++ < 3) send({ error: String(e?.message ?? e).slice(0, 300) }); };
  addEventListener("error", e => report(e.error ?? e.message)); addEventListener("unhandledrejection", e => report(e.reason));

  // ---- what small web code expects
  const store = () => { const m = new Map(); return { getItem: k => m.get(String(k)) ?? null, setItem: (k, v) => { m.set(String(k), String(v)); }, removeItem: k => { m.delete(String(k)); }, clear: () => m.clear(), key: i => [...m.keys()][i] ?? null, get length() { return m.size; } }; };
  def(window, "localStorage", store()); def(window, "sessionStorage", store()); // the real ones are refused; this one forgets
  const tell = t => { let p = document.querySelector("body>[role=alert]"); if (!p) { p = document.createElement("p"); p.setAttribute("role", "alert"); document.body.prepend(p); } p.textContent = t; };
  def(window, "alert", tell); def(window, "confirm", () => true); def(window, "prompt", () => null); def(window, "print", () => {});
  // The sandbox drops forms before the page hears of them. Tell it, and send nothing.
  const submit = (f, b) => { if (f.reportValidity()) f.dispatchEvent(new SubmitEvent("submit", { bubbles: true, cancelable: true, submitter: b })); };
  addEventListener("click", e => { const b = e.target.closest?.("button,input"); if (b?.form && ["submit", "image"].includes(b.type) && !e.defaultPrevented) { e.preventDefault(); submit(b.form, b); } });
  addEventListener("keydown", e => { const f = e.target.form; if (e.key === "Enter" && e.target.localName === "input" && f && !e.defaultPrevented && !f.querySelector("button:not([type=button],[type=reset]),[type=submit]")) { e.preventDefault(); submit(f, null); } });

  // ---- the two extras
  let sound;
  def(window, "beep", (hz = 880, ms = 150) => {
    sound ||= new AudioContext(); sound.resume(); const o = sound.createOscillator(), g = sound.createGain(), t = sound.currentTime, end = t + ms / 1000;
    o.frequency.value = hz; g.gain.setValueAtTime(.25, t); g.gain.setValueAtTime(.25, Math.max(t, end - .02)); g.gain.linearRampToValueAtTime(0, end); o.connect(g).connect(sound.destination); o.start(t); o.stop(end);
  });
  // <table class="chart">: a bar beside every number. No function to call: small models rewrite any function they are shown.
  const bars = t => {
    const rows = [...t.rows].map(r => [r.cells[r.cells.length - 1], r.cells.length]).filter(([c, n]) => n > 1 && c.localName === "td" && !c.querySelector("input")).map(([c]) => [c, Math.abs(parseFloat(c.textContent.replace(/[^\d.,-]/g, "").replace(/,(?=\d{3})/g, "").replace(",", ".")))]).filter(r => !isNaN(r[1]));
    const most = Math.max(...rows.map(r => r[1])) || 1;
    for (const [c, v] of rows) { const i = c.querySelector("i") ?? make.call(document, "i"), w = (v / most * 70).toFixed(1) + "%"; if (i.style.width !== w) i.style.width = w; if (!i.parentNode) c.prepend(i); }
  };
  const charts = root => { for (const t of [root, ...root.querySelectorAll?.("table.chart") ?? []]) { const c = t.closest?.("table.chart"); if (c) bars(c); } };

  // ---- start: the chat page sends the code once
  let scope = s => (0, eval)(s);
  const hook = root => {
    for (const e of [root, ...root.querySelectorAll?.("*") ?? []]) for (const a of [...e.attributes ?? []]) if (/^on/i.test(a.name)) {
      const k = a.name.toLowerCase(), text = a.value; e.removeAttribute(a.name); try { e[k] = scope(`(function(event){${text}\n})`); } catch (x) { report(x); }
    }
  };
  const start = ({ code, theme }) => {
    document.documentElement.dataset.theme = theme === "light" ? "light" : "dark";
    const d = parse.call(new DOMParser(), code, "text/html"), js = [];
    for (const s of d.querySelectorAll("script")) { if (s.src) report("Scripts from other places do not work here."); else if (!/json|template/.test(s.type)) js.push(s.textContent.replace(/^\s*<!-{2}/, "")); s.remove(); }
    const strip = r => { for (const e of r.querySelectorAll(BAD)) e.remove(); for (const t of r.querySelectorAll("template")) strip(t.content); }; strip(d);
    document.head.append(...d.head.querySelectorAll("style")); for (const a of d.body.attributes) document.body.setAttribute(a.name, a.value);
    document.body.append(...d.body.childNodes);
    new MutationObserver(l => { for (const m of l) if (m.target.closest?.("table.chart")) charts(m.target); for (const m of l) for (const n of m.addedNodes) if (n.nodeType === 1) { hook(n); charts(n); } }).observe(document, { subtree: true, childList: true });
    const later = new Set(["DOMContentLoaded", "load"]); // both are long past
    def(window, "$$scope", f => { scope = f; }); try { (0, eval)(`$$scope(s=>eval(s));\n${js.join("\n;\n")}`); } catch (e) { report(e); }
    hook(document.body); charts(document.body); for (const k of later) (k === "load" ? window : document).dispatchEvent(new Event(k));
  };
  addEventListener("message", function first(e) {
    if (e.source !== parent || !e.ports[0]) return;
    removeEventListener("message", first); const port = e.ports[0]; send = port.postMessage.bind(port);
    const tall = () => Math.ceil(document.documentElement.getBoundingClientRect().height); // told with every sign of life too: a frame out of sight is not watched
    // While a message is handled, any script here can read it from window.event, and with it the line itself. So code that a widget could have changed runs afterwards, in a task of its own.
    const heard = d => { if (d.ping) send({ pong: d.ping, height: tall() }); if (d.theme) document.documentElement.dataset.theme = d.theme === "light" ? "light" : "dark"; };
    port.onmessage = m => { const d = dataOf(m); soon(() => heard(d)); };
    new ResizeObserver(() => send({ height: tall() })).observe(document.documentElement);
    for (const k of ["pointerdown", "touchstart"]) addEventListener(k, e => { if (e.isTrusted) send({ pressed: true }); }, { capture: true, passive: true }); // before the widget has a say
    const d = dataOf(e); soon(() => { start(d); send({ height: tall() }); });
  });
})();
