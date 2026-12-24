"use strict";
// A selection in a file, to make a second stick. The file may come from anyone: a new selection is built from the few
// fields we know, each checked against the loaded release. Nothing else in it is used, least of all a stick.
const FILE_FORMAT = 1, FILE_KIND = "DDayOS selection", FILE_LARGEST = 256 * 1024;
const own = (o, k) => Object.hasOwn(o, k) ? o[k] : undefined, plainObject = o => typeof o === "object" && o !== null && !Array.isArray(o);
const tidy = t => { const s = t.replace(/[\p{Cc}\p{Cf}]/gu, " ").trim(); return s.length > 60 ? s.slice(0, 57) + "\u2026" : s || "(no name)"; };
const some = (l, n = 6) => l.slice(0, n).map(tidy).join(", ") + (l.length > n ? ` and ${l.length - n} more` : "");
const stem = id => id.replace(/[_-]\d{4}-\d{2}[a-z]?$/, ""); // the same work in another edition
const newest = id => item(id) || rel.items.find(i => stem(i.id) === stem(id));
const count = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/** Gives { pick, notes }, or throws a sentence for the person. */
function readSelection(text) {
  const no = t => { throw new Error(t); }, wrong = "This file is not a DDayOS selection. Nothing was changed.";
  if (text.length > FILE_LARGEST) no("This file is too large for a selection. Nothing was changed.");
  let j; try { j = JSON.parse(text.replace(/^\ufeff/, "")); } catch { no("This file cannot be read: it is not a selection, or it is damaged. Nothing was changed."); }
  if (!plainObject(j) || own(j, "kind") !== FILE_KIND) no(wrong);
  const f = own(j, "format"); if (!Number.isInteger(f) || f < 1) no(wrong);
  if (f > FILE_FORMAT) no("This file was made by a newer wizard. Get the newest one from the project page.");
  const s = own(j, "selection"); if (!plainObject(s)) no(wrong);
  const bad = what => no(`Something is wrong in this file: ${what}. Nothing was changed.`), notes = [];
  const list = (k, most, what) => { const v = own(s, k); if (!Array.isArray(v) || v.length > most || !v.every(x => typeof x === "string" && x.length <= 200)) bad(what); return [...new Set(v)]; };
  const items = list("items", 2000, "the list of items"), regions = list("regions", 400, "the list of maps");
  const world = own(s, "world"), zoom = own(s, "zoom"), saved_mib = own(s, "saved_mib"), menu = own(s, "menu");
  if (typeof world !== "boolean") bad("the choice of the world map");
  if (!Object.keys(DETAIL).map(Number).includes(zoom)) bad("the map detail");
  if (!SAVED.map(n => n * 1024).includes(saved_mib)) bad("the size of the saved area");
  if (menu !== "grub" && menu !== "limine") bad("the boot menu");

  const pick = { items: [], regions: [], world, zoom, saved_mib, menu }, gone = [], newer = [], noMap = [];
  for (const id of items) { const i = newest(id); if (!i) { gone.push(id); continue; } if (i.id !== id) newer.push(i.title); if (!pick.items.includes(i.id)) pick.items.push(i.id); }
  for (const r of regions) {
    const at = r.indexOf("=");
    if (at < 0) { if (Object.hasOwn(rel.regions, r) && !pick.regions.some(x => mapId(x) === r)) pick.regions.push(r); else noMap.push(r); continue; }
    const name = r.slice(0, at).trim(), v = r.slice(at + 1).split(",").map(degrees);
    if (v.length !== 4 || boxProblem(name, v, pick.regions)) noMap.push(name); else pick.regions.push(`${name}=${v.join()}`);
  }
  if (gone.length) notes.push(`${count(gone.length, "item is", "items are")} not in this release and left out: ${some(gone)}.`);
  if (newer.length) notes.push(`${count(newer.length, "item has", "items have")} a newer edition in this release, and that one is taken: ${some(newer)}.`);
  if (noMap.length) notes.push(`${count(noMap.length, "map area is", "map areas are")} not known, not possible or there twice, and left out: ${some(noMap)}.`);
  const other = [...Object.keys(j).filter(k => !["kind", "format", "release", "selection"].includes(k)), ...Object.keys(s).filter(k => !Object.hasOwn(pick, k))];
  if (other.length) notes.push(`The file also holds things that a selection does not have. They were ignored: ${some([...new Set(other)])}.`);
  return { pick, notes };
}

/** A button that asks for a file and gives its selection to `take`. */
function loadButton(take) {
  const file = el("input", { type: "file", accept: ".json,application/json", hidden: true }), say = el("p", { className: "no" }); say.setAttribute("role", "alert"); file.setAttribute("aria-label", "Selection file");
  file.onchange = async () => {
    const f = file.files[0]; file.value = ""; if (!f) return; say.textContent = "";
    try { if (f.size > FILE_LARGEST) throw new Error("This file is too large for a selection. Nothing was changed."); await take(readSelection(await f.text())); } catch (e) { say.textContent = e.message; }
  };
  return el("div", { className: "file" }, el("button", { type: "button", textContent: "Open a saved selection", onclick: () => file.click() }), file, say);
}
/** A button that saves the present selection into the downloads folder. The stick is not part of it. */
function saveButton() {
  const say = el("p"), b = el("button", { type: "button", textContent: "Save this selection as a file" }); say.setAttribute("role", "status");
  b.onclick = async () => { b.disabled = true; try { const p = await invoke("save_selection", { selection: pick }); say.className = ""; say.textContent = `Saved as ${p}. To use it, choose “Open a saved selection” in the step “Preset”.`; } catch (e) { say.className = "no"; say.textContent = String(e); } b.disabled = false; b.focus(); };
  return el("div", { className: "file" }, b, say);
}
