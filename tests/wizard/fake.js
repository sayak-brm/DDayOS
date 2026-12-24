// Stands in for the Rust side of the wizard. `RELEASE` and `F` (what to answer) come from ui.py.
(() => {
  const heard = {}, log = [], later = f => setTimeout(f, 20);
  // `F.on`: another content for a stick with this serial number. Damaged files are given back as the core does it, from the report of a check.
  const program = f => !f.startsWith("docs/"), look = a => ({ ...structuredClone((F.on || {})[a.stick.serial] || F.found), damaged: a.checked?.damaged || [], changed: F.changed || [], lost: (a.checked?.missing || []).filter(program) });
  const plan = (found, wanted) => {
    const stem = id => id.replace(/[_-]\d{4}-\d{2}[a-z]?$/, ""), changes = [], add = (kind, id, title, from, to, download, delete_first = false) => changes.push({ kind, id, title, from, to, download, needs: download, delete_first, ...(id === "programs" && found.damaged.some(program) ? { damaged: found.damaged.filter(program) } : {}) });
    for (const id of wanted) { const i = RELEASE.items.find(x => x.id === id), h = found.items.find(x => stem(x.id) === stem(id)); if (!i) add("keep", id, h.title, h.version, "", 0); else if (!h || !h.size) add("add", id, i.title, "", i.version, i.size); else if (h.id === id) add("keep", id, i.title, h.version, i.version, 0); else add("replace", id, i.title, h.version, i.version, i.size, i.size > F.tight); }
    for (const h of found.items) if (!wanted.some(id => stem(id) === stem(h.id))) add("remove", h.id, h.title, h.version, "", 0);
    if (found.version !== RELEASE.version) { add("boot", "boot", "The system that starts from the stick", found.version, RELEASE.version, 9e8); add("programs", "programs", "Programs, pages and emergency cards", found.version, RELEASE.version, 1e8); }
    else { add("keep", "boot", "The system that starts from the stick", found.version, RELEASE.version, 0); add([...found.damaged, ...found.lost].some(program) ? "programs" : "keep", "programs", "Programs, pages and emergency cards", found.version, RELEASE.version, 0); }
    const download = changes.reduce((a, c) => a + c.download, 0); return { changes, download, room_after: found.free - 1e8, problem: F.problem || "" };
  };
  const answers = {
    about: () => ({ version: "0.1.0", test_key: !!F.test_key, image: false, system: "windows" }), load: () => { if (F.load_error && !fake.online) throw F.load_error; return RELEASE; }, sticks: () => F.sticks,
    room: a => Math.max(0, a.size - (a.bootMib + a.savedMib) * 1048576 - 3e7), look: a => { if (F.look_error) throw F.look_error; return look(a); }, plan_update: a => plan(a.found, a.wanted), stop: () => later(() => fake.emit("failed", { message: "Stopped.", stopped: true })),
    save_selection: a => { fake.saved = JSON.stringify({ format: 1, kind: "DDayOS selection", release: RELEASE.version, selection: a.selection }); return "C:\\Users\\someone\\Downloads\\ddayos-selection.json"; },
  };
  for (const c of ["start", "start_update", "start_check"]) answers[c] = () => { if (F.start_error) throw F.start_error; };
  window.fake = { log, F, emit: (n, payload) => (heard[n] || []).forEach(f => f({ payload })), online: false };
  window.__TAURI__ = { core: { invoke: async (c, a) => { log.push([c, structuredClone(a ?? null)]); if (!answers[c]) throw `no command ${c}`; await 0; return answers[c](a); } }, event: { listen: async (n, f) => { (heard[n] ||= []).push(f); return () => {}; } } };
})();
