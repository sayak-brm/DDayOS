"use strict";
const $ = id => document.getElementById(id);
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
let status = null, talk = [], busy = null, targets = "";

async function call(path, body) {
  const r = await fetch("api/" + path, body === undefined ? {} : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  const v = await r.json().catch(() => ({ error: "DDayOS did not answer properly." }));
  if (!r.ok) throw new Error(v.error || "Something went wrong.");
  return v;
}

// ---- state shown at the top and in settings
function show(s) {
  status = s;
  const e = s.engine.state;
  $("state").textContent = e.phase === "ready" ? `${e.model} on ${e.device}, ${e.tokens_per_second.toFixed(0)} tokens/s` : e.message || "Local model is off";
  $("maps").hidden = !s.maps; $("guides").hidden = !s.guides; $("library").hidden = !s.library.url; if (s.library.url) $("library").href = s.library.url;
  $("hardware").textContent = `This PC: ${s.engine.ram_gib.toFixed(0)} GB memory, ${s.engine.free_gib.toFixed(0)} GB free. ` +
    (s.engine.gpus === null ? "Looking for a graphics card." : s.engine.gpus.length ? s.engine.gpus.map(g => g.name).join(", ") + "." : "No usable graphics card.");
  const box = $("models"); box.replaceChildren();
  for (const m of s.engine.models) {
    const row = el("div", "item"), d = el("div", "", m.name), on = e.model === m.name && ["ready", "loading"].includes(e.phase);
    d.append(el("small", "", `${m.gib.toFixed(1)} GiB. ${m.note}${m.file === s.engine.best ? ". Recommended here" : ""}`));
    const b = el("button", "", on ? (e.phase === "loading" ? "Loading…" : "Reload") : "Use");
    b.disabled = e.phase === "loading" && on;
    b.onclick = () => {
      if (!m.fits && !confirm("This model needs more memory than this PC has. The PC may become very slow. Try anyway?")) return;
      act(call("model", { file: m.file, cpu: $("cpu").checked }));
    };
    row.append(d, b); box.append(row);
  }
  if (e.phase !== "off") { const b = el("button", "", "Turn the local model off"); b.onclick = () => act(call("model", {})); box.append(b); }
  const list = $("services"); list.replaceChildren();
  for (const v of s.services) {
    const row = el("div", "item"), d = el("div", "", v.name);
    d.append(el("small", "", `${v.model} at ${v.base}. ${v.saved ? "Saved, encrypted" : "Until you stop DDayOS"}${v.clear_text ? ". Not protected on the network" : ""}`));
    const b = el("button", "", "Remove");
    b.onclick = () => { let pass; if (v.saved) { live.forEach(w => w.stop()); pass = prompt("Passphrase, to remove the saved key"); if (pass === null) return; } act(call("service/delete", { name: v.name, pass })); };
    row.append(d, b); list.append(row);
  }
  $("unlock").hidden = !s.vault.exists || s.vault.unlocked; $("lock").hidden = !s.vault.unlocked;
  const names = JSON.stringify([e.model, s.services.map(v => v.name)]);
  if (names !== targets) {
    targets = names;
    const was = $("target").value;
    $("target").replaceChildren(new Option("Local model (stays on this PC)", ""), ...s.services.map(v => new Option("Remote: " + v.name, "r:" + v.name)));
    $("target").value = was;
    if ($("target").selectedIndex < 0) $("target").value = "";
  }
  where();
}
function where() {
  const t = $("target").value, v = t && status.services.find(x => "r:" + x.name === t);
  $("where").className = v ? "out" : "";
  $("where").textContent = v ? `Leaves this PC: sent to ${v.base}` : "Stays on this PC. Answers can be wrong: check medical and safety advice in the library.";
  $("send").disabled = !!busy || (!v && !["ready", "crashed"].includes(status.engine.state.phase));
}
async function act(p) { $("problem").textContent = ""; try { show(await p); return true; } catch (e) { $("problem").textContent = e.message; return false; } }
async function refresh() {
  try { show(await call("status")); setTimeout(refresh, status.engine.state.phase === "loading" || !status.library.url ? 1000 : 5000); }
  catch { $("state").textContent = "DDayOS has stopped. Close this page."; $("send").disabled = true; setTimeout(refresh, 5000); }
}

// ---- answers: built from text nodes only, never from HTML
function inline(to, text) {
  for (const p of text.split(/(`[^`\n]+`|\*\*[^*\n]+\*\*)/)) {
    if (/^`.+`$/.test(p)) to.append(el("code", "", p.slice(1, -1)));
    else if (/^\*\*.+\*\*$/.test(p)) to.append(el("strong", "", p.slice(2, -2)));
    else if (p) to.append(p);
  }
}
function render(box, text) {
  box.replaceChildren();
  text.split(/```/).forEach((part, i) => {
    if (i % 2) {
      const nl = part.indexOf("\n"), code = nl < 0 ? "" : part.slice(nl + 1), wrap = el("div", "code"), bar = el("div", "bar"), copy = el("button", "", "Copy");
      copy.type = "button"; copy.onclick = () => navigator.clipboard.writeText(code).then(() => { copy.textContent = "Copied"; });
      bar.append(copy);
      const pre = el("pre"); pre.append(el("code", "", code)); wrap.prepend(bar, pre); box.append(wrap);
      return;
    }
    let list = null;
    for (const line of part.split("\n")) {
      const li = line.match(/^\s*(?:[-*•]|(\d+)[.)])\s+(.*)/), h = line.match(/^#{1,6}\s+(.*)/);
      if (li) {
        const kind = li[1] ? "ol" : "ul";
        if (!list || list.localName !== kind) { list = el(kind); if (li[1]) list.start = +li[1]; box.append(list); }
        const e = el("li"); inline(e, li[2]); list.append(e); continue;
      }
      if (!line.trim()) continue;
      list = null;
      const e = el(h ? "h3" : "p"); inline(e, h ? h[1] : line); box.append(e);
    }
  });
}
function empty() {
  const e = el("div"); e.id = "empty"; e.append(el("h1", "", "What do you need to know?"), el("p", "", "Everything runs on this PC, without internet. Ask, look something up, find a place, or have a small tool made: a timer, a calculator, a list."));
  for (const q of ["How do I make river water safe to drink?", "How do I treat a small burn?", "Make a timer for boiling eggs."]) {
    const b = el("button", "", q); b.type = "button"; b.onclick = () => { $("text").value = q; $("text").focus(); }; e.append(b);
  }
  $("log").replaceChildren(e);
}

async function ask(question) {
  $("empty")?.remove();
  talk.push({ role: "user", content: question });
  const a = el("article"); $("log").append(el("div", "me", question), a);
  const kept = await answer(a, {});
  if (kept) talk.push({ role: "assistant", content: kept }); else { talk.pop(); $("text").value ||= question; }
}
/** Stream one answer into `a`. Returns what the model should remember of it. `more.fix`: an error to repair in the current widget, by whoever wrote it (`more.service`). */
async function answer(a, more, repairs = 0) {
  const t = $("target").value, service = more.fix ? more.service : t ? t.slice(2) : undefined, log = $("log"), messages = talk.slice(); if (more.fix) messages.splice(0, messages.length, { role: "user", content: more.asked });
  if (!more.fix) { a.className = service ? "remote" : "local"; a.append(el("p", "from", service ? `Remote: ${service}` : `Local: ${status.engine.state.model}`)); }
  const think = el("details", "think"), thought = el("div"); think.append(el("summary", "", "Thinking"), thought); think.hidden = true;
  const line = el("p", "status", "…"), body = el("div", "answer"); a.append(think, line, body);
  let text = "", kept = "", due = false;
  const near = () => log.scrollHeight - log.scrollTop - log.clientHeight < 120, down = n => { if (n) log.scrollTop = log.scrollHeight; };
  if (!more.fix) log.scrollTop = log.scrollHeight;
  busy = new AbortController(); $("stop").hidden = false; $("send").hidden = true; where();
  try {
    const r = await fetch("api/chat", { method: "POST", headers: { "Content-Type": "application/json" }, signal: busy.signal, body: JSON.stringify({ messages, service, widget: current ?? undefined, fix: more.fix }) });
    const read = r.body.pipeThrough(new TextDecoderStream()).getReader(); let rest = "";
    for (;;) {
      const { value, done } = await read.read(); if (done) break;
      rest += value; const parts = rest.split("\n\n"); rest = parts.pop();
      for (const p of parts) {
        const v = JSON.parse(p.slice(6)), n = near();
        if (v.keep) kept = v.keep;
        if (v.status) { line.textContent = v.status; line.hidden = false; a.append(line); }
        if (v.note) a.append(el("p", "note", v.note));
        if (v.error) a.append(el("p", "error", v.error));
        if (v.thinking) { think.hidden = false; thought.append(v.thinking); thought.scrollTop = thought.scrollHeight; }
        if (v.sources?.length) {
          const u = el("ol", "sources");
          v.sources.forEach((s, i) => { const li = el("li", "", `[${i + 1}] `); li.append(link(s.url, s.title), ` (${s.book})`); u.append(li); });
          a.append(u);
        }
        if (v.card) { const c = el("section", "card"); c.append(el("h3", "", v.card.title)); v.card.text.split("\n").forEach(x => c.append(el("p", "", x))); c.append(link(v.card.url, "Open all emergency cards")); body.before(c); }
        if (v.map !== undefined) body.before(await place(v.map));
        if (v.widget) made(a, v.widget, more, repairs, service);
        if (v.text) { text += v.text; line.hidden = true; if (!due) { due = true; requestAnimationFrame(() => { due = false; const k = near(); render(body, text); down(k); }); } }
        down(n);
      }
    }
  } catch (e) { a.append(e.name === "AbortError" ? el("p", "note", "Stopped.") : el("p", "error", "The connection to DDayOS broke off.")); }
  line.hidden = true; render(body, text);
  busy = null; $("stop").hidden = true; $("send").hidden = false; where();
  return kept || text;
}
/** A link, only to our own pages or the document library on this PC. */
function link(url, text) {
  const ok = /^(http:\/\/127\.0\.0\.1:\d+\/content|pages)\//.test(url), k = el(ok ? "a" : "span", "", text);
  if (ok) { k.href = url; k.target = "_blank"; k.rel = "noreferrer noopener"; }
  return k;
}
async function place(name) {
  const c = el("section", "card"), p = await places.one(name).catch(() => null), k = el("a", "button", "Open the map");
  c.append(el("h3", "", p ? p.name : "Map")); if (p) c.append(el("p", "", p.land === "Coordinates" ? "" : `${p.land}. ${places.text(p)}`));
  if (!p) c.append(el("p", "", name ? `“${name}” is not in the list of towns. You can look for it on the map.` : "Look for the place on the map."));
  k.href = "map.html" + (p ? "?" + new URLSearchParams({ at: `${p.lat},${p.lng}`, name: p.name }) : ""); k.target = "_blank"; k.rel = "noopener"; c.append(k); return c;
}
/** A widget has arrived: show it. If it fails at once, the local model that wrote it repairs it. Otherwise, and always with a remote service, a person decides:
 *  the error is text chosen by the widget, and may hold what was typed into it. */
function made(a, v, more, repairs, service) {
  const asked = more.asked ?? talk.at(-1).content, w = { title: v.title || current?.title || "Widget", code: v.code, whole: v.whole };
  current?.view?.stop("The newer version is below."); if (more.fix) more.old.box.remove();
  const view = widget(a, w, (error, soon) => {
    if (repairs >= 2 || current?.view !== view) return;
    const go = async () => {
      if (busy || current?.view !== view) return false;
      a.append(el("p", "note", service ? `Remote: ${service} is repairing it.` : "Repairing it.")); await answer(a, { fix: error, asked, old: view, service }, repairs + 1); return true;
    };
    if (soon && !service) return go();
    const box = el("div", "repair"), b = el("button", "", "Repair"); b.type = "button"; b.onclick = () => { if (!busy) { box.remove(); go(); } };
    box.append(el("p", "note", service ? `To repair it, this leaves the PC and goes to ${service}: your request, the code of the widget, and this text from it:` : "The local model can try to repair it. It reads the code of the widget and this text from it:"), el("pre", "", error), b); a.append(box);
  });
  current = { title: w.title, code: w.code, view, toJSON: () => ({ title: w.title, code: w.code }) };
}

$("ask").onsubmit = e => { e.preventDefault(); const q = $("text").value.trim(); if (!q || busy || $("send").disabled) return; $("text").value = ""; ask(q); };
$("text").onkeydown = e => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); $("ask").requestSubmit(); } };
$("stop").onclick = () => busy?.abort();
$("new").onclick = () => { busy?.abort(); talk = []; live.forEach(w => w.stop()); current = null; empty(); $("text").focus(); };
$("target").onchange = where;
/** The side panels, one at a time. */
const sides = { panel: "settings", shelf: "shelfbutton" };
function drawer(name) {
  for (const [p, b] of Object.entries(sides)) { if (!$(p).hidden && !name) $(b).focus(); $(p).hidden = p !== name; $(b).setAttribute("aria-expanded", String(p === name)); }
  if (name) $(name).querySelector("[data-close]").focus();
}
for (const [p, b] of Object.entries(sides)) {
  $(b).onclick = () => { drawer($(p).hidden ? p : ""); if (!$(p).hidden && p === "shelf") shelf().catch(e => { $("shelfproblem").textContent = e.message; }); };
  $(p).querySelector("[data-close]").onclick = () => drawer(""); $(p).onkeydown = e => { if (e.key === "Escape") drawer(""); };
}
$("ssave").onchange = () => { $("spassrow").hidden = !$("ssave").checked; };
$("unlock").onsubmit = async e => { e.preventDefault(); const pass = $("unlockpass").value; $("unlockpass").value = ""; await act(call("vault/unlock", { pass })); };
$("lock").onclick = () => act(call("vault/lock", {}));
$("add").onsubmit = async e => {
  e.preventDefault();
  const v = { name: $("sname").value, base: $("sbase").value, model: $("smodel").value, key: $("skey").value, save: $("ssave").checked, pass: $("ssave").checked ? $("spass").value : undefined };
  let p = call("service", v);
  try { await p; } catch (x) {
    if (x.message.startsWith("LAN_HTTP: ")) { if (!confirm(x.message.slice(10) + "\n\nUse it anyway?")) return; p = call("service", { ...v, lan_ok: true }); }
  }
  if (await act(p)) { $("add").reset(); $("spassrow").hidden = true; $("adder").open = false; }
};
$("quit").onclick = async () => { if (confirm("Stop DDayOS?")) { await call("quit", {}).catch(() => {}); $("state").textContent = "DDayOS has stopped. Close this page."; } };
empty(); refresh();
