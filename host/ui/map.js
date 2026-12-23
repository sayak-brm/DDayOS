import * as ml from "./lib/maplibre-gl.mjs";
import { layers, namedFlavor } from "./lib/basemaps.mjs";

/** The package's dark colours are made to sit behind other data. Here the map is the point: brighter roads, water and names. */
const DARK = {
  background: "#0e1412", earth: "#141c18", water: "#15364a", park_a: "#173125", park_b: "#173125", wood_a: "#162b20", wood_b: "#162b20", scrub_a: "#18291f", scrub_b: "#18291f", hospital: "#4a2224", school: "#25282a", buildings: "#26312c", glacier: "#2c3a40",
  highway: "#e0a24e", highway_casing_early: "#141c18", highway_casing_late: "#141c18", major: "#a3b3aa", major_casing_early: "#141c18", major_casing_late: "#141c18", link: "#8b9a92", minor_a: "#66756d", minor_b: "#66756d", minor_service: "#4b5852", other: "#55635b",
  bridges_highway: "#e0a24e", bridges_major: "#a3b3aa", bridges_link: "#8b9a92", bridges_minor: "#66756d", bridges_other: "#55635b", tunnel_highway: "#8a6a3c", tunnel_major: "#6c7a72", tunnel_link: "#6c7a72", tunnel_minor: "#4b5852", tunnel_other: "#4b5852",
  railway: "#7d8b9a", boundaries: "#9db0a6", roads_label_minor: "#c4d1c9", roads_label_minor_halo: "#0e1412", roads_label_major: "#e8efea", roads_label_major_halo: "#0e1412", ocean_label: "#8fb4c9", subplace_label: "#bccac2", subplace_label_halo: "#0e1412", city_label: "#f3f8f4", city_label_halo: "#0e1412", state_label: "#8b9a92", state_label_halo: "#0e1412", country_label: "#c4d1c9",
  pois: { blue: "#7db4ff", green: "#5fdc98", lapis: "#9aa8ff", pink: "#ff9ccb", red: "#ff8f85", slategray: "#b6c3cc", tangerine: "#ffb95e", turquoise: "#5fd6cf" },
};
const $ = id => document.getElementById(id), here = new URL("./", location.href).href;
const say = t => { $("info").textContent = t; };
const list = await fetch("maps/maps.json").then(r => r.ok ? r.json() : null).catch(() => null);
fetch("api/status").then(r => r.json()).then(s => { if (s.library.url) { $("library").href = s.library.url; $("library").hidden = false; } }).catch(() => {});
if (!list?.maps?.length) say("There are no maps on this stick.");
else start(list.maps);

/** The basemap package still writes some filters the old way, which cannot be combined with "within". */
function modern(f) {
  const [op, k, ...v] = f, get = typeof k === "string" ? (k === "$type" ? ["geometry-type"] : ["get", k]) : null;
  if (op === "all" || op === "any") return [op, ...f.slice(1).map(modern)];
  if (op === "none") return ["!", ["any", ...f.slice(1).map(modern)]];
  if (!get) return f;
  if (op === "in") return ["in", get, ["literal", v]];
  if (op === "!in") return ["!", ["in", get, ["literal", v]]];
  if (op === "has") return ["has", k];
  if (op === "!has") return ["!", ["has", k]];
  return [op, get, ...v];
}

/** World map below, detailed regions above it from zoom 9. Labels of the world map stop where a region takes over. */
function style(maps, theme) {
  const world = maps.find(m => !m.boxes), regions = maps.filter(m => m.boxes), flavor = theme === "light" ? namedFlavor("light") : { ...namedFlavor("dark"), ...DARK };
  const source = m => ({ type: "vector", url: `pmtiles://${here}maps/${m.file}`, attribution: '<a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer">© OpenStreetMap contributors</a>' });
  const covered = { type: "MultiPolygon", coordinates: regions.flatMap(m => m.boxes.map(([w, s, e, n]) => [[[w, s], [e, s], [e, n], [w, n], [w, s]]])) };
  const isLabel = new Set(layers("x", flavor, { labelsOnly: true, lang: "en" }).map(l => l.id)), out = [], sources = {};
  const all = m => layers(m.id, flavor, { lang: "en" });
  if (world) { sources.world = source(world); out.push(...all(world).filter(l => !isLabel.has(l.id)).map(l => ({ ...l, id: "world-" + l.id }))); }
  for (const m of regions) { sources[m.id] = source(m); out.push(...all(m).filter(l => l.type !== "background" && !isLabel.has(l.id)).map(l => ({ ...l, id: `${m.id}-${l.id}`, minzoom: Math.max(l.minzoom ?? 0, m.minzoom) }))); }
  if (world) for (const l of all(world).filter(l => isLabel.has(l.id))) {
    const min = l.minzoom ?? 0, max = l.maxzoom ?? 24, first = regions[0]?.minzoom ?? 24;
    if (min < first) out.push({ ...l, id: "world-low-" + l.id, minzoom: min, maxzoom: Math.min(max, first) });
    if (max > first) out.push({ ...l, id: "world-high-" + l.id, minzoom: Math.max(min, first), maxzoom: max, filter: ["all", ...(l.filter ? [modern(l.filter)] : []), ["!", ["within", covered]]] });
  }
  for (const m of regions) out.push(...all(m).filter(l => isLabel.has(l.id)).map(l => ({ ...l, id: `${m.id}-${l.id}`, minzoom: Math.max(l.minzoom ?? 0, m.minzoom) })).filter(l => (l.maxzoom ?? 24) > l.minzoom));
  return { version: 8, glyphs: `${here}lib/fonts/{fontstack}/{range}.pbf`, sprite: `${here}lib/sprites/v4/${theme === "light" ? "light" : "dark"}`, sources, layers: out };
}

function start(maps) {
  ml.setWorkerUrl(here + "lib/maplibre-gl-worker.mjs");
  ml.addProtocol("pmtiles", new globalThis.pmtiles.Protocol().tile);
  const theme = () => document.documentElement.dataset.theme, regions = maps.filter(m => m.boxes);
  const bounds = m => m.boxes.reduce((b, [w, s, e, n]) => [Math.min(b[0], w), Math.min(b[1], s), Math.max(b[2], e), Math.max(b[3], n)], [180, 90, -180, -90]);
  const map = new ml.Map({ container: "map", style: style(maps, theme()), hash: true, maxZoom: 18, attributionControl: { compact: false }, ...(regions[0] ? { bounds: bounds(regions[0]), fitBoundsOptions: { padding: 20 } } : { center: [20, 20], zoom: 1.5 }) });
  globalThis.dday = map;
  map.addControl(new ml.NavigationControl({ visualizePitch: false })); map.addControl(new ml.ScaleControl({ maxWidth: 140 }));
  addEventListener("themechange", e => map.setStyle(style(maps, e.detail)));
  map.on("error", e => { console.warn(e.error?.message || e); });

  // Say why the map stops getting sharper.
  const deep = Math.max(...maps.map(m => m.maxzoom)), low = maps.find(m => !m.boxes)?.maxzoom ?? 0;
  const inside = ({ lng, lat }) => regions.some(m => m.boxes.some(([w, s, e, n]) => lng >= w && lng <= e && lat >= s && lat <= n));
  const detail = () => say(map.getZoom() > low + 1.5 && !inside(map.getCenter()) ? `Only an overview here. This stick has street maps for: ${regions.map(m => m.title).join(", ") || "no region"}.` : "");
  map.on("moveend", detail); map.on("load", detail);

  // A point: its coordinates, and the distance and direction to a second one.
  let from = null, spot = null, pins = [];
  const text = p => `${Math.abs(p.lat).toFixed(5)}° ${p.lat < 0 ? "S" : "N"}, ${Math.abs(p.lng).toFixed(5)}° ${p.lng < 0 ? "W" : "E"}`;
  const drop = p => { pins.forEach(x => x.remove()); pins = [from, spot].filter(Boolean).map(q => new ml.Marker({ color: q === from ? "#ffb95e" : "#35c27a" }).setLngLat(q).addTo(map)); };
  const bearing = (a, b) => { const r = Math.PI / 180, y = Math.sin((b.lng - a.lng) * r) * Math.cos(b.lat * r), x = Math.cos(a.lat * r) * Math.sin(b.lat * r) - Math.sin(a.lat * r) * Math.cos(b.lat * r) * Math.cos((b.lng - a.lng) * r); return (Math.atan2(y, x) / r + 360) % 360; };
  const show = p => {
    spot = p; $("spot").hidden = false; $("where").textContent = text(p);
    if (from) { const d = from.distanceTo(p), b = bearing(from, p); $("where").textContent += `. ${d < 1000 ? d.toFixed(0) + " m" : (d / 1000).toFixed(d < 1e5 ? 2 : 0) + " km"} in a straight line, direction ${b.toFixed(0)}° (${["N", "NE", "E", "SE", "S", "SW", "W", "NW"][Math.round(b / 45) % 8]})`; }
    drop();
  };
  map.on("click", e => show(e.lngLat.wrap()));
  $("copy").onclick = () => navigator.clipboard.writeText(`${spot.lat.toFixed(5)}, ${spot.lng.toFixed(5)}`).then(() => { $("copy").textContent = "Copied"; setTimeout(() => { $("copy").textContent = "Copy"; }, 1500); });
  $("measure").onclick = () => { from = spot; drop(); $("where").textContent = "Now click the second point."; };
  $("clear").onclick = () => { from = spot = null; drop(); $("spot").hidden = true; };

  // Search: towns above 15,000 people, or coordinates.
  let towns = null, at = 0; const fold = s => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const load = () => towns ||= fetch("lib/places.json").then(r => r.json()).then(j => j.places.map(p => ({ name: p[0], key: fold(p[0]) + "\n" + fold(p[1] || ""), lat: p[2], lng: p[3], land: j.countries[p[4]] })));
  const coords = t => { const m = t.match(/^\s*(-?\d+(?:\.\d+)?)°?\s*([NS])?\s*[,\s]\s*(-?\d+(?:\.\d+)?)°?\s*([EW])?\s*$/i); if (!m) return null; const lat = m[1] * (/s/i.test(m[2] || "") ? -1 : 1), lng = m[3] * (/w/i.test(m[4] || "") ? -1 : 1); return Math.abs(lat) <= 85 && Math.abs(lng) <= 180 ? { lat, lng, name: text({ lat, lng }), land: "Coordinates" } : null; };
  const go = p => { close(); $("q").value = p.name; const q = new ml.LngLat(p.lng, p.lat); map.jumpTo({ center: q, zoom: inside(q) ? 12 : Math.min(low + 1, 9) }); show(q); };
  const close = () => { $("hits").hidden = true; $("q").setAttribute("aria-expanded", "false"); };
  let hits = [];
  const mark = () => [...$("hits").children].forEach((l, i) => l.setAttribute("aria-selected", String(i === at)));
  $("q").onfocus = load;
  $("q").oninput = async () => {
    const t = $("q").value.trim(), c = coords(t); if (t.length < 2) return close();
    const k = fold(t), all = c ? [] : await load(); if ($("q").value.trim() !== t) return;
    hits = c ? [c] : [...all.filter(p => p.key.startsWith(k) || p.key.includes("\n" + k)).slice(0, 8)]; at = 0;
    if (!c && hits.length < 8) hits.push(...all.filter(p => p.key.includes(" " + k) && !hits.includes(p)).slice(0, 8 - hits.length));
    $("hits").replaceChildren(...(hits.length ? hits.map(p => { const l = document.createElement("li"), s = document.createElement("small"); l.setAttribute("role", "option"); l.textContent = p.name; s.textContent = p.land; l.append(s); l.onmousedown = e => { e.preventDefault(); go(p); }; return l; }) : [Object.assign(document.createElement("li"), { className: "none", textContent: "No town found. Small places are on the map but not in this search." })]));
    mark(); $("hits").hidden = false; $("q").setAttribute("aria-expanded", "true");
  };
  $("q").onkeydown = e => { if ($("hits").hidden || !hits.length) return; if (e.key === "ArrowDown" || e.key === "ArrowUp") { at = (at + (e.key === "ArrowDown" ? 1 : hits.length - 1)) % hits.length; mark(); e.preventDefault(); } else if (e.key === "Escape") close(); };
  $("search").onsubmit = e => { e.preventDefault(); if (hits[at] && !$("hits").hidden) go(hits[at]); };
  $("q").onblur = close;
}
