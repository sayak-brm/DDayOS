"use strict";
// Widgets in the chat page. The code in them is untrusted: it runs only in a sandboxed frame from an address of its own (see widgets.rs and frame.js).
// Whatever a frame sends is taken as a number, a mark or a short text to show. The one thing a message can start is a repair by the local model,
// and only in the first seconds, before anybody used the widget (see made() in app.js). Nothing goes to a remote service without a click.
const live = new Set(), MOST_LIVE = 3, SOON = 5000;
/** Somebody is typing a passphrase or key, or may be about to: then no widget starts by itself. */
const secrets = () => document.activeElement?.type === "password" || !$("panel").hidden;
/** What the person last pointed with in the chat page. A finger on a widget is not seen from out here, a mouse is. */
let finger = false;
for (const k of ["pointerdown", "pointermove"]) addEventListener(k, e => { finger = e.pointerType === "touch"; }, { capture: true, passive: true });

/** Show a widget in `to`. `w`: title, code, and id once it is saved. `broken` is told about the first error, and whether it came at once: in the first seconds and before anybody used the widget. */
function widget(to, w, broken) {
  const box = el("section", "widget"), bar = el("header"), name = el("strong", "", w.title), hold = el("div", "hold"), info = el("p", "note"), code = el("pre");
  const button = (text, f) => { const b = el("button", "", text); b.type = "button"; b.onclick = f; return b; };
  box.setAttribute("aria-label", "Widget: " + w.title); info.setAttribute("role", "status"); code.hidden = true; code.tabIndex = 0;
  let frame = null, port = null, timer = 0, waiting = 0, count = 0, told = false, note = "", pressed = -Infinity, taken = -Infinity, begun = 0, used = false, waiters = [];
  const say = t => { info.textContent = t; };
  // The widget may have taken over its frame, so its word for a press is not enough: the mouse must be over it. With a finger there is only its word.
  const over = () => frame !== null && (finger || frame.matches(":hover"));
  const self = {
    box,
    theme: t => port?.postMessage({ theme: t }),
    owns: source => frame && source === frame.contentWindow,
    flood: () => { if (++count > 300) self.stop("It was stopped: it kept calling the chat."); },
    /** Wait until the frame has answered, at most 0.6 s: whatever it reported before that, a press for example, has arrived by then. */
    answered: () => new Promise(done => { waiters.push(done); setTimeout(done, 600); port?.postMessage({ ping: 1 }); }),
    again: () => { const last = taken; taken = performance.now(); return taken - last < 10000; },
    /** The focus is in the frame: somebody used it, or it took the focus. Either way an error is no longer one of the start. */
    look: () => { if (frame && document.activeElement === frame) used = true; },
    took: () => frame !== null && document.activeElement === frame && performance.now() - pressed > 1000,
    stop: why => {
      if (!frame) return;
      clearInterval(timer); port?.close(); frame.remove(); frame = port = null; live.delete(self); run.textContent = "Run"; say(why || "Stopped."); hold.hidden = true;
    },
    start: (plain = false, byHand = false) => {
      self.stop(); if (secrets() && !(byHand && document.activeElement?.type !== "password")) { hold.hidden = true; run.textContent = "Run"; return say("Not started, because the settings are open or you are typing a passphrase or key. Press Run when you are done."); }
      if (!status.frame) return say("Widgets cannot run: DDayOS could not open an address for them.");
      while (live.size >= MOST_LIVE) live.values().next().value.stop("Paused, because newer widgets are open.");
      frame = el("iframe"); hold.hidden = false; hold.replaceChildren(frame); say(note); run.textContent = "Stop"; waiting = count = 0; let loads = 0;
      frame.title = "Widget: " + w.title; frame.setAttribute("sandbox", "allow-scripts"); frame.referrerPolicy = "no-referrer"; frame.style.height = "8rem";
      frame.onload = () => {
        if (++loads > 1) return self.stop("It was stopped: it tried to open another page.");
        waiting = 0; begun = performance.now(); const line = new MessageChannel(); port = line.port1; port.onmessage = heard;
        frame.contentWindow.postMessage({ code: w.code, theme: document.documentElement.dataset.theme }, "*", [line.port2]);
      };
      // A name of its own for every widget: a different site for the browser, so one that hangs stops neither the chat nor the next widget.
      const own = plain ? (location.hostname === "localhost" ? "127.0.0.1" : "localhost") : "w" + [...crypto.getRandomValues(new Uint8Array(6))].map(x => x.toString(16).padStart(2, "0")).join("") + ".localhost";
      frame.src = `http://${own}:${status.frame}/`;
      timer = setInterval(() => {
        count = 0; if (!port) { if (++waiting === 12) plain ? self.stop("The widget could not be opened.") : self.start(true); return; } // a browser that does not know such names; a busy PC may need a few seconds
        if (++waiting > 8) return self.stop("It was stopped: it did not respond."); port.postMessage({ ping: 1 });
      }, 1000);
      live.add(self);
    },
  };
  function heard(e) {
    if (++count > 300) return self.stop("It was stopped: it kept calling the chat.");
    const m = e.data; if (!m || typeof m !== "object" || !frame) return;
    if (m.pong) { waiting = 0; waiters.splice(0).forEach(f => f()); }
    if (m.pressed) { used = true; if (over()) pressed = performance.now(); }
    if (Number.isFinite(m.height)) frame.style.height = Math.min(Math.max(m.height, 40), 640) + "px";
    if (typeof m.error === "string" && !told) { told = true; const t = m.error.slice(0, 300); say("Error in the widget: " + t); self.look(); broken?.(t, !used && performance.now() - begun < SOON); }
  }
  const run = button("Run", () => { if (frame) self.stop(); else self.start(false, true); });
  const save = button("Save", async () => {
    const t = prompt("Name in your library", w.title); if (t === null) return;
    try { const s = await call("widget/save", { title: t, code: w.code }); w.id = s.id; retitle(s.title); save.hidden = true; const l = await shelf(); say(l.lasting ? "Saved in Widgets." : "Kept until DDayOS stops. Nothing lasting is set up here: download it to keep it."); } catch (e) { say(e.message); }
  });
  save.hidden = !!w.id;
  // A text file, not a page: opened outside DDayOS it must not run without the sandbox.
  const load = button("Download", () => { const a = el("a"); a.href = URL.createObjectURL(new Blob([JSON.stringify({ title: w.title, code: w.code })], { type: "application/json" })); a.download = w.title.replace(/[^\p{L}\p{N} _-]/gu, "").trim().slice(0, 40).replace(/^$/, "widget") + ".widget.json"; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 10000); });
  const look = button("Code", () => { code.textContent = w.code; code.hidden = !code.hidden; });
  function retitle(t) { w.title = t; name.textContent = t; box.setAttribute("aria-label", "Widget: " + t); }
  self.retitle = retitle;
  bar.append(el("span", "", "AI widget:"), name, run, save, load, look, el("p", "mark", "Widget written by the AI. Never type a passphrase or key into it."));
  box.append(bar, hold, info, code); to.append(box);
  if (w.whole === false) { note = "The model ran out of room, so this widget may be incomplete."; }
  self.start(); return self;
}
addEventListener("message", e => { for (const w of live) if (w.owns(e.source)) w.flood(); }); // read only to count
addEventListener("themechange", e => live.forEach(w => w.theme(e.detail)));
const isField = e => e?.matches?.("input,textarea,select");
let field = null, byKey = false;
const typing = e => {
  if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
  if (e.type === "keydown") byKey = e.key === "Tab"; else if (isField(e.target)) byKey = false;
  if (!isField(e.target)) return;
  field = e.target;
  // For a passphrase or key, stopping a widget afterwards is too late: every widget is removed before the first letter.
  if (field.type === "password" && live.size) { live.forEach(w => w.stop("Stopped, because you were about to type a passphrase or key.")); field.focus(); }
};
addEventListener("focusin", typing); addEventListener("keydown", typing, true);
// The keyboard belongs to the chat while you type there. When the focus is in a widget although nobody pressed on it or used Tab, it took it.
// (The "inert" attribute would be the obvious way, but Chromium 131 and Firefox 132 let the widget have the keys all the same.)
const guard = async () => {
  const w = [...live].find(w => w.took()); if (!w || !field || byKey || w.asked) return;
  w.asked = true; await w.answered(); w.asked = false; if (!w.took() || byKey) return;
  // Once may be a mistake of ours, on a very busy PC. Then the chat only takes the keyboard back.
  if (w.again()) w.stop("It was stopped: it took the keyboard while you were typing."); else return field.focus();
  for (const t of [0, 50, 200]) setTimeout(() => { if (document.activeElement === document.body) field.focus(); }, t);
};
addEventListener("blur", () => { setTimeout(() => live.forEach(w => w.look())); for (const t of [80, 250]) setTimeout(guard, t); }, true);

// ---- the library
/** The newest widget of this chat or the last one opened: what "make it bigger" is about. */
let current = null;
async function shelf() {
  const l = await call("widgets"), box = $("saved"); box.replaceChildren();
  $("lasting").textContent = l.lasting ? "Saved on this stick or in your saved area. Not checked by anyone: a widget can be wrong." : "Nothing lasting is set up in this session, so these are gone when DDayOS stops. Download what you want to keep.";
  for (const w of l.widgets) {
    const row = el("div", "item"), d = el("div", "", w.title), b = (t, f) => { const x = el("button", "", t); x.type = "button"; x.onclick = async () => { $("shelfproblem").textContent = ""; try { await f(); } catch (e) { $("shelfproblem").textContent = e.message; } }; return x; };
    row.append(d, b("Open", async () => openWidget(await call("widget/open", { id: w.id }))),
      b("Rename", async () => { const t = prompt("New name", w.title); if (t !== null) { await call("widget/save", { id: w.id, title: t }); await shelf(); } }),
      b("Delete", async () => { if (confirm(`Delete “${w.title}”?`)) { await call("widget/delete", { id: w.id }); await shelf(); } }));
    box.append(row);
  }
  if (!l.widgets.length) box.append(el("p", "", "Nothing saved yet. Ask for a tool in the chat, for example a timer, and press Save on it."));
  return l;
}
/** Open a saved widget in the chat, where it can also be changed by asking. */
function openWidget(w) {
  $("empty")?.remove(); drawer("");
  const a = el("article"); $("log").append(a); current = { title: w.title, code: w.code }; talk.push({ role: "user", content: "Open my widget " + w.title }, { role: "assistant", content: "WIDGET " + w.title });
  widget(a, w); a.scrollIntoView({ block: "nearest" });
}
$("file").onchange = async () => {
  const f = $("file").files[0]; $("file").value = ""; $("shelfproblem").textContent = ""; if (!f) return;
  try {
    if (f.size > 400000) throw 0; const w = JSON.parse(await f.text());
    if (typeof w.title !== "string" || typeof w.code !== "string") throw 0;
    openWidget({ title: w.title.replace(/\p{C}/gu, "").slice(0, 60) || "Widget", code: w.code });
  } catch { $("shelfproblem").textContent = "This is not a DDayOS widget file."; }
};
