// Stands in for the Rust side of the wizard. `RELEASE` and `F` (what to answer) come from ui.py.
(() => {
  const heard = {}, log = [], later = f => setTimeout(f, 20);
  const gone = { ...F.found };
  const plan = (found, wanted) => {
    const stem = id => id.replace(/[_-]\d{4}-\d{2}[a-z]?$/, ""), changes = [], add = (kind, id, title, from, to, download, delete_first = false) => changes.push({ kind, id, title, from, to, download, needs: download, delete_first });
    for (const id of wanted.items) { const i = RELEASE.items.find(x => x.id === id), h = found.items.find(x => stem(x.id) === stem(id)); if (!i) add("keep", id, h.title, h.version, "", 0); else if (!h) add("add", id, i.title, "", i.version, i.size); else if (h.id === id) add("keep", id, i.title, h.version, i.version, 0); else add("replace", id, i.title, h.version, i.version, i.size, i.size > F.tight); }
    for (const h of found.items) if (!wanted.items.some(id => stem(id) === stem(h.id))) add("remove", h.id, h.title, h.version, "", 0);
    for (const r of wanted.regions) { const n = r.includes("=") ? r.split("=")[0] : RELEASE.regions[r].name; add(found.maps.some(m => m.title === n) ? "keep" : "add", r, "Map: " + n, "", "", found.maps.some(m => m.title === n) ? 0 : 5e8); }
    if (found.version !== RELEASE.version) { add("boot", "boot", "The DDayOS system", found.version, RELEASE.version, 9e8); add("programs", "programs", "Programs and pages", found.version, RELEASE.version, 1e8); }
    const download = changes.reduce((a, c) => a + c.download, 0); return { changes, download, room_after: found.free - 1e8, problem: F.problem || "" };
  };
  const answers = {
    about: () => ({ version: "0.1.0", test_key: !!F.test_key, image: false, system: "windows" }), load: () => { if (F.load_error && !fake.online) throw F.load_error; return RELEASE; }, sticks: () => F.sticks,
    room: a => Math.max(0, a.size - (a.bootMib + a.savedMib) * 1048576 - 3e7), look: () => { if (F.look_error) throw F.look_error; return structuredClone(gone); }, plan_update: a => plan(a.found, a.wanted), stop: () => later(() => fake.emit("failed", { message: "Stopped.", stopped: true })),
    save_selection: a => { fake.saved = JSON.stringify({ format: 1, kind: "DDayOS selection", release: RELEASE.version, selection: a.selection }); return "C:\\Users\\someone\\Downloads\\ddayos-selection.json"; },
  };
  for (const c of ["start", "start_update", "start_check"]) answers[c] = () => { if (F.start_error) throw F.start_error; };
  window.fake = { log, F, emit: (n, payload) => (heard[n] || []).forEach(f => f({ payload })), online: false };
  window.__TAURI__ = { core: { invoke: async (c, a) => { log.push([c, structuredClone(a ?? null)]); if (!answers[c]) throw `no command ${c}`; await 0; return answers[c](a); } }, event: { listen: async (n, f) => { (heard[n] ||= []).push(f); return () => {}; } } };
})();
