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
    b.onclick = () => { let pass; if (v.saved) { pass = prompt("Passphrase, to remove the saved key"); if (pass === null) return; } act(call("service/delete", { name: v.name, pass })); };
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
  $("program").disabled = !!s.programs; $("program").parentElement.title = s.programs || "";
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
      if (/\bmain\s*\(/.test(code) && /#\s*include/.test(code) && !status?.programs) {
        const run = el("button", "", "Run in sandbox"), out = el("div", "result"); run.type = "button";
        run.onclick = async () => { run.disabled = true; out.textContent = "Compiling and running…"; try { result(out, await call("run", { source: code, stdin: $("stdin").value, seconds: 30 })); } catch (e) { out.textContent = e.message; } run.disabled = false; };
        bar.prepend(run); wrap.append(out);
      }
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
// what a sandboxed program did
function result(to, r) {
  to.replaceChildren();
  const block = (t, x) => { if (x) { to.append(el("p", "note", t)); const p = el("pre"); p.append(el("code", "", x)); to.append(p); } };
  if (!r.compiled) { to.append(el("p", "error", "It did not compile.")); return block("Compiler messages", r.errors); }
  to.append(el("p", r.ok ? "good" : "error", r.stopped || (r.ok ? "It ran in the sandbox." : `It ended with error code ${r.exit}.`)));
  block("Output", r.output || (r.ok ? "(nothing printed)" : "")); block("Error output", r.errors);
  if (r.files.length) {
    const p = el("p", "note", "Files made: " + r.files.map(f => `${f[0]} (${f[1]} bytes)`).join(", ") + " "), b = el("button", "", "Save to my-files"); b.type = "button";
    b.onclick = async () => { try { const s = await call("save", { number: r.number }); b.replaceWith(`Saved in ${s.folder}`); } catch (e) { b.after(" " + e.message); } }; p.append(b); to.append(p);
  }
}
function empty() {
  const e = el("div"); e.id = "empty"; e.append(el("h1", "", "What do you need to know?"), el("p", "", "Everything runs on this PC, without internet. With the library on, answers link to the pages they came from."));
  for (const q of ["How do I make river water safe to drink?", "How do I treat a small burn?", "Write a C program that counts the words in its input."]) {
    const b = el("button", "", q); b.type = "button"; b.onclick = () => { $("text").value = q; $("text").focus(); }; e.append(b);
  }
  $("log").replaceChildren(e);
}

async function ask(question) {
  const t = $("target").value, service = t ? t.slice(2) : undefined;
  $("empty")?.remove();
  talk.push({ role: "user", content: question });
  const log = $("log"), a = el("article", service ? "remote" : "local");
  log.append(el("div", "me", question), a);
  a.append(el("p", "from", service ? `Remote: ${service}` : `Local: ${status.engine.state.model}`));
  const think = el("details", "think"), thought = el("div"); think.append(el("summary", "", "Thinking"), thought); think.hidden = true;
  const line = el("p", "status", "…"); let body = el("div", "answer"); a.append(think, line, body);
  let text = "", all = "", due = false, failed = false;
  const near = () => log.scrollHeight - log.scrollTop - log.clientHeight < 120, down = n => { if (n) log.scrollTop = log.scrollHeight; };
  log.scrollTop = log.scrollHeight;
  busy = new AbortController(); $("stop").hidden = false; $("send").hidden = true; where();
  try {
    const r = await fetch("api/chat", { method: "POST", headers: { "Content-Type": "application/json" }, signal: busy.signal, body: JSON.stringify({ messages: talk, service, docs: $("docs").checked, program: $("program").checked, stdin: $("stdin").value }) });
    const read = r.body.pipeThrough(new TextDecoderStream()).getReader(); let rest = "";
    for (;;) {
      const { value, done } = await read.read(); if (done) break;
      rest += value; const parts = rest.split("\n\n"); rest = parts.pop();
      for (const p of parts) {
        const v = JSON.parse(p.slice(6)), n = near();
        if (v.status) { line.textContent = v.status; line.hidden = false; a.append(line); }
        if (v.note) a.append(el("p", "note", v.note));
        if (v.ran) { const d = el("div", "result"); result(d, v.ran); a.append(d); }
        if (v.attempt) { text += "\n\n"; render(body, text); a.append(el("p", "note", `Try ${v.attempt}: fixing it.`)); body = el("div", "answer"); a.append(body); all += text; text = ""; line.hidden = false; }
        if (v.error) { failed = true; a.append(el("p", "error", v.error)); }
        if (v.thinking) { think.hidden = false; thought.append(v.thinking); thought.scrollTop = thought.scrollHeight; }
        if (v.sources?.length) {
          const u = el("ol", "sources");
          v.sources.forEach((s, i) => { const li = el("li", "", `[${i + 1}] `), ok = /^(http:\/\/127\.0\.0\.1:\d+\/content|pages)\//.test(s.url), k = el(ok ? "a" : "span", "", s.title); if (ok) { k.href = s.url; k.target = "_blank"; k.rel = "noreferrer noopener"; } li.append(k, ` (${s.book})`); u.append(li); });
          a.append(u);
        }
        if (v.text) { text += v.text; line.hidden = true; if (!due) { due = true; requestAnimationFrame(() => { due = false; const k = near(); render(body, text); down(k); }); } }
        down(n);
      }
    }
  } catch (e) { if (e.name !== "AbortError") { failed = true; a.append(el("p", "error", "The connection to DDayOS broke off.")); } else a.append(el("p", "note", "Stopped.")); }
  line.hidden = true; render(body, text);
  if (text || all) talk.push({ role: "assistant", content: text || all }); else talk.pop();
  if (failed && !text && !all) $("text").value ||= question;
  busy = null; $("stop").hidden = true; $("send").hidden = false; where();
}

$("ask").onsubmit = e => { e.preventDefault(); const q = $("text").value.trim(); if (!q || busy || $("send").disabled) return; $("text").value = ""; ask(q); };
$("text").onkeydown = e => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); $("ask").requestSubmit(); } };
$("stop").onclick = () => busy?.abort();
$("new").onclick = () => { busy?.abort(); talk = []; empty(); $("text").focus(); };
$("target").onchange = where;
const panel = open => { $("panel").hidden = !open; $("settings").setAttribute("aria-expanded", String(open)); (open ? $("close") : $("settings")).focus(); };
$("settings").onclick = () => panel($("panel").hidden);
$("close").onclick = () => panel(false);
$("panel").onkeydown = e => { if (e.key === "Escape") panel(false); };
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
$("program").onchange = () => { $("inputrow").hidden = !$("program").checked; if ($("program").checked) $("docs").checked = false; };
$("quit").onclick = async () => { if (confirm("Stop DDayOS?")) { await call("quit", {}).catch(() => {}); $("state").textContent = "DDayOS has stopped. Close this page."; } };
empty(); refresh();
