"use strict";
// A box drawn on a small world map: by mouse, touch or keyboard. The land comes from the region list of the release
// (half-degree cells), so nothing is downloaded for it. Areas do not cross the 180 degree line: see boxProblem().
const TOP = 85, BOTTOM = -60, STEPS_AT = { 1: 1, 2: .5, 4: .2, 8: .1, 16: .1 };
const tenth = v => Math.round(v * 10) / 10 || 0, within = (v, a, b) => Math.min(b, Math.max(a, v));
const mapId = r => r.includes("=") ? r.split("=")[0].toLowerCase().split(/[^a-z0-9]+/).filter(Boolean).join("-") : r; // as the core names the file

/** What is wrong with an area, as a sentence. Empty when it is fine. The core checks the same once more. */
function boxProblem(name, [w, s, e, n], taken) {
  if (!mapId(name + "=") || name.length > 60 || /[=,\p{Cc}\p{Cf}]/u.test(name)) return "Give the area a name of up to 60 characters, with a letter from a to z or a digit in it, and without = or a comma.";
  if (![w, s, e, n].every(Number.isFinite)) return "Give all four sides in degrees, like 12.5 or -3.";
  if (w < -180 || e > 180 || s < -85 || n > 85) return "West and east go from -180 to 180, south and north from -85 to 85.";
  if (s >= n) return "South must be less than north.";
  if (w >= e) return "West must be less than east. An area cannot cross the 180 degree line in the Pacific: add two areas there, one that ends at 180 and one that starts at -180.";
  if (mapId(name + "=") === "world" || taken.some(r => mapId(r) === mapId(name + "="))) return "There is already a map with this name. Choose another one.";
  return "";
}
const degrees = t => /^\s*[-\u2212]?\d{1,3}([.,]\d{1,6})?\s*$/.test(t) ? Number(t.trim().replace("\u2212", "-").replace(",", ".")) : NaN;

// ---- which countries lie in a half-degree cell, and about how many MB its street map has
let grid = null, gridOf = null;
function cells() {
  if (gridOf === rel) return grid;
  grid = new Map(); gridOf = rel;
  for (const r of Object.values(rel.regions)) {
    const mine = []; for (const [y, v] of Object.entries(r.cells)) for (let i = 0; i < v.length; i += 2) for (let x = v[i]; x <= v[i + 1]; x++) mine.push(y * 1000 + x);
    for (const k of mine) { const c = grid.get(k) || { names: [], mb: 0 }; c.names.push(r.name); c.mb += r.mb / mine.length; grid.set(k, c); }
  }
  return grid;
}
const cellAt = (lon, lat) => cells().get(Math.floor(lat * 2) * 1000 + Math.floor(lon * 2));
/** Lines between the countries. A cell that several share counts for the first of them. */
function borders() {
  const g = cells(), name = k => g.get(k)?.names[0]; let d = "";
  for (const k of g.keys()) { const y = Math.floor((k + 500) / 1000), x = k - y * 1000, a = name(k), right = name(k + 1), up = name(k + 1000); if (right && right !== a) d += `M${(x + 1) / 2} ${-y / 2}v-.5`; if (up && up !== a) d += `M${x / 2} ${-(y + 1) / 2}h.5`; }
  return d;
}
const seen = new Map();
/** Estimated MB at full detail, and the countries it touches, the largest share first. */
function boxInfo(b) {
  const key = b.join(); if (gridOf === rel && seen.has(key)) return seen.get(key);
  const g = cells(), [w, s, e, n] = b, share = new Map(); let mb = 0;
  for (let y = Math.floor(s * 2); y < n * 2; y++) for (let x = Math.floor(w * 2); x < e * 2; x++) {
    const part = Math.max(0, Math.min(e * 2, x + 1) - Math.max(w * 2, x)) * Math.max(0, Math.min(n * 2, y + 1) - Math.max(s * 2, y)), c = g.get(y * 1000 + x);
    mb += part * (c ? c.mb / c.names.length : .02); // open sea has little on it
    if (c) for (const t of c.names) share.set(t, (share.get(t) || 0) + part / c.names.length);
  }
  if (seen.size > 200) seen.clear();
  const info = { mb: Math.max(1, Math.round(mb)), names: [...share].sort((a, b) => b[1] - a[1]).map(x => x[0]) }; seen.set(key, info); return info;
}
const side = (v, plus, minus) => `${Math.abs(v)}\u00b0${v < 0 ? " " + minus : v > 0 ? " " + plus : ""}`;
const boxText = ([w, s, e, n]) => `${side(w, "east", "west")} to ${side(e, "east", "west")}, ${side(s, "north", "south")} to ${side(n, "north", "south")}`;

/** The map. `changed` gets the box as [west, south, east, north], or null, whenever the person changes it. */
function areaMap(changed, detail) {
  const NS = "http://www.w3.org/2000/svg", svg = (t, p = {}, ...c) => { const x = document.createElementNS(NS, t); for (const [k, v] of Object.entries(p)) x.setAttribute(k, v); x.append(...c); return x; };
  const runs = list => list.flatMap(r => Object.entries(r.cells).flatMap(([y, v]) => { const o = []; for (let i = 0; i < v.length; i += 2) o.push(`M${v[i] / 2} ${-y / 2}h${(v[i + 1] - v[i] + 1) / 2}v-.5h${-(v[i + 1] - v[i] + 1) / 2}z`); return o; })).join("");
  let lines = ""; for (let x = -150; x < 180; x += 30) lines += `M${x} ${-TOP}V${-BOTTOM}`; for (let y = -60; y <= 60; y += 30) lines += `M-180 ${y}H180`;
  const chosen = svg("path", { class: "chosen" }), drawn = svg("rect", { class: "box" }), grips = [[0, 1], [2, 1], [0, 3], [2, 3]].map(([x, y]) => { const g = svg("g", { class: "grip" }, svg("circle", { class: "reach" }), svg("circle", { class: "dot" })); g.corner = [x, y]; return g; });
  const map = svg("svg", { class: "world", tabindex: 0, role: "application", "aria-roledescription": "map", "aria-label": "World map for drawing an area", "aria-describedby": "maphelp" }, svg("rect", { class: "sea", x: -180, y: -TOP, width: 360, height: TOP - BOTTOM }), svg("path", { class: "land", d: runs(Object.values(rel.regions)) }), svg("path", { class: "lines", d: lines }), chosen, svg("path", { class: "borders", d: borders() }), drawn, ...grips);
  const help = el("p", { id: "maphelp" }, "Drag to draw a box. Drag inside it to move it, or a corner to change it. Double-click to look closer. ", el("br"), "By keyboard: arrow keys move the box, Shift and arrow keys change its size, + and - look closer or wider, Delete clears it.");
  const says = el("p", { className: "says" }), quiet = el("p", { className: "hide" }), spot = el("span", { className: "spot" }); quiet.setAttribute("role", "status"); spot.setAttribute("aria-hidden", "true");
  let box = null, k = 1, view = { x: -180, y: -TOP }, wait = 0;
  const W = () => 360 / k, H = () => (TOP - BOTTOM) / k;
  function look(cx, cy) { view = { x: within(cx - W() / 2, -180, 180 - W()), y: within(cy - H() / 2, -TOP, -BOTTOM - H()) }; }
  function follow() { // keep the box in sight
    const [w, s, e, n] = box; if (w < view.x || e > view.x + W() || -n < view.y || -s > view.y + H()) look((w + e) / 2, -(s + n) / 2);
  }
  function zoom(to, at) { const c = at || (box ? [(box[0] + box[2]) / 2, -(box[1] + box[3]) / 2] : [view.x + W() / 2, view.y + H() / 2]); k = within(to, 1, 16); spot.textContent = ""; look(...c); draw(); }
  function draw() {
    map.setAttribute("viewBox", `${view.x} ${view.y} ${W()} ${H()}`); closer.disabled = k >= 16; wider.disabled = k <= 1; clear.disabled = !box;
    const px = W() / (map.clientWidth || 640);
    for (const x of [drawn, ...grips]) x.style.display = box ? "" : "none";
    if (box) {
      const [w, s, e, n] = box; for (const [a, v] of Object.entries({ x: w, y: -n, width: e - w, height: n - s })) drawn.setAttribute(a, v);
      const reach = within(Math.min(e - w, n - s) / 3, 6 * px, 15 * px); // a small box still has an inside to hold
      for (const g of grips) { g.setAttribute("transform", `translate(${box[g.corner[0]]} ${-box[g.corner[1]]})`); g.children[0].setAttribute("r", reach); g.children[1].setAttribute("r", 5 * px); }
    }
    tell();
  }
  function tell() {
    let t = "No box yet.";
    if (box) { const i = boxInfo(box), more = i.names.length - 4; t = `${boxText(box)}. About ${gb(i.mb * 1e6 * detail())}. ${i.names.length ? "Touches " + i.names.slice(0, 4).join(", ") + (more > 0 ? ` and ${more} more` : "") : "Only sea"}.`; }
    if (says.textContent === t) return; says.textContent = t; clearTimeout(wait); wait = setTimeout(() => { quiet.textContent = t; }, 500); // one message, after the keys rest
  }
  const put = (b, mine = true) => { box = b && [tenth(b[0]), tenth(b[1]), tenth(b[2]), tenth(b[3])]; draw(); if (mine) changed(box); };

  // ---- mouse, pen and touch
  const at = ev => { const p = new DOMPoint(ev.clientX, ev.clientY).matrixTransform(map.getScreenCTM().inverse()); return [within(p.x, -180, 180), within(-p.y, BOTTOM, TOP)]; };
  let drag = null;
  map.onpointerdown = ev => {
    if (ev.button || drag) return; ev.preventDefault(); map.focus({ preventScroll: true }); map.setPointerCapture(ev.pointerId);
    const [x, y] = at(ev), g = ev.target.closest(".grip"), old = box;
    if (g) drag = { id: ev.pointerId, fix: [box[2 - g.corner[0]], box[4 - g.corner[1]]], old };
    else if (box && x > box[0] && x < box[2] && y > box[1] && y < box[3]) drag = { id: ev.pointerId, from: [x, y], old };
    else drag = { id: ev.pointerId, fix: [x, y], fresh: [ev.clientX, ev.clientY], old };
  };
  map.onpointermove = ev => {
    const [x, y] = at(ev);
    if (!drag) { const c = cellAt(x, y); spot.textContent = c ? c.names.slice(0, 3).join(" / ") : ""; return; }
    if (ev.pointerId !== drag.id) return;
    if (drag.from) { const [w, s, e, n] = drag.old, dx = within(x - drag.from[0], -180 - w, 180 - e), dy = within(y - drag.from[1], Math.min(0, BOTTOM - s), Math.max(0, TOP - n)); return put([w + dx, s + dy, e + dx, n + dy]); }
    if (drag.fresh && Math.hypot(ev.clientX - drag.fresh[0], ev.clientY - drag.fresh[1]) < 5) return; // a click, not a box
    drag.fresh = null; const [a, b] = drag.fix, l = .1;
    put([Math.min(a, x), Math.min(b, y), Math.max(a, x), Math.max(b, y)].map((v, i, q) => i > 1 && v - q[i - 2] < l ? q[i - 2] + l : v));
  };
  map.onpointerup = ev => { if (ev.pointerId === drag?.id) drag = null; };
  map.onpointercancel = ev => { if (ev.pointerId === drag?.id) { const o = drag.old; drag = null; put(o); } };
  map.onpointerleave = () => { spot.textContent = ""; };
  map.ondblclick = ev => { const [x, y] = at(ev); zoom(k * 2, [x, -y]); };

  // ---- keyboard
  map.onkeydown = ev => {
    if (ev.ctrlKey || ev.altKey || ev.metaKey) return;
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[ev.key], st = STEPS_AT[k];
    if (d) {
      if (!box) { const c = [view.x + W() / 2, -(view.y + H() / 2)], r = 10 / k; put([c[0] - r, c[1] - r, c[0] + r, c[1] + r]); }
      else {
        let [w, s, e, n] = box; const dx = d[0] * st, dy = d[1] * st;
        if (ev.shiftKey) { e = within(e + dx, w + .1, 180); s = within(s + dy, -85, n - .1); } // right and down make it larger
        else { const mx = within(dx, -180 - w, 180 - e), my = within(dy, Math.min(0, BOTTOM - s), Math.max(0, TOP - n)); w += mx; e += mx; s += my; n += my; }
        box = [w, s, e, n]; follow(); put(box);
      }
    } else if (ev.key === "+" || ev.key === "=") zoom(k * 2); else if (ev.key === "-") zoom(k / 2);
    else if (ev.key === "Delete" || ev.key === "Backspace") put(null); else return;
    ev.preventDefault();
  };
  const button = (t, f) => el("button", { type: "button", textContent: t, onclick: f });
  const closer = button("Closer", () => zoom(k * 2)), wider = button("Wider", () => zoom(k / 2)), clear = button("Clear the box", () => { put(null); map.focus({ preventScroll: true }); });
  const node = el("div", { className: "area" }, help, el("div", { className: "sheet" }, map, spot), el("div", { className: "tools" }, closer, wider, clear), says, quiet);
  const chose = () => { // what is already ticked is marked on the map
    const own = pick.regions.filter(r => r.includes("=")).map(r => { const [w, s, e, n] = r.split("=")[1].split(","); return `M${w} ${-s}H${e}V${-n}H${w}z`; });
    chosen.setAttribute("d", runs(pick.regions.filter(r => !r.includes("=")).map(r => rel.regions[r])) + own.join(""));
  };
  new ResizeObserver(draw).observe(map); chose(); draw();
  return { node, set: b => { box = b; if (b) follow(); draw(); }, refresh: () => { chose(); tell(); } };
}
