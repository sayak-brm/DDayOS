"use strict";
// Updating and checking a stick that already has DDayOS on it.
let found = null, plan = null;
let had = { items: new Map(), maps: 0 }; // what is on the stick: documents under their names in the loaded release, and the bytes of all maps
let repair = null; // after a check with a bad result: its report, and whether the part that starts a PC is to be written again although its version is right
let shown = null; // the volume that `pick` was made for, and the documents that were on it: only what a person saw can they have taken the tick away from
const MONTHS = "January February March April May June July August September October November December".split(" ");
const day = d => { const m = /^(\d{4})-?(\d{2})-?(\d{2})/.exec(String(d ?? "")); return m && MONTHS[m[2] - 1] ? `${+m[3]} ${MONTHS[m[2] - 1]} ${m[1]}` : d ? tidy(String(d)) : "an unknown date"; };
const facts = (...r) => el("dl", {}, r.filter(Boolean).flatMap(([a, b]) => [el("dt", { textContent: a }), el("dd", { textContent: b })]));
const onStick = i => { const h = had.items.get(i.id); return !h.size ? "Not on the stick now. The update brings it." : h.id === i.id && h.version === i.version ? "On the stick, the same edition." : `On the stick: edition ${h.version}. This release has ${i.version}.`; };

/** Match what is on the stick with the release, and start with a selection that keeps all of it. */
function compare(f) {
  had = { items: new Map(), maps: f.maps.reduce((a, m) => a + m.size, 0) };
  for (const i of f.items) { const wanted = newest(i.id)?.id || i.id; if (!had.items.has(wanted)) had.items.set(wanted, { ...i, wanted }); }
  room = f.free + rel.pack.raw_size + had.maps + f.items.reduce((a, x) => a + x.size, 0);
  const items = f.begun?.length ? f.begun.map(i => newest(i)?.id || i).filter(i => item(i) || had.items.has(i)) : [...had.items.keys()]; // go on with an update that was stopped
  return { items: [...new Set(items)], regions: [], world: false, zoom: 14, saved_mib: 1024, menu: "grub" }; // an update uses only the items
}

// ---- what is on it
async function present(s) {
  const mine = turn, wait = el("p", { textContent: "Looking at the stick…" }); wait.setAttribute("role", "status");
  s.append(el("h1", { textContent: "What is on this stick" }), wait); $("next").disabled = true;
  try { found = await invoke("look", { stick, checked: repair?.report || null }); } catch (e) {
    if (turn !== mine) return; wait.className = "bad"; wait.textContent = String(e); $("next").disabled = false; $("next").textContent = "Try again"; onNext = () => go(present); return;
  }
  if (turn !== mine) return;
  const warn = textContent => s.append(el("p", { className: "warn", textContent }));
  if (shown && shown.volume !== found.volume || repair && repair.report.volume !== found.volume) { pick = shown = repair = null; found.damaged = []; found.changed = []; warn("This is not the stick that was here before. Your choices for that one do not count for this one."); }
  if (found.changed?.length && !repair?.tried) warn(`Since the check, ${count(found.changed.length, "file was", "files were")} changed or replaced: ${some(found.changed)}. What the check said about ${found.changed.length === 1 ? "it" : "them"} does not count any more. Check the stick again to be sure.`);
  const start = compare(found), now = [...had.items.keys()];
  if (!pick) pick = start; else pick.items = [...new Set([...pick.items, ...now.filter(i => !shown?.items.has(i))])].filter(i => item(i) || had.items.has(i)); // looked at again: what came meanwhile stays, what nobody has any more cannot
  shown = { volume: found.volume, items: new Set([...now, ...(shown?.items || [])]) }; if (found.begun?.length) s.append(el("p", { className: "warn", textContent: "The last update of this stick did not finish. Its choices are ticked in the next step, so you can go on with it." })); else if (found.unfinished) s.append(el("p", { className: "warn", textContent: "The last update of this stick did not finish. Go on to the step “Changes” to end it." }));
  const newer = [...had.items.values()].filter(i => item(i.wanted) && i.size && (i.id !== i.wanted || i.version !== item(i.wanted).version)).length, same = found.version === rel.version;
  wait.replaceWith(facts(["Stick", `${stick.name}, ${gb(stick.size)}, serial number ${stick.serial}`], ["DDayOS", `${found.version || "version not known"}${found.made ? `, made ${day(found.made)}` : ""}`], ["Newest release", same ? "The same as on the stick" : rel.version], ["Newer editions", newer ? `for ${count(newer, "part", "parts")}` : "none"], ["Boot menu", { grub: "GRUB", limine: "Limine" }[found.menu] || "not known"], ["Free", found.waiting ? `${gb(found.free - found.waiting)}, and ${gb(found.waiting)} more when the last update is ended` : gb(found.free)]));
  const row = (title, small, size) => el("div", { className: "row" }, el("div", {}, title, small && el("small", { textContent: small })), el("span", { textContent: gb(size) }));
  const group = (title, l, rows, open) => l.length && s.append(el("details", { open }, el("summary", {}, title, el("span", { textContent: `${l.length}, ${gb(l.reduce((a, x) => a + x.size, 0))}` })), el("div", { className: "in" }, rows)));
  const all = [...had.items.values()];
  for (const g of [...rel.groups, { id: null, title: "No longer in this release" }]) { const l = all.filter(i => (item(i.wanted)?.group ?? null) === g.id); group(g.title, l, l.map(i => row(item(i.wanted)?.title || i.title, item(i.wanted) ? onStick(item(i.wanted)) : `Edition ${i.version}`, i.size))); }
  group("Maps", found.maps, found.maps.map(m => row(m.title === "World" ? "The whole world, as an overview" : m.title, m.size ? `From ${day(m.date)}` : "Listed, but the file is not on the stick.", m.size)), true);
  $("next").disabled = false; onNext = () => go(contents);
}

// ---- what would change
const KINDS = [["add", "Added", "New on the stick."], ["replace", "Replaced", "A newer edition takes the place of the old one, or a good copy the place of a damaged one."], ["remove", "Deleted", "You took away the tick, or another document needs the place."], ["boot", "The part that starts a PC", "Written to its own place on the stick. For this the system asks for your permission."], ["programs", "Programs and pages", "Of these, only what differs is written."]];
async function changes(s) {
  const mine = turn, wait = el("p", { textContent: "Working out what would change…" }); wait.setAttribute("role", "status");
  s.append(el("h1", { textContent: "What will change" }), wait); $("next").textContent = "Update the stick"; $("next").disabled = true;
  try { plan = await invoke("plan_update", { found, wanted: pick.items }); } catch (e) {
    if (turn !== mine) return; wait.className = "bad"; wait.textContent = String(e); $("next").disabled = false; $("next").textContent = "Try again"; onNext = () => go(changes); return;
  }
  if (turn !== mine) return;
  for (const c of plan.changes) if (c.kind === "keep" && c.id === "boot" && repair?.boot) { c.kind = c.id; c.download = rel.boot.parts.reduce((a, p) => a + p.size, 0); plan.download += c.download; }
  const work = plan.changes.filter(c => c.kind !== "keep"), keep = plan.changes.filter(c => c.kind === "keep"), first = work.filter(c => c.delete_first && c.kind !== "remove");
  if (!work.length && !plan.problem && found.unfinished) {
    wait.textContent = "Nothing is added, replaced or deleted."; $("next").textContent = "Tidy up the stick"; $("next").disabled = false; onNext = () => begin("start_update", { plan, stick });
    s.append(el("p", { textContent: `The last update of this stick did not finish${found.waiting ? `, and ${gb(found.waiting)} of its downloads are still there. With these choices they are not needed` : ""}. “Tidy up the stick” removes what it left. Your own files stay.` })); return;
  }
  if (!work.length && !plan.problem) {
    wait.textContent = "Nothing. This stick already has all of it, in the newest editions."; $("next").textContent = "Check the stick";
    $("next").disabled = false; onNext = () => begin("start_check", { stick }, "check"); return;
  }
  wait.replaceWith(facts(["Stick", `${stick.name}, serial number ${stick.serial}`], ["Download", plan.download ? `${gb(plan.download)}. At 50 Mbit/s that takes ${time(plan.download / 6.25e6)}` : "nothing"], !plan.problem && ["Free afterwards", gb(plan.room_after)]));
  if (plan.problem) { const p = el("p", { className: "bad", textContent: plan.problem }); p.setAttribute("role", "alert"); s.append(p); }
  if (first.length) s.append(el("div", { className: "warn" }, el("p", { textContent: "There is not enough room for the old and the new edition at the same time. The old one of these is deleted before the new one is written:" }), el("ul", {}, first.map(c => el("li", { textContent: c.title }))), el("p", { textContent: "If the update stops in between, they are missing until you update again." })));
  const harmed = work.flatMap(c => c.damaged || []); // each one by its name: what is in them now is lost
  if (harmed.length) { const list = el("ul", { className: "paths", tabIndex: 0 }, harmed.map(textContent => el("li", { textContent }))); list.setAttribute("aria-label", "Damaged or changed files"); s.append(el("div", { className: "warn" }, el("p", { textContent: `${count(harmed.length, "file is", "files are")} damaged, or somebody changed ${harmed.length === 1 ? "it" : "them"}. The update replaces or deletes ${harmed.length === 1 ? "it" : "them"}. If you made a change yourself that you want to keep, copy the file into the folder my-files first.` })), list); }
  for (const [kind, title, text] of KINDS) {
    const l = work.filter(c => c.kind === kind); if (!l.length) continue;
    s.append(el("h2", { textContent: title }), el("p", { className: "sub", textContent: text }), el("ul", { className: "changes" }, l.map(c => el("li", {}, el("div", {}, c.title, (c.from || c.to) && el("small", { textContent: c.from && c.to && c.from !== c.to ? `${c.from} becomes ${c.to}` : c.to || c.from })), el("span", { textContent: c.download ? gb(c.download) : "" })))));
  }
  s.append(el("h2", { textContent: "What stays" }), el("ul", {}, el("li", { textContent: "Your own files: the folder my-files, and everything else you put on the stick." }), el("li", { textContent: "The encrypted area with your saved settings and files, all maps, and the choice of the boot menu." }), keep.length && el("li", { textContent: `${count(keep.length, "part", "parts")} that did not change.` })));
  if (keep.length) s.append(el("details", {}, el("summary", {}, "Parts that did not change", el("span", { textContent: String(keep.length) })), el("div", { className: "in" }, keep.map(c => el("div", { className: "row" }, el("div", {}, c.title))))));
  $("next").disabled = !!plan.problem; onNext = () => { if (repair) repair.tried = true; begin("start_update", { plan, stick }); };
}
const remarks = () => said.length ? [el("h2", { textContent: "Please note" }), el("ul", { className: "remarks" }, said.map(t => el("li", { textContent: t })))] : [];
function updated(s) {
  const tidied = plan?.changes.every(c => c.kind === "keep");
  if (tidied) s.append(el("h1", { textContent: "The stick is tidied up" }), el("p", { className: "lead", textContent: "What the last update left is gone. Nothing else was changed. Eject the stick the usual way before you pull it out." }), ...remarks());
  else s.append(el("h1", { textContent: said.length ? "The update is done" : "The stick is up to date" }), el("p", { className: "lead", textContent: (said.length ? "Not everything went as planned. Read the notes below. " : "") + "Everything new was read back from the stick and is right. Eject it the usual way before you pull it out." }), el("p", { textContent: "Your own files and the encrypted area were not touched. To test the parts that did not change as well, check the whole stick." }), ...remarks());
  const b = el("button", { type: "button", textContent: "Check the whole stick", onclick: () => begin("start_check", { stick }, "check") });
  s.append(el("div", { className: "file" }, b)); $("next").textContent = "Back to the start"; onNext = restart;
}

// ---- the report of a check
const isMap = f => f.startsWith("docs/maps/");
let read = null; // the report on the files, while the part that starts a PC is read on its own
/** `trouble`: why the part that starts a PC could not be read. The report on the files stands even so. */
function report(s, r, trouble) {
  if (read) { r = trouble ? read : { ...read, boot: r.boot }; read = null; }
  const all = [...r.missing, ...r.damaged], bad = all.length, [, state, boot] = /^(good|damaged|not checked)(?:: *(.*))?$/s.exec(r.boot) || [0, "not checked", r.boot], fine = !bad && state !== "damaged";
  result = { ok: true, report: r }; // to be shown once more, if the next step does not even begin
  if (trouble) { const p = el("p", { className: "bad", textContent: trouble }); p.setAttribute("role", "alert"); s.append(p); }
  s.append(el("h1", { textContent: !fine ? "Something is wrong with this stick" : state === "good" ? "The stick is in order" : "All files are right" }), el("p", { className: "lead", textContent: `${count(r.good, "file is", "files are")} right${bad ? `, ${r.missing.length} missing, ${r.damaged.length} damaged` : ". None is missing or damaged"}.` }));
  const files = (title, l, ...text) => {
    if (!l.length) return; const list = el("ul", { className: "paths", tabIndex: 0 }, l.slice(0, 500).map(p => el("li", { textContent: p })), l.length > 500 && el("li", { textContent: `and ${l.length - 500} more` })); list.setAttribute("aria-label", title);
    s.append(el("h2", { textContent: `${title}: ${l.length}` }), ...text.map(textContent => el("p", { className: "sub", textContent })), list);
  };
  if (state === "good") s.append(el("p", { textContent: "The part that starts a PC is right too." }));
  else if (state === "damaged") s.append(el("h2", { textContent: "The part that starts a PC is damaged" }), el("p", { className: "bad", textContent: boot }), el("p", { textContent: "The library and the programs can still work inside Windows or Linux, but the stick may not start a PC. “Update this stick” writes this part again." }));
  else s.append(el("h2", { textContent: "The part that starts a PC was not checked" }), el("p", { className: "sub", textContent: boot || "The reason is not known." }), el("div", { className: "file" }, el("button", { type: "button", textContent: "Check this part too", onclick: () => begin("start_check", { stick, onlyBoot: true }, "check", r) })));
  files("Damaged", r.damaged, "Do not trust these files. “Update this stick” downloads them again and replaces them" + (r.damaged.some(isMap) ? ", except the maps" : "") + ".", "If you changed one of them yourself, copy it into the folder my-files first.", "If other files are damaged at the next check, the stick is wearing out. Use a new one.");
  files("Missing", r.missing, `They were deleted, or never fully written. “Update this stick” downloads them again${r.missing.some(isMap) ? ", except the maps" : ""}.`);
  if (all.some(isMap)) s.append(el("p", { className: "warn", textContent: "An update cannot bring back maps. To get them again, make the stick new. Copy your own files to another place first, as that erases the stick." }));
  files("Not from DDayOS", r.unlisted, "Files that DDayOS did not put there. If they are yours, all is well. Do not open programs that you do not know.");
  if (!fine) { $("next").textContent = "Update this stick"; onNext = () => { job = "update"; pick = shown = null; repair = { report: r, boot: state === "damaged" }; if (rel) go(present); else show(0); }; $("back").hidden = false; $("back").textContent = "Back to the start"; onBack = restart; }
  else { $("next").textContent = "Back to the start"; onNext = restart; }
}
