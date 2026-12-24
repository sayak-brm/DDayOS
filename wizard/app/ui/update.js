"use strict";
// Updating and checking a stick that already has DDayOS on it.
let found = null, plan = null;
let had = { items: new Map(), maps: new Map(), other: [], world: null, zoom: 14 }; // what is on the stick, under the names of the loaded release
const MONTHS = "January February March April May June July August September October November December".split(" ");
const day = d => { const m = /^(\d{4})-?(\d{2})-?(\d{2})/.exec(String(d ?? "")); return m && MONTHS[m[2] - 1] ? `${+m[3]} ${MONTHS[m[2] - 1]} ${m[1]}` : d ? tidy(String(d)) : "an unknown date"; };
const facts = (...r) => el("dl", {}, r.filter(Boolean).flatMap(([a, b]) => [el("dt", { textContent: a }), el("dd", { textContent: b })]));
const onStick = i => { const h = had.items.get(i.id); return h.id === i.id && h.version === i.version ? "On the stick, the same edition." : `On the stick: edition ${h.version}. This release has ${i.version}.`; };

/** Match what is on the stick with the release, and start with a selection that keeps all of it. */
function compare(f) {
  had = { items: new Map(), maps: new Map(), other: [], world: null, zoom: 14 };
  for (const i of f.items) { const wanted = newest(i.id)?.id || i.id; if (!had.items.has(wanted)) had.items.set(wanted, { ...i, wanted }); }
  const zooms = [];
  for (const m of f.maps) {
    if (m.id === "world" || m.title === "World") { had.world = m; continue; }
    const b = m.boxes?.length === 1 ? m.boxes[0] : null, k = m.id && Object.hasOwn(rel.regions, m.id) ? m.id : Object.keys(rel.regions).find(k => rel.regions[k].name === m.title);
    const key = k || (b && !boxProblem(m.title, b, []) ? `${m.title}=${b.join()}` : null);
    if (!key) { had.other.push(m); continue; }
    had.maps.set(key, m); zooms.push(m.maxzoom || [12, 13, 14].sort((x, y) => Math.abs(m.size - regionMb(key) * 1e6 * DETAIL[x]) - Math.abs(m.size - regionMb(key) * 1e6 * DETAIL[y]))[0]);
  }
  had.zoom = DETAIL[Math.max(0, ...zooms)] ? Math.max(...zooms) : 14;
  room = f.free + rel.pack.raw_size + [...f.items, ...f.maps].reduce((a, x) => a + x.size, 0) - had.other.reduce((a, m) => a + m.size, 0);
  return { items: [...had.items.keys()], regions: [...had.maps.keys()], world: !!had.world, zoom: had.zoom, saved_mib: f.saved_mib || 1024, menu: f.menu === "limine" ? "limine" : "grub" };
}

// ---- what is on it
async function present(s) {
  const mine = turn, wait = el("p", { textContent: "Looking at the stick…" }); wait.setAttribute("role", "status");
  s.append(el("h1", { textContent: "What is on this stick" }), wait); $("next").disabled = true;
  try { found = await invoke("look", { stick }); } catch (e) {
    if (turn !== mine) return; wait.className = "bad"; wait.textContent = String(e); $("next").disabled = false; $("next").textContent = "Try again"; onNext = () => go(present); return;
  }
  if (turn !== mine) return;
  const start = compare(found); pick ||= start;
  const newer = [...had.items.values()].filter(i => item(i.wanted) && (i.id !== i.wanted || i.version !== item(i.wanted).version)).length, same = found.version === rel.version;
  wait.replaceWith(facts(["Stick", `${stick.name}, ${gb(stick.size)}, serial number ${stick.serial}`], ["DDayOS", `${tidy(found.version || "unknown version")}${found.made ? `, made ${day(found.made)}` : ""}`], ["Newest release", same ? "The same as on the stick" : rel.version], ["Newer editions", newer ? `for ${count(newer, "part", "parts")}` : "none"], ["Boot menu", found.menu === "limine" ? "Limine" : "GRUB"], ["Free", gb(found.free)]));
  const row = (title, small, size) => el("div", { className: "row" }, el("div", {}, title, small && el("small", { textContent: small })), el("span", { textContent: gb(size) }));
  const group = (title, l, rows, open) => l.length && s.append(el("details", { open }, el("summary", {}, title, el("span", { textContent: `${l.length}, ${gb(l.reduce((a, x) => a + x.size, 0))}` })), el("div", { className: "in" }, rows)));
  const all = [...had.items.values()];
  for (const g of [...rel.groups, { id: null, title: "No longer in this release" }]) { const l = all.filter(i => (item(i.wanted)?.group ?? null) === g.id); group(g.title, l, l.map(i => row(item(i.wanted)?.title || i.title, item(i.wanted) ? onStick(item(i.wanted)) : `Edition ${i.version}`, i.size))); }
  group("Maps", found.maps, found.maps.map(m => row(m === had.world ? "The whole world, as an overview" : m.title, `From ${day(m.date)}`, m.size)), true);
  if (had.other.length) s.append(el("p", { className: "after", textContent: `The wizard cannot tell which area these maps show, so it leaves them as they are: ${some(had.other.map(m => m.title))}.` }));
  $("next").disabled = false; onNext = () => go(contents);
}

// ---- what would change
const KINDS = [["add", "Added", "New on the stick."], ["replace", "Replaced", "A newer edition takes the place of the old one."], ["remove", "Deleted", "You took away the tick."], ["boot", "The part that starts a PC", "Written to its own place on the stick. For this the system asks for your permission."], ["programs", "Programs and pages", "The DDayOS programs, start pages and emergency pages."]];
async function changes(s) {
  const mine = turn, wait = el("p", { textContent: "Working out what would change…" }); wait.setAttribute("role", "status");
  s.append(el("h1", { textContent: "What will change" }), wait); $("next").textContent = "Update the stick"; $("next").disabled = true;
  try { plan = await invoke("plan_update", { found, wanted: pick }); } catch (e) {
    if (turn !== mine) return; wait.className = "bad"; wait.textContent = String(e); $("next").disabled = false; $("next").textContent = "Try again"; onNext = () => go(changes); return;
  }
  if (turn !== mine) return;
  const work = plan.changes.filter(c => c.kind !== "keep"), keep = plan.changes.filter(c => c.kind === "keep"), first = work.filter(c => c.delete_first && c.kind !== "remove");
  if (!work.length && !plan.problem) {
    wait.textContent = "Nothing. This stick already has all of it, in the newest editions."; $("next").textContent = "Check the stick";
    $("next").disabled = false; onNext = () => { job = "check"; begin("start_check", { stick }); }; return;
  }
  wait.replaceWith(facts(["Stick", `${stick.name}, serial number ${stick.serial}`], ["Download", plan.download ? `${gb(plan.download)}. At 50 Mbit/s that takes ${time(plan.download / 6.25e6)}` : "nothing"], !plan.problem && ["Free afterwards", gb(plan.room_after)]));
  if (plan.problem) { const p = el("p", { className: "bad", textContent: plan.problem }); p.setAttribute("role", "alert"); s.append(p, el("p", { textContent: "Go back and leave something out." })); }
  if (first.length) s.append(el("div", { className: "warn" }, el("p", { textContent: "There is not enough room for the old and the new edition at the same time. These are deleted first, and then downloaded:" }), el("ul", {}, first.map(c => el("li", { textContent: c.title }))), el("p", { textContent: "If the update stops in between, they are missing until you update again." })));
  for (const [kind, title, text] of KINDS) {
    const l = work.filter(c => c.kind === kind); if (!l.length) continue;
    s.append(el("h2", { textContent: title }), el("p", { className: "sub", textContent: text }), el("ul", { className: "changes" }, l.map(c => el("li", {}, el("div", {}, c.title, (c.from || c.to) && el("small", { textContent: c.from && c.to ? `${c.from} becomes ${c.to}` : c.to || c.from })), el("span", { textContent: c.download ? gb(c.download) : "" })))));
  }
  s.append(el("h2", { textContent: "What stays" }), el("ul", {}, el("li", { textContent: "Your own files: the folder my-files, and everything else you put on the stick." }), el("li", { textContent: "The encrypted area with your saved settings and files." }), keep.length && el("li", { textContent: `${count(keep.length, "part", "parts")} that did not change.` })));
  if (keep.length) s.append(el("details", {}, el("summary", {}, "Parts that did not change", el("span", { textContent: String(keep.length) })), el("div", { className: "in" }, keep.map(c => el("div", { className: "row" }, el("div", {}, c.title))))));
  $("next").disabled = !!plan.problem; onNext = () => begin("start_update", { plan, stick });
}
function updated(s) {
  s.append(el("h1", { textContent: "The stick is up to date" }), el("p", { className: "lead", textContent: "Everything new was read back from the stick and is right. Eject it the usual way before you pull it out." }), el("p", { textContent: "Your own files and the encrypted area were not touched. To test the parts that did not change as well, check the whole stick." }));
  const b = el("button", { type: "button", textContent: "Check the whole stick", onclick: () => { job = "check"; begin("start_check", { stick }); } });
  s.append(el("div", { className: "file" }, b)); $("next").textContent = "Back to the start"; onNext = restart;
}

// ---- the report of a check
function report(s, r) {
  const bad = r.missing.length + r.damaged.length, boot = !r.boot || /^(ok|good|right)$/i.test(r.boot) || r.boot === true ? "" : String(r.boot), fine = !bad && !boot;
  s.append(el("h1", { textContent: fine ? "The stick is in order" : "Something is wrong with this stick" }), el("p", { className: "lead", textContent: `${count(r.good, "file is", "files are")} right${bad ? `, ${r.missing.length} missing, ${r.damaged.length} damaged` : ". None is missing or damaged"}.` }));
  const files = (title, l, ...text) => {
    if (!l.length) return; const list = el("ul", { className: "paths", tabIndex: 0 }, l.slice(0, 500).map(p => el("li", { textContent: p })), l.length > 500 && el("li", { textContent: `and ${l.length - 500} more` })); list.setAttribute("aria-label", title);
    s.append(el("h2", { textContent: `${title}: ${l.length}` }), ...text.map(textContent => el("p", { className: "sub", textContent })), list);
  };
  if (boot) s.append(el("p", { className: "bad", textContent: boot }), el("p", { textContent: "The library and the programs can still work inside Windows or Linux, but the stick may not start a PC. “Update a stick” writes this part again." }));
  files("Damaged", r.damaged, "Do not trust these files. Copy your own files to another place first. Then delete the damaged ones in the file manager and choose “Update a stick”: it downloads them again.", "If other files are damaged at the next check, the stick is wearing out. Use a new one.");
  files("Missing", r.missing, "They were deleted, or never fully written. “Update a stick” downloads them again.");
  files("Not from DDayOS", r.unlisted, "Files that DDayOS did not put there. If they are yours, all is well. Do not open programs that you do not know.");
  if (!fine) { $("next").textContent = "Update this stick"; onNext = () => { job = "update"; pick = null; if (rel) go(present); else show(0); }; $("back").hidden = false; $("back").textContent = "Back to the start"; onBack = restart; }
  else { $("next").textContent = "Back to the start"; onNext = restart; }
}
