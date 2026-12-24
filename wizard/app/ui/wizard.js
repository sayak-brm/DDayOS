"use strict";
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const $ = id => document.getElementById(id);
const el = (t, p = {}, ...c) => { const e = Object.assign(document.createElement(t), p); e.append(...c.flat().filter(x => x !== null && x !== undefined && x !== false)); return e; };
const gb = b => b >= 1e8 || b === 0 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(b / 1e6))} MB`;
const KEEP = 2e9; // room for the user's own files in every preset
const WORLD = 567e6, DETAIL = { 12: .26, 13: .54, 14: 1 };

let about = {}, rel = null, sticks = [], stick = null, preset = null, pick = null, room = 0, at = 0, result = null, last = null, timer = 0;
const STEPS = [["Welcome", welcome], ["Stick", chooseStick], ["Preset", choosePreset], ["Contents", contents], ["Check", review], ["Make", progress], ["Done", done]];

// ---- sizes
const item = id => rel.items.find(i => i.id === id);
const region = r => r.includes("=") ? boxMb(r) : rel.regions[r].mb;
function boxMb(r) { const [w, s, e, n] = r.split("=")[1].split(",").map(Number); return Math.round((e - w) * (n - s) * 6); } // a rough guess, measured exactly before anything is erased
const mapSize = () => (pick.world ? WORLD : 0) + pick.regions.reduce((a, r) => a + region(r) * 1e6 * DETAIL[pick.zoom], 0);
const used = p => rel.pack.raw_size + p.items.reduce((a, i) => a + item(i).size, 0);
const total = () => used(pick) + mapSize();
async function measure() { room = await invoke("room", { size: stick.size, bootMib: rel.boot_mib, savedMib: pick.saved_mib }); }

// ---- the frame around every step
function show(i) {
  at = i; clearInterval(timer);
  $("steps").replaceChildren(...STEPS.map(([t], n) => { const l = el("li", { textContent: t, className: n < i ? "past" : "" }); if (n === i) l.setAttribute("aria-current", "step"); return l; }));
  $("screen").replaceChildren(); $("back").hidden = i === 0 || i >= 5; $("next").hidden = false; $("next").disabled = false; $("next").textContent = "Next"; $("space").hidden = true; $("back").textContent = "Back";
  STEPS[i][1]($("screen")); $("screen").scrollTop = 0; $("screen").focus();
}
$("back").onclick = () => show(at - 1);
let onNext = () => show(at + 1);
$("next").onclick = () => onNext();
function space() {
  const t = total(), free = room - t, over = free < 0;
  $("space").hidden = false; $("fill").style.width = Math.min(100, t / room * 100) + "%"; $("fill").className = over ? "over" : "";
  $("sum").className = over ? "over" : ""; $("sum").textContent = over ? `${gb(-free)} too much for this stick. Leave something out.` : `${gb(t)} of ${gb(room)} used, ${gb(free)} free for your files${free < KEEP ? ". That is little" : ""}`;
  $("next").disabled = over;
}
function dialog(title, body, buttons) {
  return new Promise(done => {
    const d = $("ask"); let answer = null;
    d.replaceChildren(el("h2", { textContent: title }), ...body, el("div", { className: "acts" }, buttons.map(([t, v, main]) => el("button", { type: "button", textContent: t, className: main ? "main" : "", onclick: () => { answer = v; d.close(); } }))));
    d.onclose = () => done(answer); d.showModal(); d.querySelector("button.main")?.focus();
  });
}

// ---- 1
function welcome(s) {
  s.append(el("h1", { textContent: "Make a DDayOS stick" }), el("p", { className: "lead", textContent: "An offline library, maps, emergency pages, a chat and rescue tools on one USB stick. It runs on Windows and Linux PCs, and can start a PC by itself." }),
    el("h2", { textContent: "You need" }), el("ul", {}, ["A USB stick of 16 GB or more. A fast USB 3 stick makes a large difference.", "Internet, for 9 to 47 GB of downloads. You can stop and go on later.", "About 3 GB of free space on this PC, and permission to write to the stick."].map(t => el("li", { textContent: t }))),
    el("p", { className: "warn", textContent: "Everything on the stick will be erased. You see which stick it is, and confirm, before that happens." }));
  const p = el("p", { textContent: "Loading the list of the newest release…" }); p.setAttribute("role", "status"); s.append(p); $("next").disabled = true; onNext = () => show(1);
  invoke("load").then(r => { rel = r; if (at) return; p.textContent = `Release ${r.version}. Its list is signed by the project and the signature is right.`; p.after(...r.notes.map(t => el("p", { className: "warn", textContent: t }))); $("next").disabled = false; })
    .catch(e => { if (at) return; p.className = "bad"; p.textContent = String(e); $("next").disabled = false; $("next").textContent = "Try again"; onNext = () => show(0); });
}

// ---- 2
function chooseStick(s) {
  const box = el("fieldset", { className: "pick" }); box.setAttribute("aria-label", "USB sticks");
  s.append(el("h1", { textContent: "Which stick?" }), el("p", { className: "lead", textContent: "Only USB sticks are listed. Hard disks and the drive of the running system are refused. Plug one in and it appears here." }), box);
  let seen = "";
  const draw = async () => {
    let l; try { l = await invoke("sticks"); } catch (e) { box.replaceChildren(el("p", { className: "bad", textContent: String(e) })); return; }
    if (at !== 1 || JSON.stringify(l) === seen) return;
    seen = JSON.stringify(l); sticks = l; if (stick && !l.some(x => x.id === stick.id && x.serial === stick.serial && !x.problem)) stick = null;
    if (!stick) { const ok = l.filter(x => !x.problem && x.size >= 14e9); if (ok.length === 1) stick = ok[0]; }
    box.replaceChildren(...(l.length ? l.map(x => {
      const why = x.problem || (x.size < 14e9 ? "Too small. 16 GB is the least." : "");
      const r = el("input", { type: "radio", name: "stick", disabled: !!why, checked: stick?.id === x.id, onchange: () => { stick = x; preset = pick = null; $("next").disabled = false; } });
      return el("label", {}, r, el("div", {}, el("b", { textContent: x.name || "USB stick" }), el("span", { textContent: `Serial number ${x.serial || "none"}. ${x.holds ? "On it now: " + x.holds : "It looks empty"}` }), why && el("p", { className: "no", textContent: why })), el("span", { className: "right", textContent: gb(x.size) }));
    }) : [el("p", { textContent: "No USB stick found yet." })]));
    $("next").disabled = !stick;
  };
  $("next").disabled = !stick; onNext = () => show(2); draw(); timer = setInterval(draw, 2000);
}

// ---- 3
async function choosePreset(s) {
  const box = el("fieldset", { className: "pick" }); box.setAttribute("aria-label", "Presets"); s.append(el("h1", { textContent: "How much should be on it?" }), el("p", { className: "lead", textContent: "Pick the nearest. You can change every part in the next step." }), box); $("next").disabled = true;
  const fits = [];
  for (const p of rel.presets) fits.push(await invoke("room", { size: stick.size, bootMib: rel.boot_mib, savedMib: p.saved_mib }) - used(p) - WORLD);
  if (at !== 2) return;
  if (!preset) { const n = fits.findLastIndex(f => f >= KEEP * .5); use(rel.presets[Math.max(0, n)]); }
  function use(p) { preset = p.id; pick = { items: [...p.items], regions: pick?.regions || [], world: true, zoom: p.zoom, saved_mib: p.saved_mib, menu: pick?.menu || "grub" }; }
  box.append(...rel.presets.map((p, n) => el("label", {}, el("input", { type: "radio", name: "preset", checked: preset === p.id, disabled: fits[n] < 0, onchange: () => use(p) }),
    el("div", {}, el("b", { textContent: p.title }), el("span", { textContent: p.note }), fits[n] < 0 && el("p", { className: "no", textContent: `Does not fit on this stick (${gb(stick.size)}).` })), el("span", { className: "right", textContent: gb(used(p) + WORLD) }))));
  s.append(el("p", { textContent: "The world map is an overview. Street maps for your country come on top: choose them next." }));
  $("next").disabled = false; onNext = async () => { await measure(); show(3); };
}

// ---- 4
function contents(s) {
  s.append(el("h1", { textContent: "What goes on it" }));
  const again = () => { space(); sums.forEach(f => f()); }, sums = [];
  const group = (title, size, ...inside) => { const n = el("span"); sums.push(() => { n.textContent = size(); }); const d = el("details", {}, el("summary", {}, title, n), el("div", { className: "in" }, ...inside)); s.append(d); return d; };
  // maps first: nobody has chosen a country yet
  const names = Object.entries(rel.regions).sort((a, b) => a[1].name.localeCompare(b[1].name)), list = el("div", { className: "list" }), find = el("input", { type: "search", placeholder: "Find a country", ariaLabel: "Find a country" });
  const plain = t => t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const draw = () => {
    const q = plain(find.value.trim()), own = pick.regions.filter(r => r.includes("=")), shown = names.filter(([k, r]) => pick.regions.includes(k) || (q ? plain(r.name).includes(q) || plain(r.continent).startsWith(q) : false));
    const line = (key, name, mb) => el("label", { className: "row" }, el("input", { type: "checkbox", checked: pick.regions.includes(key), onchange: e => { pick.regions = e.target.checked ? [...pick.regions, key] : pick.regions.filter(x => x !== key); again(); if (!e.target.checked) draw(); } }), el("div", {}, name), el("span", { textContent: `${mb > 0 ? "about " : ""}${gb(mb * 1e6 * DETAIL[pick.zoom])}` }));
    list.replaceChildren(...own.map(r => line(r, r.split("=")[0] + " (own area)", boxMb(r))), ...shown.map(([k, r]) => line(k, r.name, r.mb)), ...(!shown.length && !own.length ? [el("p", { textContent: q ? "Nothing found." : "Type the name of a country, or a continent, and tick what you need." })] : []));
  };
  find.oninput = draw;
  const zoom = el("select", { onchange: e => { pick.zoom = +e.target.value; draw(); again(); } }, [[12, "Main roads and villages"], [13, "Streets"], [14, "Streets, buildings and places"]].map(([v, t]) => new Option(t, v, false, v === pick.zoom)));
  const f = ["Name", "West", "South", "East", "North"].map(t => el("input", { size: t === "Name" ? 14 : 6, inputMode: t === "Name" ? "text" : "decimal" }));
  const own = el("form", { className: "line" }, f.map((x, i) => el("label", {}, ["Name", "West", "South", "East", "North"][i], x)), el("button", { textContent: "Add area" }));
  own.onsubmit = e => { e.preventDefault(); const [n, ...v] = f.map(x => x.value.trim()), [w, so, ea, no] = v.map(Number); if (!/[a-z0-9]/i.test(n) || /[=,]/.test(n) || v.some(x => x === "" || isNaN(x)) || !(w < ea && so < no && w >= -180 && ea <= 180 && so >= -85 && no <= 85)) { note.textContent = "Give a name and four numbers in degrees: west is less than east, south is less than north."; return; } note.textContent = ""; pick.regions.push(`${n}=${w},${so},${ea},${no}`); f.forEach(x => { x.value = ""; }); draw(); again(); };
  const note = el("p", { className: "no" }); note.setAttribute("role", "alert");
  const maps = group("Maps", () => gb(mapSize()), el("label", { className: "row" }, el("input", { type: "checkbox", checked: pick.world, onchange: e => { pick.world = e.target.checked; again(); } }), el("div", {}, "The whole world, as an overview"), el("span", { textContent: gb(WORLD) })),
    el("div", { className: "line" }, el("label", {}, "Street maps for", find), el("label", {}, "Detail", zoom)), list, el("details", {}, el("summary", { textContent: "An area of your own" }), el("div", { className: "in" }, own, note)));
  maps.open = true; draw();
  for (const g of rel.groups) {
    const mine = rel.items.filter(i => i.group === g.id); if (!mine.length) continue;
    group(g.title, () => { const n = mine.filter(i => pick.items.includes(i.id)); return n.length ? `${n.length} of ${mine.length}, ${gb(n.reduce((a, i) => a + i.size, 0))}` : "none"; }, g.note && el("p", { textContent: g.note }),
      ...mine.map(i => el("label", { className: "row" }, el("input", { type: "checkbox", checked: pick.items.includes(i.id), onchange: e => { pick.items = e.target.checked ? [...pick.items, i.id] : pick.items.filter(x => x !== i.id); again(); } }), el("div", {}, i.title, el("small", { textContent: `${i.licence}. From ${new URL(i.url).host}` }), i.private && el("small", { className: "priv", textContent: "No clear licence: for private use, do not pass it on." })), el("span", { textContent: gb(i.size) }))));
  }
  group("Encrypted area for saved files", () => `${pick.saved_mib / 1024} GB`, el("p", { textContent: "Used when you start a PC from the stick and want to keep settings and files. You choose its passphrase there." }), el("div", { className: "line" }, el("label", {}, "Size", el("select", { onchange: async e => { pick.saved_mib = +e.target.value; await measure(); again(); } }, [1, 2, 4, 8, 16].map(n => new Option(`${n} GB`, n * 1024, false, n * 1024 === pick.saved_mib))))));
  const radio = (v, title, text) => el("label", {}, el("input", { type: "radio", name: "menu", value: v, checked: pick.menu === v, onchange: () => menu(v) }), el("div", {}, el("b", { textContent: title }), el("span", { textContent: text })));
  const boot = el("fieldset", { className: "pick" }, radio("grub", "GRUB (recommended)", "Starts with Secure Boot on or off. PCs need UEFI, which nearly all have since about 2012."), radio("limine", "Limine", "Shown only when Secure Boot is off. Also starts old PCs without UEFI."));
  boot.setAttribute("aria-label", "Boot menu");
  async function menu(v) {
    if (v === "limine" && !await limine()) { boot.querySelector("[value=grub]").checked = true; pick.menu = "grub"; } else pick.menu = v;
    again();
  }
  group("Boot menu", () => pick.menu === "limine" ? "Limine" : "GRUB", el("p", { textContent: "What you see first when a PC starts from the stick. It makes no difference when you use the stick inside Windows or Linux." }), boot);
  space(); again(); onNext = () => show(4);
}
const limine = () => dialog("Before you choose Limine", [
  el("p", { textContent: "Limine has no signature that PCs with Secure Boot accept. This is what the stick then does:" }),
  el("ul", {}, ["Secure Boot on: it still starts, but with the GRUB menu. You do not see Limine.", "Secure Boot off: Limine starts. Then nothing checks who made the boot loader or the kernel. Limine compares checksums of the kernel and the start file, which finds a damaged stick, but not one that someone changed on purpose.", "PCs without UEFI: Limine starts. With GRUB these PCs cannot start the stick."].map(t => el("li", { textContent: t }))),
  el("p", { textContent: "Do not switch Secure Boot off just to see this menu. On a PC with BitLocker, Windows may then ask for the recovery key." }),
  el("p", { textContent: "With either menu, the DDayOS system file itself is not signature-checked at start." })], [["Use Limine", true], ["Keep GRUB", false, true]]);

// ---- 5
function review(s) {
  const maps = pick.regions.map(r => r.includes("=") ? r.split("=")[0] : rel.regions[r].name), down = rel.boot.parts.concat(rel.pack.parts).reduce((a, p) => a + p.size, 0) + pick.items.reduce((a, i) => a + item(i).size, 0) + mapSize();
  const priv = pick.items.filter(i => item(i).private).length, want = stick.serial.slice(-4), type = el("input", { autocomplete: "off", spellcheck: false, size: 8 }); type.id = "confirm";
  const dl = (...r) => el("dl", {}, r.flatMap(([a, b]) => [el("dt", { textContent: a }), el("dd", { textContent: b })]));
  s.append(el("h1", { textContent: "Is this right?" }), dl(["Stick", `${stick.name}, ${gb(stick.size)}, serial number ${stick.serial}`], ["On it now", stick.holds || "It looks empty"], ["Chat", pick.items.filter(i => item(i).group === "models").map(i => item(i).title.split(",")[0]).join(", ") || "none"],
    ["Maps", [pick.world && "world overview", ...maps].filter(Boolean).join(", ") || "none"], ["Contents", `about ${gb(total())}, ${gb(room - total())} free`], ["Boot menu", pick.menu === "limine" ? "Limine, and GRUB on PCs with Secure Boot on" : "GRUB"], ["Download", `about ${gb(down)}. At 50 Mbit/s that takes ${time(down / 6.25e6)}`]));
  if (!pick.regions.length) s.append(el("p", { className: "warn", textContent: "No street map is chosen, only the world overview. Go back if you want your country." }));
  if (priv) s.append(el("p", { className: "warn", textContent: `${priv} parts have no clear licence. They are for your own use: do not hand out copies of this stick.` }));
  s.append(el("p", { className: "bad", textContent: `Everything on “${stick.name}” (${gb(stick.size)}) will be erased.` }), el("div", { className: "line" }, el("label", {}, `Type the last 4 characters of its serial number: ${want}`, type)));
  $("next").textContent = "Erase and make"; $("next").disabled = true; type.oninput = () => { $("next").disabled = type.value.trim().toLowerCase() !== want.toLowerCase(); }; type.onkeydown = e => { if (e.key === "Enter" && !$("next").disabled) $("next").click(); }; type.focus({ preventScroll: true });
  onNext = async () => { $("next").disabled = true; try { result = null; last = null; await invoke("start", { selection: pick, stick }); show(5); } catch (e) { s.append(el("p", { className: "bad", textContent: String(e) })); } };
}
const time = s => s < 90 ? "about a minute" : s < 5400 ? `about ${Math.round(s / 60)} minutes` : `about ${(s / 3600).toFixed(1)} hours`;

// ---- 6
const PHASES = { base: "Downloading the DDayOS system", plan: "Working out the exact sizes", ask: "Your permission is needed", check: "Checking the stick", write: "Downloading and writing", verify: "Reading everything back from the stick" };
let speed = [];
function progress(s) {
  s.append(el("h1", { id: "phase", textContent: "Starting…" }), el("div", { id: "big", className: "bar wait" }, el("i")), el("p", { id: "what" }), el("p", { id: "left", className: "lead" }), el("p", { textContent: "You can use the PC meanwhile. Do not pull the stick out. If something breaks off, start again with the same choices: it goes on from here." }));
  $("phase").setAttribute("aria-live", "polite"); $("back").hidden = true; $("next").textContent = "Stop"; $("next").className = "";
  onNext = async () => { if (await dialog("Stop now?", [el("p", { textContent: "The stick cannot be used until it is finished. What is already on it stays, and you can go on later with the same choices." })], [["Go on", false, true], ["Stop", true]])) { $("next").disabled = true; $("next").textContent = "Stopping…"; invoke("stop"); } };
}
listen("progress", ({ payload: p }) => {
  if (at !== 5) return;
  if (last?.phase !== p.phase) { speed = []; $("phase").textContent = PHASES[p.phase] || "Working"; }
  last = p; const known = p.total > 0; $("big").className = known ? "bar" : "bar wait"; $("big").firstChild.style.width = known ? `${p.done / p.total * 100}%` : "";
  $("what").textContent = known ? `${p.what}. ${gb(p.done)} of ${gb(p.total)}` : p.what;
  const now = performance.now(); speed.push([now, p.done]); while (speed.length > 2 && now - speed[0][0] > 30000) speed.shift();
  const v = (p.done - speed[0][1]) / Math.max(1, now - speed[0][0]) * 1000; $("left").textContent = known && speed.length > 10 && v > 0 ? `${(v / 1e6).toFixed(0)} MB/s, ${time((p.total - p.done) / v)} left in this part` : "";
});
const end = r => { result = r; $("next").className = "main"; if ($("ask").open) $("ask").close(); show(6); };
listen("done", () => end({ ok: true })); listen("failed", ({ payload }) => end(payload));
listen("closing", () => { if (at === 5) onNext(); });

// ---- 7
function done(s) {
  $("back").hidden = true;
  if (result?.ok) {
    s.append(el("h1", { textContent: "The stick is ready" }), el("p", { className: "lead", textContent: "Every file was read back from the stick, and all of them are right. Eject it the usual way before you pull it out." }), el("h2", { textContent: "In Windows or Linux" }), el("p", { textContent: "Open the stick and then START-HERE.html. The emergency pages open at once." }),
      el("h2", { textContent: "To start a PC from it" }), el("p", { textContent: "Restart with the stick plugged in, and press the key for the boot menu: often F12, F11, F9 or Esc. Pick the USB stick." }), el("p", { textContent: "If a PC with Secure Boot refuses it, allow “Microsoft 3rd-party UEFI CA” in its firmware settings." }));
    $("next").textContent = "Make another"; onNext = () => { stick = preset = pick = null; show(1); };
  } else {
    s.append(el("h1", { textContent: result?.stopped ? "Stopped" : "It did not work" }), result?.stopped ? el("p", { className: "lead", textContent: "The stick is not usable yet. Start again with the same choices to go on." }) : el("p", { className: "bad", textContent: result?.message || "" }));
    $("back").hidden = false; $("back").textContent = "Change something"; $("next").textContent = "Try again"; onNext = () => show(4);
  }
}
$("back").onclick = () => show(at === 6 ? 3 : at - 1);

(async () => {
  about = await invoke("about");
  const t = [about.test_key && "Test build: it trusts a test key, not the project's.", about.image && "Test run: it writes to a file, not to a stick."].filter(Boolean); if (t.length) { $("test").hidden = false; $("test").textContent = t.join(" "); }
  show(0);
})();
