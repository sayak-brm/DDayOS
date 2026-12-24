"use strict";
/** Finds towns above 15,000 people, or coordinates. Used by the map's search and by the chat. */
globalThis.places = (() => {
  let towns = null; const fold = s => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const text = p => `${Math.abs(p.lat).toFixed(5)}° ${p.lat < 0 ? "S" : "N"}, ${Math.abs(p.lng).toFixed(5)}° ${p.lng < 0 ? "W" : "E"}`;
  const load = () => towns ||= fetch("lib/places.json").then(r => r.json()).then(j => j.places.map(p => ({ name: p[0], key: fold(p[0]) + "\n" + fold(p[1] || ""), lat: p[2], lng: p[3], land: j.countries[p[4]] })));
  const coords = t => { const m = t.match(/^\s*(-?\d+(?:\.\d+)?)°?\s*([NS])?\s*[,\s]\s*(-?\d+(?:\.\d+)?)°?\s*([EW])?\s*$/i); if (!m) return null; const lat = m[1] * (/s/i.test(m[2] || "") ? -1 : 1), lng = m[3] * (/w/i.test(m[4] || "") ? -1 : 1); return Math.abs(lat) <= 85 && Math.abs(lng) <= 180 ? { lat, lng, name: text({ lat, lng }), land: "Coordinates" } : null; };
  /** Up to eight matches, the best first. */
  async function find(t) {
    const c = coords(t); if (c) return [c];
    const k = fold(t.trim()), all = await load(), hits = all.filter(p => p.key.startsWith(k) || p.key.includes("\n" + k)).slice(0, 8);
    if (hits.length < 8) hits.push(...all.filter(p => p.key.includes(" " + k) && !hits.includes(p)).slice(0, 8 - hits.length));
    return hits;
  }
  /** The one place meant by "Jaipur" or "Paris, France", or nothing. */
  async function one(t) {
    const c = coords(t); if (c) return c;
    const [name, ...rest] = t.split(","), land = fold(rest.join(",").trim()), k = fold(name.trim()); if (k.length < 2) return null;
    const hits = (await load()).filter(p => p.key.split("\n").includes(k)); // the list starts with the largest towns
    return (land && hits.find(p => fold(p.land).startsWith(land))) || hits[0] || (await find(name))[0] || null;
  }
  return { load, find, one, text };
})();
