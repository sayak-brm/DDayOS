"use strict";
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const $ = id => document.getElementById(id);
const el = (t, p = {}, ...c) => { const e = Object.assign(document.createElement(t), p); e.append(...c.flat().filter(x => x !== null && x !== undefined && x !== false)); return e; };
const gb = b => b >= 1e8 || b === 0 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(b / 1e6))} MB`;
const KEEP = 2e9; // room for the user's own files in every preset
const WORLD = 567e6, DETAIL = { 12: .26, 13: .54, 14: 1 }, SAVED = [1, 2, 4, 8, 16];

let about = {}, rel = null, sticks = [], stick = null, preset = null, pick = null, room = 0, at = 0, turn = 0, result = null, last = null, timer = 0, notes = [], owner = "";
let job = "make"; // or "update" or "check"
const STEPS = {
  make: [["Welcome", welcome], ["Stick", chooseStick], ["Preset", choosePreset], ["Contents", contents], ["Check", review], ["Make", progress], ["Done", done]],
  update: [["Welcome", welcome], ["Stick", chooseStick], ["On it now", present], ["Contents", contents], ["Changes", changes], ["Update", progress], ["Done", done]],
  check: [["Welcome", welcome], ["Stick", chooseStick], ["Check", progress], ["Report", done]],
};
const drive = x => x ? JSON.stringify([x.serial, x.size]) : "";
/** The only way to a stick. What was chosen for another one, or found on it, does not count for this one. `drop`: not even if it is the same. */
function take(x, drop) { stick = x; if (drop || x && drive(x) !== owner) { owner = drive(x); preset = pick = shown = repair = null; notes = []; } }
const here = f => STEPS[job][at][1] === f, go = f => show(STEPS[job].findIndex(s => s[1] === f));

// ---- sizes
const item = id => rel.items.find(i => i.id === id);
const regionMb = r => r.includes("=") ? boxInfo(r.split("=")[1].split(",").map(Number)).mb : rel.regions[r].mb; // an estimate, measured exactly before anything is written
const regionSize = r => regionMb(r) * 1e6 * DETAIL[pick.zoom];
const regionName = r => r.includes("=") ? r.split("=")[0] : rel.regions[r].name;
const itemSize = i => item(i)?.size ?? (job === "update" && had.items.get(i)?.size || 0);
const mapSize = () => job === "update" ? had.maps : (pick.world ? WORLD : 0) + pick.regions.reduce((a, r) => a + regionSize(r), 0);
const used = p => rel.pack.raw_size + p.items.reduce((a, i) => a + itemSize(i), 0);
const total = () => used(pick) + mapSize();
async function measure() { room = await invoke("room", { size: stick.size, bootMib: rel.boot_mib, savedMib: pick.saved_mib }); }

// ---- the frame around every step
function show(i) {
  at = i; turn++; clearInterval(timer); const steps = STEPS[job];
  $("steps").replaceChildren(...steps.map(([t], n) => { const l = el("li", { textContent: t, className: n < i ? "past" : "" }); if (n === i) l.setAttribute("aria-current", "step"); return l; }));
  $("screen").replaceChildren(); $("over").hidden = true; $("over").replaceChildren(); $("back").hidden = i === 0 || steps[i][1] === progress; $("next").hidden = false; $("next").disabled = false; $("next").className = "main"; $("next").textContent = "Next"; $("space").hidden = true; $("back").textContent = "Back"; onNext = () => show(at + 1); onBack = () => show(at - 1);
  steps[i][1]($("screen")); $("screen").scrollTop = 0; if (!$("screen").contains(document.activeElement)) $("screen").focus();
}
let onNext, onBack;
$("back").onclick = () => onBack();
$("next").onclick = () => onNext();
function space() {
  const t = total(), free = room - t, over = free < 0;
  $("space").hidden = false; $("fill").style.width = Math.min(100, t / room * 100) + "%"; $("fill").className = over ? "over" : "";
  $("sum").className = over ? "over" : ""; $("sum").textContent = over ? `${gb(-free)} too much for this stick. Leave something out.` : `${gb(t)} of ${gb(room)} used, ${gb(free)} free for your files${free < KEEP ? ". That is little" : ""}`;
  $("next").disabled = over; tooMuch(over ? -free : 0);
}
// Over the limit: the largest parts that can go, each with a button.
const ticks = new Map(); let redraw = () => {};
function tooMuch(over) {
  const box = $("over"), inside = box.contains(document.activeElement); box.hidden = !over;
  if (!over) { box.replaceChildren(); if (inside) $("next").focus(); return; }
  const parts = [...pick.items.map(i => ({ title: item(i)?.title || had.items.get(i)?.title || i, size: itemSize(i), drop: () => { pick.items = pick.items.filter(x => x !== i); } })), ...pick.regions.map(r => ({ title: `Map: ${regionName(r)}`, size: regionSize(r), drop: () => { pick.regions = pick.regions.filter(x => x !== r); } })), ...(pick.world ? [{ title: "Map: the whole world, as an overview", size: WORLD, drop: () => { pick.world = false; } }] : [])].sort((a, b) => b.size - a.size);
  box.replaceChildren(el("p", { textContent: parts.length ? "The largest parts you can leave out:" : "Nothing is left to leave out. Use a larger stick, or a smaller area for saved files." }), el("ul", {}, parts.slice(0, innerHeight < 600 ? 3 : 4).map(p => el("li", {}, el("div", {}, p.title, el("small", { textContent: `Frees ${gb(p.size)}${p.size >= over ? ". That is enough" : ""}` })), el("button", { type: "button", textContent: "Leave out", ariaLabel: `Leave out ${p.title}, frees ${gb(p.size)}`, onclick: () => { p.drop(); redraw(); } })))));
  if (inside) (box.querySelector("button") || $("next")).focus();
}
function dialog(title, body, buttons) {
  return new Promise(done => {
    const d = $("ask"); let answer = null;
    d.replaceChildren(el("h2", { textContent: title }), ...body, el("div", { className: "acts" }, buttons.map(([t, v, main]) => el("button", { type: "button", textContent: t, className: main ? "main" : "", onclick: () => { answer = v; d.close(); } }))));
    d.onclose = () => done(answer); d.showModal(); d.querySelector("button.main")?.focus();
  });
}

// ---- welcome
const JOBS = {
  make: ["Make a stick", "Puts DDayOS on a USB stick. Everything on that stick is erased.", ["A USB stick of 16 GB or more. A fast USB 3 stick makes a large difference.", "Internet, for 9 to 47 GB of downloads. You can stop and go on later.", "About 3 GB of free space on this PC, and permission to write to the stick."], "Everything on the stick will be erased. You see which stick it is, and confirm, before that happens."],
  update: ["Update a stick", "Brings newer parts to a DDayOS stick, or adds and removes some. Your own files stay.", ["A stick that already has DDayOS on it.", "Internet. Only what changed is downloaded, and you see how much before it starts.", "Permission to write to the stick, if the part that starts a PC has changed."]],
  check: ["Check a stick", "Reads every file on a DDayOS stick and says which are missing or damaged. Changes nothing.", ["A stick that already has DDayOS on it.", "Some time: a full 32 GB stick takes 5 to 20 minutes.", "No internet."]],
};
function welcome(s) {
  const need = el("div"), list = el("p"), said = el("div"); list.setAttribute("role", "status"); said.setAttribute("role", "status");
  const draw = () => {
    const [, , needs, warn] = JOBS[job]; need.replaceChildren(el("h2", { textContent: "You need" }), el("ul", {}, needs.map(t => el("li", { textContent: t }))), ...(warn ? [el("p", { className: "warn", textContent: warn })] : []));
    $("next").disabled = !rel && job !== "check";
  };
  const box = el("fieldset", { className: "pick" }, Object.entries(JOBS).map(([k, [title, text]]) => el("label", {}, el("input", { type: "radio", name: "job", value: k, checked: job === k, onchange: () => { job = k; take(null, true); show(0); $("screen").querySelector(`[value=${k}]`).focus(); } }), el("div", {}, el("b", { textContent: title }), el("span", { textContent: text })))));
  box.setAttribute("aria-label", "What do you want to do?");
  s.append(el("h1", { textContent: "DDayOS on a stick" }), el("p", { className: "lead", textContent: "An offline library, maps, emergency pages, a chat and rescue tools on one USB stick. It runs on Windows and Linux PCs, and can start a PC by itself." }), list, said, box, need); draw();
  const loaded = () => { // the notes are warnings about this release: old, or signed with a new key
    list.textContent = `Release ${rel.version}. Its list is signed by the project and the signature is right.`; said.replaceChildren(...(rel.notes || []).map(t => el("p", { className: "warn", textContent: t })));
  };
  const load = () => {
    if (rel) { loaded(); return; }
    const mine = turn; list.className = ""; list.textContent = "Loading the list of the newest release…";
    invoke("load").then(r => {
      if (!rel) { rel = r; for (const p of r.presets) p.items = p.items.filter(item); }
      if (turn !== mine) return; loaded(); draw();
    }).catch(e => { if (turn !== mine) return; list.className = "bad"; list.replaceChildren(String(e), " ", el("button", { type: "button", textContent: "Try again", onclick: load })); });
  };
  load();
}

// ---- which stick
function chooseStick(s) {
  const box = el("fieldset", { className: "pick" }); box.setAttribute("aria-label", "USB sticks");
  s.append(el("h1", { textContent: "Which stick?" }), el("p", { className: "lead", textContent: "Only USB sticks are listed. Hard disks and the drive of the running system are refused. Plug one in and it appears here." }), box);
  const least = job === "make" ? 14e9 : 0; let seen = "";
  const why = x => x.problem || (x.size < least ? "Too small. 16 GB is the least." : job !== "make" && !x.folder ? "Its files cannot be seen yet. Open the stick once in the file manager, and wait a moment. If it holds no files, it has no DDayOS." : "");
  const draw = async () => {
    const mine = turn; let l; try { l = await invoke("sticks"); } catch (e) { if (turn === mine) { seen = ""; box.replaceChildren(el("p", { className: "bad", textContent: String(e) })); } return; }
    if (turn !== mine || JSON.stringify(l) === seen) return;
    seen = JSON.stringify(l); sticks = l; take(stick && l.find(x => x.id === stick.id && drive(x) === drive(stick) && !why(x)) || null);
    if (!stick) { const ok = l.filter(x => !why(x)); if (ok.length === 1) take(ok[0]); }
    const focus = box.contains(document.activeElement);
    box.replaceChildren(...(l.length ? l.map(x => {
      const no = why(x), r = el("input", { type: "radio", name: "stick", disabled: !!no, checked: stick?.id === x.id, onchange: () => { take(x); $("next").disabled = false; } });
      return el("label", {}, r, el("div", {}, el("b", { textContent: x.name || "USB stick" }), el("span", { textContent: `Serial number ${x.serial || "none"}. ${x.holds ? "On it now: " + x.holds : "It looks empty"}` }), no && el("p", { className: "no", textContent: no })), el("span", { className: "right", textContent: gb(x.size) }));
    }) : [el("p", { textContent: "No USB stick found yet." })]));
    if (focus) (box.querySelector(":checked") || $("screen")).focus();
    $("next").disabled = !stick;
  };
  $("next").disabled = !stick; draw(); timer = setInterval(draw, 2000);
  if (job === "check") { $("next").textContent = "Check it"; onNext = () => begin("start_check", { stick }); }
}
/** Start the work, and show its progress. If it does not start, the page from before comes back, with the reason. `files`: a report that is still to be completed. */
async function begin(command, args, as = job, files = null) {
  const mine = turn, was = { at, job, result, said }; $("next").disabled = true; $("screen").querySelector(".failed")?.remove(); job = as; result = null; last = null; said = []; read = files;
  go(progress);
  try { await invoke(command, args); } catch (e) { if (result || turn !== mine + 1) return; ({ job, result, said } = was); read = null; show(was.at); const p = el("p", { className: "bad failed", textContent: String(e) }); p.setAttribute("role", "alert"); $("screen").append(p); p.scrollIntoView({ block: "nearest" }); }
}

// ---- preset
async function choosePreset(s) {
  const box = el("fieldset", { className: "pick" }); box.setAttribute("aria-label", "Presets"); s.append(el("h1", { textContent: "How much should be on it?" }), el("p", { className: "lead", textContent: "Pick the nearest. You can change every part in the next step." }), box); $("next").disabled = true;
  const fits = [], mine = turn;
  for (const p of rel.presets) fits.push(await invoke("room", { size: stick.size, bootMib: rel.boot_mib, savedMib: p.saved_mib }) - used(p) - WORLD);
  if (turn !== mine) return;
  if (!pick) { const n = fits.findLastIndex(f => f >= KEEP * .5); use(rel.presets[Math.max(0, n)]); }
  function use(p) { preset = p.id; pick = { items: [...p.items], regions: pick?.regions || [], world: true, zoom: p.zoom, saved_mib: p.saved_mib, menu: pick?.menu || "grub" }; }
  box.append(...rel.presets.map((p, n) => el("label", {}, el("input", { type: "radio", name: "preset", checked: preset === p.id, disabled: fits[n] < 0, onchange: () => { notes = []; use(p); } }),
    el("div", {}, el("b", { textContent: p.title }), el("span", { textContent: p.note }), fits[n] < 0 && el("p", { className: "no", textContent: `Does not fit on this stick (${gb(stick.size)}).` })), el("span", { className: "right", textContent: gb(used(p) + WORLD) }))));
  s.append(el("p", { textContent: "The world map is an overview. Street maps for your country come on top: choose them next." }), loadButton(async r => {
    if (r.pick.menu === "limine" && !await limine()) r.pick.menu = "grub";
    if (turn !== mine) return; pick = r.pick; preset = "file"; await measure(); notes = ["This is the selection from your file. Look through it before you go on.", ...r.notes]; go(contents);
  }));
  $("next").disabled = false; onNext = async () => { await measure(); go(contents); };
}

// ---- contents
function contents(s) {
  const update = job === "update"; ticks.clear();
  s.append(el("h1", { textContent: update ? "What should be on it" : "What goes on it" }), ...(update ? [el("p", { className: "lead", textContent: "Ticked parts stay or are added. Take away a tick to delete a part from the stick. Nothing happens before you confirm." })] : []), ...notes.map(textContent => el("p", { className: "warn", textContent })));
  const sums = [], again = () => { space(); sums.forEach(f => f()); drawing?.refresh(); };
  const group = (title, size, ...inside) => { const n = el("span"); sums.push(() => { n.textContent = size(); }); const d = el("details", {}, el("summary", {}, title, n), el("div", { className: "in" }, ...inside)); s.append(d); return d; };
  // maps first: nobody has chosen a country yet
  const names = Object.entries(rel.regions).sort((a, b) => a[1].name.localeCompare(b[1].name)), list = el("div", { className: "list" }), find = el("input", { type: "search", placeholder: "Find a country", ariaLabel: "Find a country" });
  const plain = t => t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const draw = () => {
    const q = plain(find.value.trim()), own = pick.regions.filter(r => r.includes("=")), shown = names.filter(([k, r]) => pick.regions.includes(k) || (q ? plain(r.name).includes(q) || plain(r.continent).startsWith(q) : false));
    const line = (key, name) => el("label", { className: "row" }, el("input", { type: "checkbox", checked: pick.regions.includes(key), onchange: e => { pick.regions = e.target.checked ? [...pick.regions, key] : pick.regions.filter(x => x !== key); again(); if (!e.target.checked) draw(); } }), el("div", {}, name), el("span", { textContent: `about ${gb(regionSize(key))}` }));
    list.replaceChildren(...own.map(r => line(r, regionName(r) + " (own area)")), ...shown.map(([k, r]) => line(k, r.name)), ...(!shown.length && !own.length ? [el("p", { textContent: q ? "Nothing found." : "Type the name of a country, or a continent, and tick what you need." })] : []));
  };
  find.oninput = draw;
  const zoom = el("select", { onchange: e => { pick.zoom = +e.target.value; draw(); again(); } }, [[12, "Main roads and villages"], [13, "Streets"], [14, "Streets, buildings and places"]].map(([v, t]) => new Option(t, v, false, v === pick.zoom)));
  const sides = ["Name", "West", "South", "East", "North"], f = sides.map(t => el("input", { size: t === "Name" ? 14 : 6, inputMode: t === "Name" ? "text" : "decimal", maxLength: t === "Name" ? 60 : 12, autocomplete: "off" }));
  const own = el("form", { className: "line" }, f.map((x, i) => el("label", {}, sides[i], x)), el("button", { textContent: "Add area" })), note = el("p", { className: "no" }); note.setAttribute("role", "alert");
  own.onsubmit = e => {
    e.preventDefault(); const name = f[0].value.trim(), v = f.slice(1).map(x => degrees(x.value)), no = boxProblem(name, v, pick.regions); note.textContent = no;
    if (no) { (/^(Give the area|There is already)/.test(no) ? f[0] : f[v.findIndex(x => !Number.isFinite(x)) + 1 || 1]).focus(); return; }
    pick.regions.push(`${name}=${v.join()}`); f.forEach(x => { x.value = ""; }); drawing.set(null); draw(); again(); added.textContent = `Added: ${name}. It is in the list above.`;
  };
  const added = el("p"); added.setAttribute("role", "status");
  f.slice(1).forEach(x => { x.oninput = () => { const v = f.slice(1).map(y => degrees(y.value)); drawing.set(boxProblem("x", v, []) ? null : v); }; }); // typing moves the box on the map
  let drawing = null; // the map is made when its part is first opened
  const mine = el("div", { className: "in" }, own, note, added), draws = el("details", {}, el("summary", { textContent: "An area of your own" }), mine);
  draws.ontoggle = () => { if (draws.open && !drawing) { drawing = areaMap(b => { f.slice(1).forEach((x, i) => { x.value = b ? b[i] : ""; }); note.textContent = added.textContent = ""; }, () => DETAIL[pick.zoom]); mine.prepend(drawing.node); } };
  const world = el("input", { type: "checkbox", checked: pick.world, onchange: e => { pick.world = e.target.checked; again(); } });
  const maps = group("Maps", () => gb(mapSize()), el("label", { className: "row" }, world, el("div", {}, "The whole world, as an overview"), el("span", { textContent: gb(WORLD) })),
    el("div", { className: "line" }, el("label", {}, "Street maps for", find), el("label", {}, "Detail", zoom)), list, draws);
  maps.open = true; draw(); if (update) maps.remove();
  redraw = () => { world.checked = pick.world; for (const [id, x] of ticks) x.checked = pick.items.includes(id); draw(); again(); };
  const tick = id => { const x = el("input", { type: "checkbox", checked: pick.items.includes(id), onchange: e => { pick.items = e.target.checked ? [...pick.items, id] : pick.items.filter(x => x !== id); again(); } }); ticks.set(id, x); return x; };
  for (const g of rel.groups) {
    const mine = rel.items.filter(i => i.group === g.id); if (!mine.length) continue;
    group(g.title, () => { const n = mine.filter(i => pick.items.includes(i.id)); return n.length ? `${n.length} of ${mine.length}, ${gb(n.reduce((a, i) => a + i.size, 0))}` : "none"; }, g.note && el("p", { textContent: g.note }),
      ...mine.map(i => el("label", { className: "row" }, tick(i.id), el("div", {}, i.title, update && had.items.has(i.id) && el("small", { className: "has", textContent: onStick(i) }), el("small", { textContent: `${i.licence}. From ${new URL(i.url).host}` }), i.private && el("small", { className: "priv", textContent: "No clear licence: for private use, do not pass it on." })), el("span", { textContent: gb(i.size) }))));
  }
  if (update) {
    const old = [...had.items.values()].filter(i => !item(i.wanted)); if (old.length) group("No longer in this release", () => { const n = old.filter(i => pick.items.includes(i.wanted)); return n.length ? `${n.length} of ${old.length}, ${gb(n.reduce((a, i) => a + i.size, 0))}` : "none"; }, el("p", { textContent: "They still work. Once deleted, they cannot be downloaded again with this release." }), ...old.map(i => el("label", { className: "row" }, tick(i.wanted), el("div", {}, i.title, el("small", { textContent: `Edition ${i.version}` })), el("span", { textContent: gb(i.size) }))));
    s.append(el("p", { className: "after", textContent: "The maps, the boot menu and the size of the encrypted area stay as they are. To change them, make the stick again." })); again(); return;
  }
  group("Encrypted area for saved files", () => `${pick.saved_mib / 1024} GB`, el("p", { textContent: "Used when you start a PC from the stick and want to keep settings and files. You choose its passphrase there." }), el("div", { className: "line" }, el("label", {}, "Size", el("select", { onchange: async e => { pick.saved_mib = +e.target.value; await measure(); again(); } }, SAVED.map(n => new Option(`${n} GB`, n * 1024, false, n * 1024 === pick.saved_mib))))));
  const radio = (v, title, text) => el("label", {}, el("input", { type: "radio", name: "menu", value: v, checked: pick.menu === v, onchange: () => menu(v) }), el("div", {}, el("b", { textContent: title }), el("span", { textContent: text })));
  const boot = el("fieldset", { className: "pick" }, radio("grub", "GRUB (recommended)", "Starts with Secure Boot on or off. PCs need UEFI, which nearly all have since about 2012."), radio("limine", "Limine", "Shown only when Secure Boot is off. Also starts old PCs without UEFI."));
  boot.setAttribute("aria-label", "Boot menu");
  async function menu(v) {
    if (v === "limine" && !await limine()) { boot.querySelector("[value=grub]").checked = true; pick.menu = "grub"; } else pick.menu = v;
    again();
  }
  group("Boot menu", () => pick.menu === "limine" ? "Limine" : "GRUB", el("p", { textContent: "What you see first when a PC starts from the stick. It makes no difference when you use the stick inside Windows or Linux." }), boot);
  again();
}
const limine = () => dialog("Before you choose Limine", [
  el("p", { textContent: "Limine has no signature that PCs with Secure Boot accept. This is what the stick then does:" }),
  el("ul", {}, ["Secure Boot on: it still starts, but with the GRUB menu. You do not see Limine.", "Secure Boot off: Limine starts. Then nothing checks who made the boot loader or the kernel. Limine compares checksums of the kernel and the start file, which finds a damaged stick, but not one that someone changed on purpose.", "PCs without UEFI: Limine starts. With GRUB these PCs cannot start the stick."].map(t => el("li", { textContent: t }))),
  el("p", { textContent: "Do not switch Secure Boot off just to see this menu. On a PC with BitLocker, Windows may then ask for the recovery key." }),
  el("p", { textContent: "With either menu, the DDayOS system file itself is not signature-checked at start." })], [["Use Limine", true], ["Keep GRUB", false, true]]);

// ---- check and erase
async function review(s) {
  // what will be erased is read once more: something may have come onto the stick since it was chosen, or another one is there
  const mine = turn; $("next").textContent = "Erase and make"; $("next").disabled = true; let now = null, no = "";
  try { now = (await invoke("sticks")).find(x => x.id === stick.id && drive(x) === drive(stick)); no = now ? now.problem : "This stick is not in its place any more. Plug it in and try again, or go back and choose another one."; } catch (e) { no = String(e); }
  if (turn !== mine) return;
  if (no) { const p = el("p", { className: "bad", textContent: no }); p.setAttribute("role", "alert"); s.append(el("h1", { textContent: "Is this right?" }), p); $("next").textContent = "Try again"; $("next").disabled = false; onNext = () => go(review); return; }
  take(now);
  const maps = pick.regions.map(regionName), down = rel.boot.parts.concat(rel.pack.parts).reduce((a, p) => a + p.size, 0) + pick.items.reduce((a, i) => a + item(i).size, 0) + mapSize();
  const priv = pick.items.filter(i => item(i).private).length, want = stick.serial.slice(-4), type = el("input", { autocomplete: "off", spellcheck: false, size: 8 }); type.id = "confirm";
  const dl = (...r) => el("dl", {}, r.flatMap(([a, b]) => [el("dt", { textContent: a }), el("dd", { textContent: b })]));
  s.append(el("h1", { textContent: "Is this right?" }), dl(["Stick", `${stick.name}, ${gb(stick.size)}, serial number ${stick.serial}`], ["On it now", stick.holds || "It looks empty"], ["Chat", pick.items.filter(i => item(i).group === "models").map(i => item(i).title.split(",")[0]).join(", ") || "none"],
    ["Maps", [pick.world && "world overview", ...maps].filter(Boolean).join(", ") || "none"], ["Contents", `about ${gb(total())}, ${gb(room - total())} free`], ["Boot menu", pick.menu === "limine" ? "Limine, and GRUB on PCs with Secure Boot on" : "GRUB"], ["Download", `about ${gb(down)}. At 50 Mbit/s that takes ${time(down / 6.25e6)}`]));
  if (!pick.regions.length) s.append(el("p", { className: "warn", textContent: "No street map is chosen, only the world overview. Go back if you want your country." }));
  if (priv) s.append(el("p", { className: "warn", textContent: `${priv} parts have no clear licence. They are for your own use: do not hand out copies of this stick.` }));
  s.append(saveButton(), el("p", { className: "bad", textContent: `Everything on “${stick.name}” (${gb(stick.size)}) will be erased.` }), el("div", { className: "line" }, el("label", {}, `Type the last 4 characters of its serial number: ${want}`, type)));
  $("next").textContent = "Erase and make"; $("next").disabled = true; type.oninput = () => { $("next").disabled = type.value.trim().toLowerCase() !== want.toLowerCase(); }; type.onkeydown = e => { if (e.key === "Enter" && !$("next").disabled) $("next").click(); }; type.focus({ preventScroll: true });
  onNext = () => begin("start", { selection: pick, stick });
}
const time = s => s < 90 ? "about a minute" : s < 5400 ? `about ${Math.round(s / 60)} minutes` : `about ${(s / 3600).toFixed(1)} hours`;

// ---- progress
const PHASES = { base: "Downloading the DDayOS system", plan: "Working out the exact sizes", ask: "Your permission is needed", check: "Checking the stick", write: "Downloading and writing", verify: "Reading everything back from the stick", update: "Downloading and replacing", boot: "Writing the part that starts a PC" };
const WORKING = {
  make: ["If something breaks off, start again with the same choices: it goes on from here.", "The stick cannot be used until it is finished. What is already on it stays, and you can go on later with the same choices."],
  update: ["Your own files are not touched. If something breaks off, start the update again.", "What is already changed stays changed, and some parts may be missing until you update again. Your own files are not touched."],
  check: ["Nothing on the stick is changed.", "The check is not finished. Nothing on the stick was changed."],
};
let speed = [], said = []; // said: sentences about things that were not done
function progress(s) {
  s.append(el("h1", { id: "phase", textContent: "Starting…" }), el("div", { id: "big", className: "bar wait" }, el("i")), el("p", { id: "what" }), el("p", { id: "left", className: "lead" }), el("p", { textContent: `You can use the PC meanwhile. Do not pull the stick out. ${WORKING[job][0]}` }));
  $("phase").setAttribute("aria-live", "polite"); $("back").hidden = true; $("next").textContent = "Stop"; $("next").className = "";
  onNext = async () => { if (await dialog("Stop now?", [el("p", { textContent: WORKING[job][1] })], [["Go on", false, true], ["Stop", true]])) { $("next").disabled = true; $("next").textContent = "Stopping…"; invoke("stop"); } };
}
listen("progress", ({ payload: p }) => {
  if (!here(progress)) return; if (p.phase === "note") { if (said.length < 100) said.push(p.what); return; }
  if (last?.phase !== p.phase) { speed = []; $("phase").textContent = job === "check" && p.phase === "verify" ? "Reading every file on the stick" : PHASES[p.phase] || "Working"; }
  last = p; const known = p.total > 0; $("big").className = known ? "bar" : "bar wait"; $("big").firstChild.style.width = known ? `${p.done / p.total * 100}%` : "";
  $("what").textContent = known ? `${p.what}. ${gb(p.done)} of ${gb(p.total)}` : p.what;
  const now = performance.now(); speed.push([now, p.done]); while (speed.length > 2 && now - speed[0][0] > 30000) speed.shift();
  const v = (p.done - speed[0][1]) / Math.max(1, now - speed[0][0]) * 1000; $("left").textContent = known && speed.length > 10 && v > 0 && !/ \(\d+%\)$/.test(p.what) ? `${(v / 1e6).toFixed(0)} MB/s, ${time((p.total - p.done) / v)} left in this part` : "";
});
const end = r => { result = r; if ($("ask").open) $("ask").close(); go(done); };
listen("done", ({ payload }) => end({ ok: true, report: payload })); listen("failed", ({ payload }) => end(payload));
listen("closing", () => { if (here(progress)) onNext(); });

// ---- done
function done(s) {
  $("back").hidden = true;
  if (job === "check" && result?.ok) return report(s, result.report);
  if (job === "check" && read) return report(s, read, `The part that starts a PC was not checked. ${result?.stopped ? "You stopped it." : result?.message || ""} What was found out about the files stays, here below.`);
  if (result?.ok && job === "update") return updated(s);
  if (result?.ok) {
    s.append(el("h1", { textContent: "The stick is ready" }), el("p", { className: "lead", textContent: "Every file was read back from the stick, and all of them are right. Eject it the usual way before you pull it out." }), el("h2", { textContent: "In Windows or Linux" }), el("p", { textContent: "Open the stick and then START-HERE.html. The emergency pages open at once." }),
      el("h2", { textContent: "To start a PC from it" }), el("p", { textContent: "Restart with the stick plugged in, and press the key for the boot menu: often F12, F11, F9 or Esc. Pick the USB stick." }), el("p", { textContent: "If a PC with Secure Boot refuses it, allow “Microsoft 3rd-party UEFI CA” in its firmware settings." }),
      el("h2", { textContent: "To make another one" }), el("p", { textContent: "Save your selection as a file, and open it the next time." }), saveButton());
    $("next").textContent = "Back to the start"; onNext = restart;
  } else {
    s.append(el("h1", { textContent: result?.stopped ? "Stopped" : "It did not work" }), result?.stopped ? el("p", { className: "lead", textContent: { make: "The stick is not usable yet. Start again with the same choices to go on.", update: "The update is not finished, and parts may be missing. Start it again to go on. Your own files were not touched.", check: "The check was not finished. Nothing on the stick was changed." }[job] }) : el("p", { className: "bad", textContent: result?.message || "" }));
    $("back").hidden = false; $("back").textContent = job === "make" ? "Change something" : "Back to the start"; $("next").textContent = "Try again"; onBack = job === "make" ? () => go(contents) : restart; onNext = { make: () => go(review), update: () => go(present), check: () => begin("start_check", { stick }) }[job]; s.append(...remarks());
  }
}
function restart() { take(null, true); job = "make"; show(0); }

(async () => {
  about = await invoke("about");
  const t = [about.test_key && "Test build: it trusts a test key, not the project's.", about.image && "Test run: it writes to a file, not to a stick."].filter(Boolean); if (t.length) { $("test").hidden = false; $("test").textContent = t.join(" "); }
  show(0);
})();
