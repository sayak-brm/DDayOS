use super::*;
use crate::check;
use crate::fetch::{Base, Net};
use crate::release::{Blob, Limine, Part};
use crate::target::{FileTarget, Window};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};

const GB: u64 = 1_000_000_000;
fn it(id: &str, version: &str, size: u64, dest: &str) -> Item { Item { id: id.into(), title: format!("The {}", family(id)), group: "g".into(), size, sha256: "0".repeat(64), url: "http://127.0.0.1:1/x".into(), dest: dest.into(), licence: "l".into(), version: version.into(), private: false, optional: false } }
fn rel(version: &str, items: Vec<Item>) -> Release { let b = |n, raw| Blob { parts: vec![Part { name: "p".into(), size: n, sha256: String::new() }], raw_size: raw, raw_sha256: String::new() };
    Release { format: 1, serial: 1, made: "2027-01-15".into(), key: Default::default(), notes: vec![], version: version.into(), boot: b(2 * GB, 2 * GB), boot_mib: 2560, bootmenu_at: 0, limine: Limine { mbr: String::new(), stage2: "limine-stage2.bin".into(), stage2_at: 34 * 512 }, pack: b(GB / 10, GB / 5), groups: vec![], items, presets: vec![], regions: BTreeMap::new(), maps: String::new(), world_mb: 0 } }
fn have(id: &str, version: &str, size: u64) -> Have { Have { id: id.into(), title: id.into(), version: version.into(), size, dest: format!("models/{id}") } }
fn found(version: &str, free: u64, items: Vec<Have>) -> Found { Found { version: version.into(), free, items, ..Default::default() } }
fn ids(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }
fn kinds(p: &UpdatePlan) -> Vec<(&str, &str)> { p.changes.iter().map(|c| (c.kind.as_str(), c.id.as_str())).collect() }

// ---- planning
#[test]
fn names_and_versions() {
    for (a, b) in [("wikipedia_en_top_nopic_2026-12", "wikipedia_en_top_nopic"), ("nhs.uk_en_medicines_2026-09b", "nhs.uk_en_medicines"), ("qwen3.5-4b", "qwen3.5-4b"), ("x_20ab-12", "x_20ab-12"), ("_2026-12", "_2026-12"), ("é2026-12", "é2026-12"), ("", "")] { assert_eq!(family(a), b); }
    for (a, b, o) in [("0.2.0", "0.10.0", Some(Ordering::Less)), ("v1.0", "1.0.0", Some(Ordering::Equal)), ("1.0.0-rc1", "1.0.0", Some(Ordering::Equal)), ("", "1", None), ("test", "1", None), ("99999999999999999999999", "1", None)] { assert_eq!(order(a, b), o, "{a} {b}"); }
}
#[test]
fn every_kind_of_change() {
    let r = rel("0.2.0", vec![it("a_2026-12", "2026-12", 2 * GB, "docs/zim/a.zim"), it("m", "2", GB, "models/m.gguf"), it("n", "1", GB, "docs/zim/n.zim"), it("same", "1", GB, "docs/zim/s.zim")]);
    let f = found("0.1.0", 10 * GB, vec![have("a_2026-06", "2026-06", GB), have("m", "1", GB), have("same", "1", GB), have("lost", "1", GB), have("old", "1", GB)]);
    let p = plan(&f, &r, &ids(&["a_2026-06", "m", "same", "n", "old"])).unwrap(); // the id of an old edition is enough
    assert_eq!(kinds(&p), [("remove", "lost"), ("programs", "programs"), ("replace", "m"), ("replace", "a_2026-12"), ("add", "n"), ("keep", "same"), ("keep", "old"), ("boot", "boot")]);
    assert_eq!((p.problem.as_str(), p.download, p.room_after), ("", 4 * GB + GB / 10 + 2 * GB, 9 * GB as i64)); assert!(p.changes.iter().all(|c| !c.delete_first));
    assert_eq!((p.changes[3].from.as_str(), p.changes[3].to.as_str(), p.changes[6].to.as_str()), ("2026-06", "2026-12", ""));
    // new id and old id together, or twice, are one
    assert_eq!(plan(&f, &r, &ids(&["a_2026-06", "a_2026-12", "a_2026-12", "m", "same", "old"])).unwrap().changes.iter().filter(|c| c.id == "a_2026-12").count(), 1);
    assert!(plan(&f, &r, &ids(&["nothing"])).unwrap_err().contains("no nothing"));
    let p = plan(&found("0.2.0", GB, vec![have("same", "1", GB)]), &r, &ids(&["same"])).unwrap(); assert_eq!(kinds(&p), [("keep", "same"), ("keep", "programs"), ("keep", "boot")]); assert_eq!((p.download, p.room_after), (0, GB as i64));
    // listed, but the file is gone: it comes again
    assert_eq!(kinds(&plan(&found("0.2.0", 3 * GB, vec![have("same", "1", 0)]), &r, &ids(&["same"])).unwrap())[0], ("add", "same"));
    // an unknown version is brought to a known one
    let p = plan(&found("", 3 * GB, vec![]), &r, &[]).unwrap(); assert_eq!(kinds(&p), [("programs", "programs"), ("boot", "boot")]); assert_eq!(p.changes[0].from, "");
}
#[test]
fn start_pages_change_with_their_documents() {
    let r = rel("1", vec![it("pdf", "1", 1000, "docs/html/a.pdf"), it("zim", "1", 1000, "docs/zim/a.zim")]); let have1 = |v: &[&str]| found("1", GB, v.iter().map(|i| have(i, "1", 1000)).collect());
    assert_eq!(kinds(&plan(&have1(&["zim"]), &r, &ids(&["zim", "pdf"])).unwrap()), [("programs", "programs"), ("add", "pdf"), ("keep", "zim"), ("keep", "boot")]);
    assert_eq!(kinds(&plan(&have1(&["zim", "pdf"]), &r, &ids(&["zim"])).unwrap()), [("remove", "pdf"), ("programs", "programs"), ("keep", "zim"), ("keep", "boot")]);
    assert_eq!(kinds(&plan(&have1(&["pdf"]), &r, &ids(&["zim", "pdf"])).unwrap())[0], ("add", "zim"));
}
#[test]
fn little_room() {
    let r = rel("2", vec![it("big", "2", 11 * GB, "models/big.gguf"), it("small", "2", GB, "models/small.gguf"), it("new", "1", GB, "docs/zim/new.zim")]);
    let items = vec![have("big", "1", 11 * GB), have("small", "1", 2 * GB)];
    let p = plan(&found("1", 3 * GB, items.clone()), &r, &ids(&["big", "small"])).unwrap(); let c = |p: &UpdatePlan, id: &str| p.changes.iter().find(|c| c.id == id).unwrap().clone();
    assert_eq!((p.problem.as_str(), c(&p, "small").delete_first, c(&p, "big").delete_first, c(&p, "big").needs, c(&p, "programs").delete_first), ("", false, true, 0, false)); // what frees room comes first
    assert!(kinds(&p).iter().position(|k| k.1 == "small") < kinds(&p).iter().position(|k| k.1 == "big"));
    let p = plan(&found("1", GB / 100, items.clone()), &r, &ids(&["big", "small"])).unwrap(); assert!(p.problem.is_empty() && c(&p, "programs").delete_first && c(&p, "small").delete_first);
    let p = plan(&found("1", GB / 100, vec![have("small", "2", GB)]), &r, &ids(&["small", "new"])).unwrap(); assert!(p.problem.contains("1.1 GB too little"), "{}", p.problem); assert!(p.room_after < 0);
    let p = plan(&found("1", GB / 100, vec![have("small", "2", GB)]), &r, &ids(&["new"])).unwrap(); assert!(!p.problem.is_empty()); // the same size, but the margin is missing
    assert!(plan(&found("1", GB / 5, vec![have("small", "2", GB)]), &r, &ids(&["new"])).unwrap().problem.is_empty()); // taking off makes room
    assert!(plan(&found("1", 0, vec![have("small", "2", GB)]), &r, &ids(&["small"])).unwrap().problem.is_empty()); // a full stick that grows by nothing
}
#[test]
fn a_newer_stick_is_left_alone() { let p = plan(&found("0.10.0", GB, vec![have("x", "1", 5)]), &rel("0.9.0", vec![]), &[]).unwrap(); assert!(p.problem.contains("newer") && p.changes.is_empty() && p.download == 0); }

// ---- a stick in a folder, a release, and a server for the documents
enum Answer { Good(Vec<u8>), Gone, /** drops the connection in the middle, then works */ Shaky(Vec<u8>, AtomicUsize) }
struct Lab { dir: PathBuf, stick: PathBuf, disk: PathBuf, net: Net, url: String, files: Arc<Mutex<HashMap<String, Answer>>>, asked: Arc<Mutex<Vec<String>>>, outside: String, rel: Release }
const SIZE: u64 = 100 * MIB;
fn sha(b: &[u8]) -> String { hex(&Sha256::digest(b)) }
fn data(seed: u8, n: usize) -> Vec<u8> {
    static MADE: Mutex<BTreeMap<(u8, usize), Arc<Vec<u8>>>> = Mutex::new(BTreeMap::new()); // slow without optimisation, and always the same
    if let Some(d) = MADE.lock().unwrap().get(&(seed, n)) { return d.to_vec() }
    let d: Vec<u8> = (0..n).map(|i| (i.wrapping_mul(31) >> 3) as u8 ^ (i >> 11) as u8 ^ seed).collect(); MADE.lock().unwrap().insert((seed, n), Arc::new(d.clone())); d
}
fn boot_image(seed: u8) -> Vec<u8> { let mut b = data(seed, 9 * MIB as usize); b[5 * MIB as usize + 1024..][..512].copy_from_slice(&setting("grub")); b }
type Files<'a> = &'a [(&'a str, &'a [u8])];
impl Lab {
    fn new() -> Lab {
        let dir = std::env::temp_dir().join(format!("ddwiz-{}", hex(&crate::random::<6>()))); let stick = dir.join("stick"); fs::create_dir_all(&stick).unwrap();
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let url = format!("http://{}", l.local_addr().unwrap()); let files: Arc<Mutex<HashMap<String, Answer>>> = Default::default(); let asked: Arc<Mutex<Vec<String>>> = Default::default(); let (f, q) = (files.clone(), asked.clone());
        std::thread::spawn(move || for s in l.incoming().flatten() { let (f, q) = (f.clone(), q.clone()); std::thread::spawn(move || { let mut s = s; let mut b = [0u8; 4096]; let k = s.read(&mut b).unwrap_or(0); let t = String::from_utf8_lossy(&b[..k]).into_owned(); let name = t.split(' ').nth(1).unwrap_or("").trim_start_matches('/').to_string(); q.lock().unwrap().push(name.clone());
            let r = t.to_lowercase().split("range: bytes=").nth(1).and_then(|r| r.split(['\r', '\n']).next()?.split_once('-').map(|(a, z)| (a.parse::<usize>().unwrap(), z.parse::<usize>().unwrap())));
            let part = |d: &[u8]| { let (a, z) = r.unwrap_or((0, d.len() - 1)); let d = &d[a..=z.min(d.len() - 1)]; [format!("HTTP/1.1 {} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if r.is_some() { 206 } else { 200 }, d.len()).into_bytes(), d.to_vec()].concat() };
            let a = match f.lock().unwrap().get(&name) { Some(Answer::Good(d)) => part(d), Some(Answer::Shaky(d, n)) => { let mut p = part(d); if n.fetch_add(1, SeqCst) == 0 { p.truncate(p.len() / 2) } p } _ => b"HTTP/1.1 404 x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec() };
            let _ = s.write_all(&a); }); });
        // the whole drive as a file, with something in every place, and a real partition table
        let disk = dir.join("disk.img"); let t = FileTarget::open(&disk, SIZE).unwrap(); for i in 0..SIZE / MIB { t.write(i * MIB, &[(i % 200) as u8 + 1; 4096]).unwrap(); t.write((i + 1) * MIB - 512, &[(i % 200) as u8 + 1; 512]).unwrap(); }
        let p = gpt::divide(SIZE, 12 * MIB, 8 * MIB).unwrap(); let (a, z) = gpt::build(SIZE, &p, [[3; 16]; 5], &[9; 440]); t.write(SIZE - z.len() as u64, &z).unwrap(); t.write(0, &a).unwrap();
        let mut lab = Lab { dir, stick, disk, net: Net::new(), url, files, asked, outside: String::new(), rel: rel("0", vec![]) }; lab.outside = lab.around(); lab
    }
    /// A checksum of everything on the drive but the boot partition.
    fn around(&self) -> String { let b = fs::read(&self.disk).unwrap(); let p = gpt::divide(SIZE, 12 * MIB, 8 * MIB).unwrap(); sha(&[&b[..p.boot.0 as usize], &b[(p.boot.0 + p.boot.1) as usize..]].concat()) }
    fn item(&self, id: &str, version: &str, dest: &str, b: &[u8]) -> Item { let name = format!("{id}-{version}"); self.files.lock().unwrap().insert(name.clone(), Answer::Good(b.to_vec())); Item { url: format!("{}/{name}", self.url), sha256: sha(b), ..it(id, version, b.len() as u64, dest) } }
    fn release(&mut self, version: &str, programs: Files, items: Vec<Item>, boot: &[u8]) {
        let mut t = tar::Builder::new(vec![]); for (n, b) in [("limine-stage2.bin", &b"stage two"[..])].iter().chain(programs) { let mut h = tar::Header::new_ustar(); h.set_size(b.len() as u64); h.set_mode(0o644); h.set_cksum(); h.as_mut_bytes()[..n.len()].copy_from_slice(n.as_bytes()); h.set_cksum(); t.append(&h, *b).unwrap(); }
        let blob = |name: &str, raw: &[u8]| { let z = zstd::encode_all(raw, 1).unwrap(); fs::write(self.dir.join(name), &z).unwrap(); Blob { parts: vec![Part { name: name.into(), size: z.len() as u64, sha256: sha(&z) }], raw_size: raw.len() as u64, raw_sha256: sha(raw) } };
        self.rel = Release { boot: blob("boot", boot), pack: blob("pack", &t.into_inner().unwrap()), boot_mib: 12, bootmenu_at: 5 * MIB + 1024, ..rel(version, items) };
    }
    /// Put the current release on the stick as the wizard would have done it.
    fn make(&self, programs: Files, menu: &str) {
        let r = &self.rel; let out: Vec<(String, Vec<u8>)> = programs.iter().map(|p| (p.0.to_string(), p.1.to_vec())).chain(r.items.iter().map(|i| { let f = self.files.lock().unwrap(); let Some(Answer::Good(b)) = f.get(&format!("{}-{}", i.id, i.version)) else { panic!() }; (i.dest.clone(), b.clone()) })).collect();
        for (n, b) in out.iter().map(|x| (x.0.as_str(), x.1.as_slice())).chain([("my-files/letter.txt", &b"dear"[..]), ("holiday/photo.jpg", b"photo"), ("docs/zim/mine.zim", b"my own")]) { let p = self.stick.join(n); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); }
        let m = json!({"built_from": format!("DDayOS release {}, with the wizard", r.version), "release": r.version, "made": "2026-01-01", "menu": menu, "boot": folder::boot_note(r), "items": r.items.iter().map(folder::item).collect::<Vec<_>>(), "maps": []}).to_string();
        fs::write(self.stick.join("manifest.json"), &m).unwrap(); fs::write(self.stick.join("SHA256SUMS"), out.iter().map(|x| format!("{}  {}\n", sha(&x.1), x.0)).chain([format!("{}  manifest.json\n", sha(m.as_bytes()))]).collect::<String>()).unwrap();
        let t = self.part(); let mut b = vec![]; unpack(vec![self.dir.join("boot")]).unwrap().read_to_end(&mut b).unwrap(); b[r.bootmenu_at as usize..][..512].copy_from_slice(&setting(menu)); t.write(0, &b).unwrap();
    }
    fn part(&self) -> Window<FileTarget> { let t = FileTarget::open(&self.disk, SIZE).unwrap(); let (a, n) = gpt::boot_part(&t).unwrap(); Window::new(t, a, n).unwrap() }
    fn open(&self) -> Res<Option<Boot>> { Ok(Some(Boot { t: Box::new(self.part()), limine: gpt::limine_on(&FileTarget::open(&self.disk, SIZE).unwrap()).unwrap() })) }
    fn go(&self, p: &UpdatePlan, stop_at: usize) -> (Res<()>, Vec<Progress>) { self.go_with(p, stop_at, &|| self.open()) }
    /// `stop_at`: stop when this many reports have come.
    fn go_with(&self, p: &UpdatePlan, stop_at: usize, open: &dyn Fn() -> Res<Option<Boot>>) -> (Res<()>, Vec<Progress>) {
        let (stop, seen) = (AtomicBool::new(false), Mutex::new(vec![])); let base = Base::Dir(self.dir.clone());
        let tell = |p: Progress| { let mut s = seen.lock().unwrap(); assert!(p.done <= p.total, "{p:?}"); s.push(p); if s.len() == stop_at { stop.store(true, SeqCst) } };
        let r = run_on(&Job { net: &self.net, base: &base, release: &self.rel, cache: self.dir.clone(), journal: self.dir.join("j"), stop: &stop, tell: &tell }, p, &self.stick, open); (r, seen.into_inner().unwrap())
    }
    /// `go`, with something that happens on the stick or the PC while it runs.
    fn go_while(&self, p: &UpdatePlan, open: &dyn Fn() -> Res<Option<Boot>>, happens: &(dyn Fn(&Progress) + Sync)) -> (Res<()>, Vec<Progress>) {
        let (stop, seen) = (AtomicBool::new(false), Mutex::new(vec![])); let base = Base::Dir(self.dir.clone());
        let tell = |p: Progress| { happens(&p); seen.lock().unwrap().push(p) };
        let r = run_on(&Job { net: &self.net, base: &base, release: &self.rel, cache: self.dir.clone(), journal: self.dir.join("j"), stop: &stop, tell: &tell }, p, &self.stick, open); (r, seen.into_inner().unwrap())
    }
    fn plan(&self, wanted: &[&str]) -> UpdatePlan { plan(&look(&self.stick).unwrap(), &self.rel, &ids(wanted)).unwrap() }
    /// A new plan, going on with an update that was begun.
    fn go_on(&self, wanted: &[&str]) -> UpdatePlan { let b = begun(&self.stick); plan(&look(&self.stick).unwrap(), &self.rel, &if b.is_empty() { ids(wanted) } else { b }).unwrap() }
    /// A plan that repairs what a check has found.
    fn repair(&self, r: &check::Report, wanted: &[&str]) -> UpdatePlan { plan(&look_on(&self.stick, &Default::default(), Some(r)).unwrap(), &self.rel, &ids(wanted)).unwrap() }
    fn check(&self) -> check::Report { check::run(&self.stick, &AtomicBool::new(false), &|_| {}).unwrap() }
    fn boot_state(&self) -> String { check::boot(&self.stick, &self.part(), Some(&self.rel), &AtomicBool::new(false), &|_| {}).unwrap() }
    /// The person's files, and everything outside the boot partition.
    fn untouched(&self) { for (n, b) in [("my-files/letter.txt", "dear"), ("holiday/photo.jpg", "photo"), ("docs/zim/mine.zim", "my own")] { assert_eq!(fs::read_to_string(self.stick.join(n)).unwrap(), b); } assert_eq!(self.around(), self.outside); }
    fn finished(&self, version: &str) { self.untouched(); let c = self.check(); assert_eq!((c.missing, c.damaged), (vec![], vec![])); assert!(c.unlisted == ["docs/zim/mine.zim", "holiday/"] || c.unlisted == ["docs/zim/", "holiday/"], "{:?}", c.unlisted); assert_eq!(self.boot_state(), "good"); assert!(!self.stick.join(folder::STAGE).exists()); assert_eq!(look(&self.stick).unwrap().version, version); assert!(begun(&self.stick).is_empty()); }
    fn read(&self, n: &str) -> Option<Vec<u8>> { fs::read(self.stick.join(n)).ok() }
    /// All files with their content.
    fn tree(&self) -> BTreeMap<String, String> { fn go(d: &Path, at: &Path, o: &mut BTreeMap<String, String>) { for e in fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { go(&p, at, o) } else { o.insert(p.strip_prefix(at).unwrap().display().to_string().replace('\\', "/"), sha(&fs::read(p).unwrap())); } } } let mut o = BTreeMap::new(); go(&self.stick, &self.stick, &mut o); o }
}
impl Drop for Lab { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }
fn notes(p: &[Progress]) -> Vec<&str> { p.iter().filter(|p| p.phase == "note").map(|p| p.what.as_str()).collect() }

const PAGE: &[u8] = b"<a>\n<a href=\"docs/html/one.pdf\">\n<a href=\"docs/html/two.pdf\">\n</a>\n";
const OLD: Files = &[("START-HERE.html", b"<a>\n<a href=\"docs/html/one.pdf\">\n</a>\n"), ("apps/win-x64/ddayos.exe", b"old program"), ("apps/shared/same.txt", b"same"), ("apps/old/gone.txt", b"gone")];
const NEW: Files = &[("START-HERE.html", PAGE), ("apps/win-x64/ddayos.exe", b"the new program"), ("apps/shared/same.txt", b"same"), ("apps/new/deep/x.txt", b"x"), ("empty.txt", b"")];
/// A stick with 0.1.0, and 0.2.0 to update to.
fn lab(menu: &str) -> Lab {
    let mut l = Lab::new();
    let items = vec![l.item("wiki_2026-06", "2026-06", "docs/zim/wiki_2026-06.zim", &data(1, 300_000)), l.item("model", "1", "models/model.gguf", &data(2, 200_000)), l.item("one", "1", "docs/html/one.pdf", b"one"), l.item("bye", "1", "docs/zim/bye.zim", b"bye")];
    l.release("0.1.0", OLD, items, &boot_image(1)); l.make(OLD, menu); l.finished("0.1.0");
    let items = vec![l.item("wiki_2026-12", "2026-12", "docs/zim/wiki_2026-12.zim", &data(3, 9 << 20)), l.item("model", "2", "models/model.gguf", &data(4, 250_000)), l.item("one", "1", "docs/html/one.pdf", b"one"), l.item("two", "1", "docs/html/two.pdf", b"two"), l.item("far", "1", "docs/zim/far/away.zim", b"far")];
    l.release("0.2.0", NEW, items, &boot_image(5)); l
}
const WANT: &[&str] = &["wiki_2026-06", "model", "one", "far"];

#[test]
fn a_whole_update() {
    for menu in ["limine", "grub"] {
        let l = lab(menu); let p = l.plan(WANT); assert!(p.problem.is_empty());
        let (r, seen) = l.go(&p, 0); r.unwrap(); l.finished("0.2.0");
        for phase in ["base", "update", "boot", "verify", "done"] { assert!(seen.iter().any(|p| p.phase == phase), "{phase}"); }
        assert_eq!(notes(&seen).len(), usize::from(menu == "limine")); // the part of Limine outside is another one
        assert_eq!(l.read("START-HERE.html").unwrap(), b"<a>\n<a href=\"docs/html/one.pdf\">\n</a>\n"); // "two" was not wanted
        assert_eq!((l.read("models/model.gguf"), l.read("docs/zim/wiki_2026-12.zim"), l.read("docs/zim/far/away.zim"), l.read("empty.txt")), (Some(data(4, 250_000)), Some(data(3, 9 << 20)), Some(b"far".to_vec()), Some(vec![])));
        for gone in ["docs/zim/wiki_2026-06.zim", "docs/zim/bye.zim", "apps/old"] { assert!(!l.stick.join(gone).exists(), "{gone}"); }
        let mut want = boot_image(5); want[l.rel.bootmenu_at as usize..][..512].copy_from_slice(&setting(menu)); let mut got = vec![0; want.len()]; l.part().read(0, &mut got).unwrap(); assert!(got == want);
        let f = look(&l.stick).unwrap(); assert_eq!((f.menu.as_str(), f.made, f.items.len()), (menu, make::today(), 4)); let p = l.plan(WANT.iter().map(|w| if *w == "wiki_2026-06" { "wiki_2026-12" } else { w }).collect::<Vec<_>>().as_slice()); assert!(p.changes.iter().all(|c| c.kind == "keep"));
        let before = l.tree(); l.asked.lock().unwrap().clear(); l.go_with(&p, 0, &|| panic!("nothing to write")).0.unwrap(); assert!(l.tree() == before && l.asked.lock().unwrap().is_empty()); // nothing to do is nothing done
    }
}
#[test]
fn stopping_anywhere_and_going_on() {
    let files = |l: &Lab| { let mut t = l.tree(); for n in ["manifest.json", "SHA256SUMS"] { t.remove(n).unwrap(); } t }; // these hold the address of the test server
    let want = { let l = lab("limine"); l.go(&l.plan(WANT), 0).0.unwrap(); files(&l) };
    // every place is tried on its own, so several at once
    let (next, last, boots) = (AtomicUsize::new(1), AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let k = next.fetch_add(1, SeqCst); let l = lab("limine"); let p = l.plan(WANT); let (r, seen) = l.go(&p, k); l.untouched();
        if r.is_ok() { assert!(seen.len() <= k + 1); last.fetch_max(k, SeqCst); break } assert_eq!(r.unwrap_err(), STOPPED, "{k}");
        // whatever happened, the stick can be read, and only the boot partition may be unfinished
        let c = l.check(); assert_eq!((c.missing, c.damaged), (vec![], vec![]), "{k}"); if notes(&seen).iter().any(|n| n.contains("not finished")) { boots.fetch_add(1, SeqCst); assert!(l.boot_state().starts_with("damaged: ") && c.boot.starts_with("damaged: ")); let mut b = vec![0; 4096]; l.part().read(0, &mut b).unwrap(); assert!(b == [0; 4096]); }
        // with the same plan if nothing was changed yet, otherwise with a new one from what the stick remembers
        let p = if begun(&l.stick).is_empty() { p } else { assert!(l.go(&p, 0).0.unwrap_err().contains("changed since then")); l.go_on(WANT) };
        l.go(&p, 0).0.unwrap_or_else(|e| panic!("{k}: {e}")); l.finished("0.2.0"); assert!(files(&l) == want, "{k}");
    }); });
    assert!(last.load(SeqCst) > 12 && boots.load(SeqCst) > 0);
}
#[test]
fn the_power_fails() {
    // the new file is in its place, but the lists do not know it yet
    let l = lab("grub"); fs::write(l.stick.join("models/model.gguf"), data(4, 250_000)).unwrap(); fs::write(l.stick.join("docs/zim/wiki_2026-12.zim"), data(3, 9 << 20)).unwrap(); fs::write(l.stick.join("apps/win-x64/ddayos.exe"), b"the new program").unwrap();
    let (r, seen) = l.go(&l.plan(WANT), 0); r.unwrap(); assert!(notes(&seen).iter().all(|n| n.contains("wiki_2026-12.zim. From now on")), "{:?}", notes(&seen)); l.finished("0.2.0"); assert!(!l.asked.lock().unwrap().iter().any(|a| a.contains("2026-12") || a.contains("model")));
    // a part that was begun: a good one is used, one with garbage at its end is thrown away
    for good in [true, false] {
        let l = lab("grub"); let p = l.plan(WANT); let i = &l.rel.items[0]; let root = folder::root(&l.stick).unwrap(); folder::begin_stage(&root, &|_| true).unwrap(); let mut b = data(3, 9 << 20)[..5 << 20].to_vec(); if !good { b[4_000_000..].fill(0) } fs::write(folder::staged(&root, &i.dest, &i.sha256), b).unwrap();
        let old = folder::staged(&root, "docs/zim/other.zim", &"a".repeat(64)); fs::write(&old, "left").unwrap(); l.go(&p, 0).0.unwrap(); l.finished("0.2.0"); assert!(!old.exists());
    }
    // the last step was cut: everything is done, but only the first copy of the lists is whole
    let l = lab("grub"); l.go(&l.plan(WANT), 0).0.unwrap(); let root = folder::root(&l.stick).unwrap(); folder::begin_stage(&root, &|_| true).unwrap(); Lists::read(&root).unwrap().save(&root).unwrap(); fs::write(l.stick.join("manifest.json"), "{").unwrap(); l.go(&l.plan(WANT_NEW), 0).0.unwrap(); l.finished("0.2.0");
    // the lists name the new file already, the old one is still there
    let l = lab("grub"); let root = folder::root(&l.stick).unwrap(); folder::begin_stage(&root, &|_| true).unwrap(); let mut s = Lists::read(&root).unwrap(); s.put_item(&l.rel.items[0]); s.save(&root).unwrap(); l.go(&l.plan(WANT), 0).0.unwrap(); l.finished("0.2.0");
}
#[test]
fn downloads_that_go_wrong() {
    let l = lab("grub"); let p = l.plan(WANT); let before = l.tree(); let set = |a| { l.files.lock().unwrap().insert("wiki_2026-12-2026-12".into(), a); };
    let mut wrong = data(3, 9 << 20); wrong[8_000_000] ^= 1; set(Answer::Good(wrong)); let e = l.go(&p, 0).0.unwrap_err(); assert!(e.contains("checksum is wrong"), "{e}");
    let c = l.check(); assert_eq!((c.missing.len(), c.damaged.len()), (0, 0)); assert_eq!(l.tree()["docs/zim/wiki_2026-06.zim"], before["docs/zim/wiki_2026-06.zim"]); assert!(l.boot_state().starts_with("good") || l.boot_state().starts_with("not checked")); // the old one is there, the boot partition was not begun
    set(Answer::Gone); assert!(l.go(&l.go_on(WANT), 0).0.unwrap_err().contains("404")); l.untouched();
    set(Answer::Shaky(data(3, 9 << 20), AtomicUsize::new(0))); l.go(&l.go_on(WANT), 0).0.unwrap(); l.finished("0.2.0");
}
#[test]
fn a_full_stick() {
    let l = lab("grub"); folder::ROOM.set(Some(1 << 20)); let p = l.plan(&["wiki_2026-06", "model", "one"]); assert!(p.problem.contains("not enough room")); assert!(l.go(&p, 0).0.is_err());
    folder::ROOM.set(Some(66 << 20)); let p = l.plan(&["model", "one", "wiki_2026-06"]); assert!(p.problem.contains("not enough"), "{}", p.problem); // grows by 9 MB
    folder::ROOM.set(Some(74 << 20)); let p = l.plan(&["model", "one", "wiki_2026-06"]); let wiki = p.changes.iter().find(|c| c.id == "wiki_2026-12").unwrap(); assert!(p.problem.is_empty());
    if !wiki.delete_first { folder::ROOM.set(Some((73 << 20) - 200_000)); } let p = l.plan(&["model", "one", "wiki_2026-06"]); assert!(p.problem.is_empty() && p.changes.iter().any(|c| c.id == "wiki_2026-12" && c.delete_first), "{p:?}");
    // the old one is deleted only if the new one can be had
    l.files.lock().unwrap().insert("wiki_2026-12-2026-12".into(), Answer::Gone); let e = l.go(&p, 0).0.unwrap_err(); assert!(e.contains("was not deleted"), "{e}"); assert!(l.stick.join("docs/zim/wiki_2026-06.zim").exists());
    // stopped after deleting: it is missed and remembered
    l.files.lock().unwrap().insert("wiki_2026-12-2026-12".into(), Answer::Good(data(3, 9 << 20))); let mut k = 1; loop { let _ = l.go(&l.go_on(&["model", "one", "wiki_2026-06"]), k); if !l.stick.join("docs/zim/wiki_2026-06.zim").exists() { break } k += 1; }
    if !l.stick.join("docs/zim/wiki_2026-12.zim").exists() { assert_eq!(l.check().missing, ["docs/zim/wiki_2026-06.zim"]); let f = look(&l.stick).unwrap(); assert!(f.items.iter().any(|h| h.id == "wiki_2026-06" && h.size == 0)); assert!(begun(&l.stick).contains(&"wiki_2026-12".to_string())); }
    let p = plan(&look(&l.stick).unwrap(), &l.rel, &begun(&l.stick)).unwrap(); assert!(p.problem.is_empty(), "{}", p.problem); l.go(&p, 0).0.unwrap(); l.finished("0.2.0");
    // less room than agreed: the person did not say yes to deleting first
    let l = lab("grub"); folder::ROOM.set(None); let p = l.plan(WANT); let before = l.tree(); folder::ROOM.set(Some((73 << 20) - 200_000)); assert!(l.go(&p, 0).0.unwrap_err().contains("less room")); assert!(l.tree() == before);
    // programs one by one
    folder::ROOM.set(Some(1 << 20)); let p = l.plan(&["one"]); assert!(p.changes.iter().any(|c| c.id == "programs" && c.delete_first)); l.go(&p, 0).0.unwrap(); l.finished("0.2.0"); folder::ROOM.set(None);
}
#[test]
fn files_of_the_person_in_the_way() {
    let l = lab("grub"); let put = |n: &str, b: &str| { let p = l.stick.join(n); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); };
    put("docs/zim/far/away.zim", "mine"); put("apps/new/deep/x.txt", "mine too"); put("apps/shared/same.txt", "SAME"); put("apps/old/gone.txt", "changed"); put("docs/zim/bye.zim", "longer than before"); put("apps/win-x64/ddayos.exe", "changed exe");
    let (r, seen) = l.go(&l.plan(WANT), 0); r.unwrap(); l.untouched(); assert_eq!(notes(&seen).len(), 6, "{:?}", notes(&seen));
    for (n, b) in [("docs/zim/far/away.zim", "mine"), ("apps/new/deep/x.txt", "mine too"), ("apps/shared/same.txt", "SAME"), ("apps/old/gone.txt", "changed"), ("docs/zim/bye.zim", "longer than before"), ("apps/win-x64/ddayos.exe", "changed exe")] { assert_eq!(l.read(n).unwrap(), b.as_bytes(), "{n}"); }
    let c = l.check(); assert_eq!(c.damaged, ["apps/shared/same.txt", "apps/win-x64/ddayos.exe"]); for n in ["docs/zim/far/", "apps/new/", "apps/old/", "docs/zim/bye.zim"] { assert!(c.unlisted.contains(&n.to_string()), "{n} {:?}", c.unlisted); }
    // the advice in the note helps: delete it, and repair
    fs::remove_file(l.stick.join("apps/shared/same.txt")).unwrap(); fs::remove_file(l.stick.join("apps/win-x64/ddayos.exe")).unwrap(); let mut p = l.plan(&["wiki_2026-12", "model", "one"]); for c in &mut p.changes { if c.id == "programs" { c.kind = "programs".into() } } l.go(&p, 0).0.unwrap(); assert!(l.check().damaged.is_empty() && l.check().missing.is_empty()); assert_eq!(l.read("apps/win-x64/ddayos.exe").unwrap(), b"the new program");
}
#[cfg(unix)]
#[test]
fn links_on_the_stick_lead_nowhere() {
    let l = lab("grub"); let out = l.dir.join("outside"); fs::create_dir(&out).unwrap(); let p = l.plan(WANT);
    for n in ["wiki_2026-06.zim", "bye.zim"] { fs::copy(l.stick.join("docs/zim").join(n), out.join(n)).unwrap(); } fs::copy(l.stick.join("docs/zim/mine.zim"), out.join("mine.zim")).unwrap(); fs::remove_dir_all(l.stick.join("docs/zim")).unwrap(); std::os::unix::fs::symlink(&out, l.stick.join("docs/zim")).unwrap();
    fs::remove_file(l.stick.join("models/model.gguf")).unwrap(); fs::write(l.dir.join("secret"), "secret").unwrap(); std::os::unix::fs::symlink(l.dir.join("secret"), l.stick.join("models/model.gguf")).unwrap();
    assert!(l.go(&p, 0).0.is_err()); let (r, seen) = l.go(&l.plan(WANT), 0); r.unwrap(); assert!(notes(&seen).len() >= 3); assert_eq!(fs::read_dir(&out).unwrap().count(), 3); assert_eq!(fs::read(l.dir.join("secret")).unwrap(), b"secret"); l.untouched();
}
#[test]
fn a_stick_that_lies() {
    let l = lab("grub"); let (s, m) = (fs::read_to_string(l.stick.join("SHA256SUMS")).unwrap(), fs::read_to_string(l.stick.join("manifest.json")).unwrap()); let p = l.plan(WANT); let before = l.tree();
    for bad in ["../../x", "/x", "C:/x", "my-files/letter.txt", "MY-FILES/letter.txt", "a\\..\\x", "ddayos-update/x"] { fs::write(l.stick.join("SHA256SUMS"), format!("{s}{}  {bad}\n", sha(b"dear"))).unwrap(); assert!(look(&l.stick).is_err(), "{bad}"); assert!(l.go(&p, 0).0.is_err(), "{bad}"); }
    fs::write(l.stick.join("SHA256SUMS"), &s).unwrap(); for bad in ["", "{", "[]", "{\"items\": 1}", &m.replace("docs/zim/bye.zim", "../bye.zim")] { fs::write(l.stick.join("manifest.json"), bad).unwrap(); assert!(look(&l.stick).is_err()); assert!(l.go(&p, 0).0.is_err()); }
    fs::remove_file(l.stick.join("manifest.json")).unwrap(); assert!(look(&l.stick).is_err()); fs::write(l.stick.join("manifest.json"), &m).unwrap(); assert!(l.tree() == before);
    // foreign folder in the place of the staging folder
    fs::create_dir(l.stick.join(folder::STAGE)).unwrap(); fs::write(l.stick.join(folder::STAGE).join("thesis.doc"), "mine").unwrap(); assert!(l.go(&l.plan(WANT), 0).0.unwrap_err().contains("did not make")); assert_eq!(l.read("ddayos-update/thesis.doc").unwrap(), b"mine");
}
#[test]
fn an_old_plan_may_not_do_more() {
    let l = lab("grub"); let before = l.tree(); let p = l.plan(WANT); let without = |id: &str| UpdatePlan { changes: p.changes.iter().filter(|c| c.id != id).cloned().collect(), ..p.clone() };
    for id in ["bye", "wiki_2026-12", "model", "one"] { assert!(l.go(&without(id), 0).0.unwrap_err().contains("not the one this plan"), "{id}"); }
    let mut q = p.clone(); q.changes.iter_mut().find(|c| c.id == "model").unwrap().to = "3".into(); assert!(l.go(&q, 0).0.is_err()); assert!(l.go(&UpdatePlan { problem: "No.".into(), ..p.clone() }, 0).0.is_err()); assert!(l.tree() == before);
}
#[test]
fn an_optional_document_may_be_refused() {
    let mut l = lab("grub"); for i in [3, 4] { l.rel.items[i].optional = true; } for n in ["far-1", "two-1"] { l.files.lock().unwrap().insert(n.into(), Answer::Gone); }
    let (r, seen) = l.go(&l.plan(&["wiki_2026-06", "model", "one", "two", "far"]), 0); r.unwrap(); assert_eq!(notes(&seen).iter().filter(|n| n.contains("left out")).count(), 2); l.finished("0.2.0"); assert!(!String::from_utf8(l.read("START-HERE.html").unwrap()).unwrap().contains("two.pdf"));
}

// ---- the boot partition
/// Fails, or lies, from the n-th write on.
struct Bad { t: Window<FileTarget>, left: AtomicUsize, lies: bool }
impl Target for Bad {
    fn size(&self) -> u64 { self.t.size() }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { self.t.read(at, b) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { if self.left.load(SeqCst) == 0 { return if self.lies { Ok(()) } else { Err(io::Error::other("pulled out")) } } self.left.fetch_sub(1, SeqCst); self.t.write(at, b) }
    fn flush(&self) -> io::Result<()> { self.t.flush() }
    fn finish(&self) -> io::Result<()> { self.t.finish() }
}
#[test]
fn a_boot_partition_that_fails() {
    for (left, lies) in [(0, false), (1, false), (2, false), (3, false), (1, true), (3, true)] {
        let l = lab("limine"); let p = l.plan(WANT); let (r, _) = l.go_with(&p, 0, &|| Ok(Some(Boot { t: Box::new(Bad { t: l.part(), left: AtomicUsize::new(left), lies }), limine: String::new() })));
        let e = r.unwrap_err(); assert!(e.contains(if lies { "different data" } else { "no PC can start" }), "{e}"); l.untouched(); let c = l.check(); assert_eq!((c.missing.len(), c.damaged.len()), (0, 0)); assert!(c.boot.starts_with("damaged: "));
        assert_eq!(look(&l.stick).unwrap().version, ""); let p = plan(&look(&l.stick).unwrap(), &l.rel, &begun(&l.stick)).unwrap(); l.asked.lock().unwrap().clear(); l.go(&p, 0).0.unwrap(); assert!(l.asked.lock().unwrap().is_empty()); l.finished("0.2.0"); // the documents are not downloaded again
        let mut b = vec![0; 512]; l.part().read(l.rel.bootmenu_at, &mut b).unwrap(); assert!(b == setting("limine"));
    }
}
#[test]
fn without_permission_nothing_changes() {
    let l = lab("grub"); let p = l.plan(WANT); let before = l.tree(); assert_eq!(l.go_with(&p, 0, &|| Err("Permission was not given.".into())).0.unwrap_err(), "Permission was not given."); assert!(l.tree() == before);
    // a boot partition that is too small is noticed as early
    let mut l = l; l.rel.boot_mib = 13; assert!(l.go(&p, 0).0.unwrap_err().contains("too small")); assert!(l.tree() == before); l.untouched(); l.rel.boot_mib = 12;
    // no drive given, or not wanted: the files are updated, and the stick knows that something is left to do
    let (r, seen) = l.go_with(&p, 0, &|| Ok(None)); r.unwrap(); assert!(notes(&seen)[0].contains("older system")); assert_eq!(look(&l.stick).unwrap().version, "0.1.0"); assert_eq!(l.read("apps/win-x64/ddayos.exe").unwrap(), b"the new program");
    let mut q = l.plan(WANT_NEW); q.changes.iter_mut().find(|c| c.id == "boot").unwrap().kind = "keep".into(); let (r, seen) = l.go_with(&q, 0, &|| panic!("not asked for")); r.unwrap(); assert!(notes(&seen)[0].contains("older system"));
    let p = l.plan(WANT_NEW); assert_eq!(p.changes.iter().filter(|c| c.kind != "keep").count(), 2); l.go(&p, 0).0.unwrap(); l.finished("0.2.0");
}
const WANT_NEW: &[&str] = &["wiki_2026-12", "model", "one", "far"];
#[test]
fn repair() {
    let l = lab("limine"); l.go(&l.plan(WANT), 0).0.unwrap(); l.part().write(6 * MIB, &[0; 512]).unwrap(); assert!(l.boot_state().starts_with("damaged: "));
    let mut p = l.plan(WANT_NEW); for c in &mut p.changes { if c.id == "boot" { c.kind = "boot".into() } } l.go(&p, 0).0.unwrap(); l.finished("0.2.0");
}
#[test]
fn a_stick_from_an_older_wizard() {
    for (menu, twice) in [("limine", false), ("grub", false), ("limine", true)] {
        let l = lab(menu); let mut m: serde_json::Value = serde_json::from_slice(&l.read("manifest.json").unwrap()).unwrap(); for k in ["release", "menu", "boot", "made"] { m.as_object_mut().unwrap().remove(k); }
        let s = fs::read_to_string(l.stick.join("SHA256SUMS")).unwrap(); let old = sha(&l.read("manifest.json").unwrap()); let m = m.to_string(); fs::write(l.stick.join("manifest.json"), &m).unwrap(); fs::write(l.stick.join("SHA256SUMS"), s.replace(&old, &sha(m.as_bytes()))).unwrap();
        let f = look(&l.stick).unwrap(); assert_eq!((f.version.as_str(), f.menu.as_str(), f.made.as_str()), ("0.1.0", "", "")); assert!(l.boot_state().starts_with("not checked: "));
        if twice { l.part().write(10 * MIB, &setting("grub")).unwrap(); } // a second, different setting: not clear, so the default
        let (r, seen) = l.go(&l.plan(WANT), 0); r.unwrap(); l.finished("0.2.0"); assert_eq!(look(&l.stick).unwrap().menu, if twice { "grub" } else { menu }); assert_eq!(notes(&seen).iter().any(|n| n.contains("which boot menu")), twice);
    }
}
#[test]
fn the_window_can_send_a_plan_back() { let p = UpdatePlan { changes: vec![Change { kind: "add".into(), delete_first: true, ..Default::default() }], room_after: -5, ..Default::default() }; assert_eq!(serde_json::from_str::<UpdatePlan>(&serde_json::to_string(&p).unwrap()).unwrap(), p); }

// ---- numbers and keys of releases
#[test]
fn a_stick_never_goes_back() {
    let key = |notice, key: &str| release::Key { notice, key: key.into() };
    let on = |version: &str, serial, k: &release::Key| Found { signed: Signed { serial, key: k.clone() }, ..found(version, GB, vec![]) }; let with = |version: &str, serial, k: &release::Key| Release { serial, key: k.clone(), ..rel(version, vec![]) };
    let (one, two, other) = (key(0, "one"), key(1, "two"), key(0, "somebody else")); let problem = |f: &Found, r: &Release| plan(f, r, &[]).unwrap().problem;
    assert_eq!(problem(&on("0.5.0", 5, &one), &with("0.6.0", 6, &one)), ""); assert_eq!(problem(&on("0.5.0", 5, &one), &with("0.5.0", 5, &one)), "");
    assert!(problem(&on("0.5.0", 5, &one), &with("0.6.0", 4, &one)).contains("number 5, which is newer")); // the number decides, not the version
    assert!(problem(&on("", 5, &one), &with("0.4.0", 4, &one)).contains("newer")); // an update that did not finish: only a newer or the same release goes on
    assert_eq!(problem(&on("99.0", 999_999_999, &one), &with("0.6.0", 6, &two)), ""); // made from a thief's release, saved by the new key
    assert!(problem(&on("0.6.0", 6, &two), &with("99.0", 999_999_999, &one)).contains("newer signing key"));
    assert!(problem(&on("0.6.0", 6, &other), &with("0.5.0", 7, &one)).contains("newer")); assert_eq!(problem(&on("0.5.0", 7, &other), &with("0.6.0", 6, &one)), ""); // numbers under unrelated keys say nothing
    assert!(problem(&found("0.6.0", GB, vec![]), &with("0.5.0", 7, &one)).contains("newer")); // a stick that does not say
}
#[test]
fn the_stick_remembers_its_release() {
    let mut l = Lab::new(); let p: Files = &[("START-HERE.html", b"<html>"), ("apps/a", b"1")];
    l.release("0.1.0", p, vec![], &boot_image(1)); l.make(p, "grub"); assert_eq!(look(&l.stick).unwrap().signed, Signed::default());
    l.release("0.2.0", &[("START-HERE.html", b"<html>"), ("apps/a", b"2")], vec![], &boot_image(2)); l.rel.serial = 7; l.rel.key = release::Key { notice: 2, key: "k".into() };
    let f = look(&l.stick).unwrap(); l.go(&plan(&f, &l.rel, &[]).unwrap(), 0).0.unwrap(); assert_eq!(look(&l.stick).unwrap().signed, l.rel.signed());
    // nonsense on the stick counts as nothing
    for bad in [json!(null), json!(5), json!({"serial": -1, "notice": 0, "key": "k"}), json!({"serial": u64::MAX, "notice": 0, "key": "k"}), json!({"serial": 5, "notice": u64::MAX, "key": "k"})] { let mut s = Lists::read(&l.stick).unwrap(); s.manifest["signed"] = bad; assert_eq!(s.signed(), Signed::default()); }
}

// ---- found by the review of 24 December
fn put(l: &Lab, n: &str, b: &[u8]) { let p = l.stick.join(n); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); }
fn all_keep(p: &UpdatePlan) -> bool { p.changes.iter().all(|c| c.kind == "keep") }

/// The stick is pulled out, and another drive gets the same letter or folder.
#[test]
fn another_drive_in_the_same_place_is_not_written() {
    // before the first write, while a document is loaded, and while the boot partition is written
    for (phase, what) in [("base", ""), ("update", "The wiki"), ("boot", "")] { for twin in [false, true] {
        if cfg!(windows) && phase == "update" { continue } // Windows does not rename a folder while a file in it is open
        let l = lab("grub"); let mut p = l.plan(WANT); if phase != "boot" { p.changes.iter_mut().find(|c| c.id == "boot").unwrap().kind = "keep".into(); }
        let (done, other) = (AtomicBool::new(false), Mutex::new(BTreeMap::new()));
        let (r, _) = l.go_while(&p, &|| l.open(), &|p| if p.phase == phase && p.what.contains(what) && !done.swap(true, SeqCst) {
            // a drive with other things on it, or a second stick with the same content
            let pulled = l.dir.join("pulled"); fs::rename(&l.stick, &pulled).unwrap(); fs::create_dir(&l.stick).unwrap();
            if twin { fn copy(a: &Path, b: &Path) { fs::create_dir_all(b).unwrap(); for e in fs::read_dir(a).unwrap().flatten() { if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } } copy(&pulled, &l.stick); }
            else { put(&l, "manifest.json", b"my web project"); put(&l, "SHA256SUMS", b"my own sums"); }
            *other.lock().unwrap() = l.tree();
        });
        assert!(done.load(SeqCst)); assert!(l.tree() == *other.lock().unwrap(), "{phase} {twin}: {r:?}"); let e = r.unwrap_err(); assert!(e.contains("another drive"), "{phase} {twin}: {e}");
    } }
}
#[test]
fn lists_that_changed_during_the_download_stop_the_update() {
    let l = lab("grub"); let p = l.plan(WANT); let (done, after) = (AtomicBool::new(false), Mutex::new(BTreeMap::new()));
    let (r, _) = l.go_while(&p, &|| l.open(), &|p| if p.phase == "base" && !done.swap(true, SeqCst) { let s = fs::read_to_string(l.stick.join("SHA256SUMS")).unwrap(); put(&l, "SHA256SUMS", s.lines().skip(1).map(|l| format!("{l}\n")).collect::<String>().as_bytes()); *after.lock().unwrap() = l.tree(); });
    let e = r.unwrap_err(); assert!(e.contains("Nothing was changed"), "{e}"); assert!(l.tree() == *after.lock().unwrap());
}
/// Everything is up to date, an update seems begun, and the name of a temporary file leads to a file of the PC.
#[cfg(unix)]
#[test]
fn a_prepared_stick_writes_nothing_on_the_pc() {
    let l = lab("grub"); l.go(&l.plan(WANT), 0).0.unwrap(); let victim = l.dir.join("bashrc"); fs::write(&victim, "precious").unwrap();
    let d = l.stick.join(folder::STAGE); fs::create_dir(&d).unwrap(); let mut li = Lists::read(&l.stick).unwrap(); li.manifest["update"] = json!(["$(touch /tmp/owned)"]);
    let s: String = li.sums.values().map(|(n, h)| format!("{h}  {n}\n")).collect(); fs::write(d.join("lists.json"), json!({"sums": s, "manifest": li.manifest}).to_string()).unwrap();
    std::os::unix::fs::symlink(&victim, d.join("list.new")).unwrap(); let p = l.plan(WANT_NEW); assert!(all_keep(&p) && !begun(&l.stick).is_empty());
    let _ = l.go_with(&p, 0, &|| panic!("nothing to write")); assert_eq!(fs::read_to_string(&victim).unwrap(), "precious");
    // the same in the place of a part of a program or document
    for n in ["docs/zim/wiki_2026-12.zim", "apps/win-x64/ddayos.exe"] {
        let l = lab("grub"); let p = l.plan(WANT); fs::write(l.dir.join("bashrc"), "precious").unwrap(); let done = AtomicBool::new(false); let sum = if n.ends_with("exe") { sha(b"the new program") } else { l.rel.items[0].sha256.clone() };
        let _ = l.go_while(&p, &|| l.open(), &|p| if p.phase == "update" && !done.swap(true, SeqCst) { std::os::unix::fs::symlink(l.dir.join("bashrc"), folder::staged(&l.stick, n, &sum)).unwrap(); }); assert!(done.load(SeqCst)); assert_eq!(fs::read_to_string(l.dir.join("bashrc")).unwrap(), "precious", "{n}");
    }
}
/// The person puts a file in the place of a new one, or changes an old one, while the update is at work.
#[test]
fn files_that_come_or_change_during_the_update_stay() {
    let loading = |p: &Progress, l: &Lab| p.phase == "update" && p.what == "The wiki" && p.done > 5 << 20 && l.read("docs/zim/wiki_2026-06.zim").is_some();
    let l = lab("grub"); let n = "docs/zim/wiki_2026-12.zim"; let (r, seen) = l.go_while(&l.plan(WANT), &|| l.open(), &|p| if loading(p, &l) && l.read(n).is_none() { put(&l, n, b"mine"); });
    r.unwrap(); assert!(l.read(n).unwrap() == b"mine"); assert!(notes(&seen).iter().any(|t| t.contains(n)), "{:?}", notes(&seen)); assert!(l.read("docs/zim/wiki_2026-06.zim").is_some()); l.untouched(); assert_eq!(l.check().damaged, Vec::<String>::new());
    // a program, changed while the new ones are written beside the old
    let l = lab("grub"); let n = "apps/win-x64/ddayos.exe"; let new = folder::staged(&l.stick, n, &sha(b"the new program")); let (r, seen) = l.go_while(&l.plan(WANT), &|| l.open(), &|p| if p.phase == "update" && new.exists() { put(&l, n, b"my program"); });
    r.unwrap(); assert!(l.read(n).unwrap() == b"my program"); assert!(notes(&seen).iter().any(|t| t.contains(n))); l.untouched();
    // a model that keeps its name
    let mut l = lab("grub"); let n = "models/model.gguf"; let i = l.item("model", "2", n, &data(4, 9 << 20)); l.rel.items[1] = i; let (r, seen) = l.go_while(&l.plan(WANT), &|| l.open(), &|p| if p.phase == "update" && p.what == "The model" && p.done > 5 << 20 && l.read(n).unwrap().len() < 1 << 20 { put(&l, n, b"my model"); });
    r.unwrap(); assert!(l.read(n).unwrap() == b"my model"); assert!(notes(&seen).iter().any(|t| t.contains(n)));
}
/// A model of more than 64 MB, changed in place without changing its size.
#[test]
fn a_large_changed_file_stays() {
    let mut l = Lab::new(); let old = vec![1u8; 65 << 20]; let items = vec![l.item("model", "1", "models/model.gguf", &old), l.item("gone", "1", "models/gone.gguf", &old)]; l.release("0.1.0", OLD, items, &boot_image(1)); l.make(OLD, "grub");
    let items = vec![l.item("model", "2", "models/model.gguf", b"new")]; l.release("0.2.0", NEW, items, &boot_image(5)); let mut mine = old.clone(); mine[5000..5010].copy_from_slice(b"my changes"); for n in ["model", "gone"] { put(&l, &format!("models/{n}.gguf"), &mine); }
    let (r, seen) = l.go(&l.plan(&["model"]), 0); r.unwrap(); assert!(l.read("models/model.gguf").unwrap() == mine && l.read("models/gone.gguf").unwrap() == mine); assert_eq!(notes(&seen).iter().filter(|n| n.contains(".gguf")).count(), 2, "{:?}", notes(&seen));
    // unchanged, it is replaced, and the person sees why it takes a while
    put(&l, "models/model.gguf", &old); let (r, seen) = l.go(&l.plan(&["model"]), 0); r.unwrap(); assert_eq!(l.read("models/model.gguf").unwrap(), b"new"); assert!(seen.iter().any(|p| p.phase == "update" && p.what.contains("model.gguf") && p.what.contains('%')));
}
/// A file of the person with exactly the content of a new one belongs to DDayOS from then on. That is said.
#[test]
fn a_file_that_is_taken_over_is_named() {
    let l = lab("grub"); put(&l, "docs/zim/far/away.zim", b"far"); put(&l, "apps/new/deep/x.txt", b"x"); let (r, seen) = l.go(&l.plan(WANT), 0); r.unwrap(); l.finished("0.2.0");
    for n in ["docs/zim/far/away.zim", "apps/new/deep/x.txt"] { assert_eq!(notes(&seen).iter().filter(|t| t.contains(n) && t.contains("belongs to DDayOS")).count(), 1, "{:?}", notes(&seen)); }
    assert_eq!(notes(&l.go(&l.plan(WANT_NEW), 0).1).len(), 0); // once is enough
}
/// The release gives the place of an older document, which was to stay, to a new one.
#[test]
fn a_place_that_is_used_again() {
    let mut l = lab("grub"); let new = data(8, 1000); let i = l.item("model-new", "2", "models/model.gguf", &new); let mut items = l.rel.items.clone(); items.retain(|x| x.id != "model"); items.push(i); l.release("0.2.0", NEW, items, &boot_image(5));
    // the plan says that the old one goes, and names it
    let p = l.plan(&["wiki_2026-06", "model", "model-new", "one"]); let c = p.changes.iter().find(|c| c.id == "model-new").unwrap(); assert!(c.kind == "replace" && c.title.contains("The model”"), "{c:?}"); assert!(!p.changes.iter().any(|c| c.id == "model"));
    l.go(&p, 0).0.unwrap(); assert!(l.read("models/model.gguf").unwrap() == new); l.finished("0.2.0"); assert!(!look(&l.stick).unwrap().items.iter().any(|i| i.id == "model"));
    // without the new one it stays
    let mut l2 = lab("grub"); l2.rel.items.retain(|x| x.id != "model"); let i = l2.item("model-new", "2", "models/model.gguf", &new); l2.rel.items.push(i); let p = l2.plan(&["model"]); assert!(kinds(&p).contains(&("keep", "model"))); l2.go(&p, 0).0.unwrap(); assert!(l2.read("models/model.gguf").unwrap() == data(2, 200_000));
    // two new ones for one place
    let i = l2.item("other", "1", "MODELS/model.gguf", b"other"); l2.rel.items.push(i); let p = l2.plan(&["other", "model-new"]); assert!(p.problem.contains("one place"), "{}", p.problem); assert!(l2.go(&p, 0).0.is_err());
}
/// What the notes tell the person to do has to work.
#[test]
fn the_advice_in_the_notes_works() {
    // a changed program: delete it, and update again
    let l = lab("grub"); let n = "apps/win-x64/ddayos.exe"; put(&l, n, b"changed exe"); let (r, seen) = l.go(&l.plan(WANT), 0); r.unwrap(); assert!(notes(&seen).iter().any(|t| t.contains(n) && t.contains("delete it and start the update again")));
    assert!(all_keep(&l.plan(WANT_NEW))); fs::remove_file(l.stick.join(n)).unwrap(); let p = l.plan(WANT_NEW); assert_eq!(kinds(&p)[0].0, "programs"); assert!(p.changes[0].title.contains("1 file")); l.go(&p, 0).0.unwrap(); l.finished("0.2.0"); assert!(all_keep(&l.plan(WANT_NEW)));
    // files in the place of a new document and a new program: move them, and update again
    let l = lab("grub"); let taken = ["docs/zim/far/away.zim", "apps/new/deep/x.txt"]; for n in taken { put(&l, n, b"mine"); } let (r, seen) = l.go(&l.plan(WANT), 0); r.unwrap(); assert_eq!(notes(&seen).iter().filter(|t| t.contains("Move yours to my-files")).count(), 2);
    let on = || look(&l.stick).unwrap().items.iter().map(|i| i.id.clone()).collect::<Vec<_>>(); let again = || plan(&look(&l.stick).unwrap(), &l.rel, &on()).unwrap(); assert!(all_keep(&again()), "{:?}", again()); // still in the way: nothing can be done
    for n in taken { fs::rename(l.stick.join(n), l.stick.join("my-files").join(n.rsplit('/').next().unwrap())).unwrap(); } let p = again(); assert!(kinds(&p).contains(&("add", "far")) && kinds(&p).contains(&("programs", "programs")), "{:?}", kinds(&p));
    l.go(&p, 0).0.unwrap(); l.finished("0.2.0"); for n in taken { assert!(l.read(n).is_some_and(|b| b != b"mine")); } assert!(all_keep(&again())); assert_eq!(l.read("my-files/away.zim").unwrap(), b"mine");
    // or the person does not want it any more
    let l = lab("grub"); put(&l, taken[0], b"mine"); l.go(&l.plan(WANT), 0).0.unwrap(); fs::remove_file(l.stick.join(taken[0])).unwrap(); let p = l.plan(&["wiki_2026-12", "model", "one"]); l.go(&p, 0).0.unwrap(); assert_eq!(look(&l.stick).unwrap().items.len(), 3);
}
/// Files that systems put into every folder, and files of the person in the staging folder.
#[test]
fn foreign_files_in_the_staging_folder_block_nothing() {
    let l = lab("grub"); let mut k = 8; while !l.stick.join(folder::STAGE).join("lists.json").exists() { let _ = l.go(&l.go_on(WANT), k); k += 1; } for n in ["._lists.json", ".DS_Store", "Thumbs.db", "desktop.ini", "thesis.doc"] { put(&l, &format!("{}/{n}", folder::STAGE), b"x"); }
    l.go(&l.go_on(WANT), 0).0.unwrap(); assert_eq!(look(&l.stick).unwrap().version, "0.2.0"); assert!(begun(&l.stick).is_empty()); let names: Vec<String> = l.tree().into_keys().filter(|k| k.starts_with(folder::STAGE)).collect(); assert_eq!(names.len(), 5, "{names:?}"); // only our own are gone
    let c = l.check(); assert!(c.unlisted.contains(&"ddayos-update/".to_string()), "{:?}", c.unlisted);
    // now the folder is not in use, and a file of the person in it stops the next update before anything is changed
    let before = l.tree(); let mut q = l.plan(WANT_NEW); q.changes.iter_mut().find(|c| c.id == "programs").unwrap().kind = "programs".into(); let e = l.go(&q, 0).0.unwrap_err(); assert!(e.contains("thesis.doc") && e.contains("Nothing was changed"), "{e}"); assert!(l.tree() == before);
    fs::remove_file(l.stick.join(folder::STAGE).join("thesis.doc")).unwrap(); l.go(&q, 0).0.unwrap(); assert!(!l.check().unlisted.iter().any(|n| n.contains("ddayos-update")));
    // it comes at the very end
    let l = lab("grub"); let (r, _) = l.go_while(&l.plan(WANT), &|| l.open(), &|p| if p.phase == "boot" { put(&l, "ddayos-update/.DS_Store", b"x"); put(&l, "ddayos-update/mine", b"x"); }); r.unwrap(); assert_eq!(l.read("ddayos-update/mine").unwrap(), b"x"); assert_eq!(look(&l.stick).unwrap().version, "0.2.0");
}
#[test]
fn programs_one_by_one_only_if_the_plan_said_so() {
    let l = lab("grub"); let before = l.tree(); let p = l.plan(&["one"]); assert!(!p.changes.iter().any(|c| c.delete_first)); folder::ROOM.set(Some(1 << 20)); let r = l.go(&p, 0).0; folder::ROOM.set(None); let e = r.unwrap_err(); assert!(e.contains("less room"), "{e}"); assert!(l.tree() == before);
}
/// Damage found by a check is repaired when the plan knows of it.
#[test]
fn damage_that_a_check_found_is_repaired() {
    let harm = |l: &Lab, n: &str| { let mut b = l.read(n).unwrap(); let k = b.len() / 2; b[k] ^= 1; put(l, n, &b); }; let checked = |l: &Lab, w: &[&str]| l.repair(&l.check(), w);
    let l = lab("grub"); l.go(&l.plan(WANT), 0).0.unwrap(); let bad = ["models/model.gguf", "docs/html/one.pdf", "apps/win-x64/ddayos.exe"]; for n in bad { harm(&l, n); } assert_eq!(l.check().damaged.len(), 3);
    assert!(all_keep(&l.plan(WANT_NEW))); // nobody knows of it
    let p = checked(&l, WANT_NEW); assert_eq!(kinds(&p)[..3], [("programs", "programs"), ("replace", "model"), ("replace", "one")]); assert!(p.changes[..3].iter().all(|c| c.title.contains("damaged") && c.damaged.len() == 1), "{p:?}"); assert!(p.changes[3..].iter().all(|c| c.kind == "keep"));
    let p: UpdatePlan = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap(); let (r, seen) = l.go(&p, 0); r.unwrap(); assert!(notes(&seen).is_empty(), "{:?}", notes(&seen)); l.finished("0.2.0");
    // the yes was for the damaged file, not for one that came later
    let mut l = l; let i = l.item("model", "2", bad[0], &data(4, 9 << 20)); l.rel.items[1] = i; harm(&l, bad[0]); let p = checked(&l, WANT_NEW); let (r, _) = l.go_while(&p, &|| panic!(), &|p| if p.what == "The model" && p.done > 5 << 20 && l.read(bad[0]).unwrap().len() < 1 << 20 { put(&l, bad[0], b"mine"); }); r.unwrap(); assert!(l.read(bad[0]).unwrap() == b"mine");
    // an older edition that is damaged, and a damaged document that is not wanted any more: both go
    let l = lab("grub"); for n in ["docs/zim/wiki_2026-06.zim", "docs/zim/bye.zim"] { harm(&l, n); } let p = checked(&l, WANT); assert_eq!(p.changes.iter().filter(|c| c.damaged.len() == 1 && c.title.contains("damaged")).count(), 2); let (r, seen) = l.go(&p, 0); r.unwrap(); assert!(notes(&seen).is_empty(), "{:?}", notes(&seen)); l.finished("0.2.0");
    // without room for both
    let l = lab("grub"); harm(&l, "docs/zim/wiki_2026-06.zim"); folder::ROOM.set(Some((73 << 20) - 200_000)); let p = checked(&l, WANT); assert!(p.problem.is_empty() && p.changes.iter().any(|c| c.id == "wiki_2026-12" && c.delete_first)); let r = l.go(&p, 0).0; folder::ROOM.set(None); r.unwrap(); l.finished("0.2.0");
}
/// The power fails before any single change of a name. After that comes the same release once more, or already the next one.
#[test]
fn the_power_fails_anywhere() {
    const THIRD: Files = &[("START-HERE.html", PAGE), ("apps/win-x64/ddayos.exe", b"the third program"), ("apps/shared/same.txt", b"now different")];
    for newer in [false, true] {
        let (next, last) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
            let n = next.fetch_add(1, SeqCst); let mut l = lab("grub"); let p = l.plan(WANT); folder::CUT.set(Some(n as u32)); let r = l.go(&p, 0).0; folder::CUT.set(None);
            if r.is_ok() { last.fetch_max(n, SeqCst); break } l.untouched(); let c = l.check(); assert_eq!(c.damaged, Vec::<String>::new(), "{n}"); assert!(c.unlisted.iter().all(|u| ["docs/zim/mine.zim", "holiday/"].contains(&u.as_str()) || u.contains("did not finish")), "{n} {:?}", c.unlisted);
            let f = look(&l.stick).unwrap(); let mut want = begun(&l.stick); if want.is_empty() { want = if f.version == "0.1.0" { ids(WANT) } else { f.items.iter().map(|i| i.id.clone()).collect() } }
            if newer { let mut items = l.rel.items.clone(); items[1] = l.item("model", "3", "models/model.gguf", &data(6, 260_000)); l.release("0.3.0", THIRD, items, &boot_image(6)); }
            let (r, seen) = l.go(&plan(&f, &l.rel, &want).unwrap(), 0); r.unwrap_or_else(|e| panic!("{n}: {e}")); assert!(notes(&seen).is_empty(), "{n} {newer} {:?}", notes(&seen)); l.finished(if newer { "0.3.0" } else { "0.2.0" });
            assert!(l.read("apps/win-x64/ddayos.exe").unwrap() == if newer { &b"the third program"[..] } else { b"the new program" } && l.stick.join("apps/new").exists() != newer && l.read("models/model.gguf").unwrap() == if newer { data(6, 260_000) } else { data(4, 250_000) }, "{n}"); assert_eq!(look(&l.stick).unwrap().items.len(), 4);
        }); });
        assert!(last.load(SeqCst) > 20);
    }
}
/// Almost all of a document waits from the last time. That room is not free for the new programs, which come first.
#[test]
fn waiting_parts_make_room_for_programs() {
    let mut l = Lab::new(); let (big, big2) = (vec![5u8; 80 << 20], vec![6u8; 80 << 20]); let mut old = OLD.to_vec(); old.push(("apps/big", &big)); l.release("0.1.0", &old, vec![], &boot_image(1)); l.make(&old, "grub");
    let doc = data(9, 80 << 20); let i = l.item("doc", "1", "docs/zim/doc.zim", &doc); let mut new = NEW.to_vec(); new.push(("apps/big", &big2)); l.release("0.2.0", &new, vec![i.clone()], &boot_image(5));
    let root = folder::root(&l.stick).unwrap(); folder::begin_stage(&root, &|_| true).unwrap(); fs::write(folder::staged(&root, &i.dest, &i.sha256), &doc[..79 << 20]).unwrap(); Lists::read(&root).unwrap().save(&root).unwrap();
    folder::DISK.set(Some(1 << 40)); let used = (1 << 40) - folder::free(&root).unwrap(); folder::DISK.set(Some(used + (71 << 20))); let p = l.plan(&["doc"]); assert!(p.problem.is_empty() && !p.changes.iter().any(|c| c.delete_first), "{p:?}");
    let (r, seen) = l.go_while(&p, &|| l.open(), &|_| assert!(folder::free(&l.stick).unwrap() > 0, "more on the stick than there is room for")); r.unwrap(); assert_eq!(notes(&seen).iter().filter(|n| n.contains("downloaded once more")).count(), 1, "{:?}", notes(&seen));
    // really no room: that is said, with what can be done, and the parts stay
    let i = l.item("doc2", "1", "docs/zim/doc2.zim", &doc); l.rel.items.push(i.clone()); let p = l.plan(&["doc", "doc2"]); assert!(!p.problem.is_empty()); folder::DISK.set(None); let p = l.plan(&["doc", "doc2"]); folder::ROOM.set(Some(150 << 20)); let done = AtomicBool::new(false);
    let (r, _) = l.go_while(&p, &|| panic!(), &|p| if p.phase == "update" && !done.swap(true, SeqCst) { folder::ROOM.set(Some(1 << 20)); }); folder::ROOM.set(None); if let Err(e) = r { assert!(e.contains("Take a document or a model off the list"), "{e}") } l.untouched();
}

// ---- found by the second review, 25 December
/// Pull the stick out and put another one into its place.
fn swap_in(l: &Lab, other: &Lab) { fs::rename(&l.stick, l.dir.join("pulled")).unwrap(); fs::rename(&other.stick, &l.stick).unwrap(); }
/// A stick on which 0.2.0 was put already.
fn updated() -> Lab { let l = lab("grub"); l.go(&l.plan(WANT), 0).0.unwrap(); l }
fn harm(l: &Lab, n: &str, at: usize) -> Vec<u8> { let mut b = l.read(n).unwrap(); b[at] ^= 1; put(l, n, &b); b }
fn no_boot() -> Res<Option<Boot>> { panic!("the drive is asked for") }

/// Before "Update" is pressed, another stick comes into the same place. Nothing for the boot partition is in the plan, so the drive is not opened.
#[test]
fn the_plan_of_one_stick_is_not_carried_out_on_another() {
    let (a, b) = (updated(), updated()); let p = a.plan(&["wiki_2026-12", "model", "one"]); assert_eq!(kinds(&p)[0], ("remove", "far")); swap_in(&a, &b); let before = a.tree();
    let e = a.go_with(&p, 0, &no_boot).0.unwrap_err(); assert!(e.contains("not the one this plan was made for") && e.contains("Nothing was changed"), "{e}"); assert!(a.tree() == before);
}
/// A twin: every file and every time is the same. Only the volume and the serial number of the drive tell them apart.
#[test]
fn a_twin_is_another_stick() {
    let a = updated(); let p = a.plan(&["wiki_2026-12", "model", "one"]); let twin = a.dir.join("twin");
    fn copy(a: &Path, b: &Path) { fs::create_dir_all(b).unwrap(); for e in fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { fs::copy(e.path(), &to).unwrap(); File::options().write(true).open(&to).unwrap().set_modified(e.metadata().unwrap().modified().unwrap()).unwrap(); } } }
    copy(&a.stick, &twin); fs::rename(&a.stick, a.dir.join("pulled")).unwrap(); fs::rename(&twin, &a.stick).unwrap(); let before = a.tree(); assert!(a.go_with(&p, 0, &no_boot).0.unwrap_err().contains("not the one")); assert!(a.tree() == before);
    // and by the drive, whatever is on it
    let one = disks::Stick { serial: "A1".into(), size: 5, ..Default::default() }; let two = disks::Stick { serial: "B2".into(), ..one.clone() }; let p = plan(&look_on(&a.stick, &one, None).unwrap(), &a.rel, &ids(&["one"])).unwrap(); assert_eq!(p.drive, "A1 5");
    let (stop, base) = (AtomicBool::new(false), Base::Dir(a.dir.clone())); let j = Job { net: &a.net, base: &base, release: &a.rel, cache: a.dir.clone(), journal: a.dir.join("j"), stop: &stop, tell: &|_| {} };
    assert!(run(&j, &p, &a.stick, &two).unwrap_err().contains("not the one")); assert!(a.tree() == before); assert!(run(&j, &p, &a.stick, &disks::Stick { id: "no such drive".into(), ..one.clone() }).is_err()); assert!(a.tree() == before); run(&j, &p, &a.stick, &one).unwrap(); assert!(a.read("models/model.gguf").is_none());
}
/// The same stick, but something of ours on it changed after the plan was made: a document came or went, a file was changed, other lists.
#[test]
fn a_plan_counts_only_for_what_was_there() {
    let changes: [&dyn Fn(&Lab); 4] = [&|l| { harm(l, "models/model.gguf", 5); }, &|l| fs::remove_file(l.stick.join("docs/html/one.pdf")).unwrap(), &|l| { l.go(&l.plan(&["model", "one", "far", "two", "wiki_2026-12"]), 0).0.unwrap(); }, &|l| { let p = l.stick.join("models/model.gguf"); File::options().write(true).open(p).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap() }];
    for (k, change) in changes.iter().enumerate() { let l = updated(); let p = l.plan(&["wiki_2026-12", "one", "two"]); change(&l); let before = l.tree(); let e = l.go(&p, 0).0.unwrap_err(); assert!(e.contains("changed since then") && e.contains("Nothing was changed"), "{k}: {e}"); assert!(l.tree() == before, "{k}"); l.go(&l.plan(&["wiki_2026-12", "one", "two"]), 0).0.unwrap(); }
    // files of the person do not matter, and a plan that does not say what it is for is none
    let l = updated(); let p = l.plan(&["wiki_2026-12", "one"]); assert!(l.go(&UpdatePlan { mark: String::new(), ..p.clone() }, 0).0.is_err()); put(&l, "my-files/new.txt", b"x"); fs::remove_file(l.stick.join("my-files/new.txt")).unwrap(); put(&l, "docs/zim/mine2.zim", b"mine"); l.go(&p, 0).0.unwrap(); assert_eq!(l.read("docs/zim/mine2.zim").unwrap(), b"mine"); assert!(l.read("models/model.gguf").is_none());
}
/// What a check found on one stick says nothing about another one, and nothing about a file that was touched after it was read.
#[test]
fn damage_counts_only_for_the_file_that_was_read() {
    let n = "models/model.gguf"; let (a, b) = (updated(), updated()); harm(&a, n, 5); let report = a.check(); assert_eq!(report.damaged, [n]); let mine = harm(&b, n, 9);
    let p = a.repair(&report, WANT_NEW); assert_eq!(kinds(&p)[0], ("replace", "model")); swap_in(&a, &b); assert!(a.go_with(&p, 0, &no_boot).0.is_err()); assert!(a.read(n).unwrap() == mine);
    let f = look_on(&a.stick, &Default::default(), Some(&report)).unwrap(); assert_eq!((f.damaged.len(), f.changed.as_slice()), (0, &[n.to_string()][..])); assert!(all_keep(&a.repair(&report, WANT_NEW)));
    // the same stick: the person puts another file there after the check
    let l = updated(); harm(&l, n, 5); harm(&l, "docs/html/one.pdf", 1); let report = l.check(); put(&l, n, b"mine"); let f = look_on(&l.stick, &Default::default(), Some(&report)).unwrap(); assert_eq!((f.damaged.as_slice(), f.changed.as_slice()), (&["docs/html/one.pdf".to_string()][..], &[n.to_string()][..]));
    let p = l.repair(&report, WANT_NEW); assert_eq!(p.changes.iter().flat_map(|c| c.damaged.clone()).collect::<Vec<_>>(), ["docs/html/one.pdf"]); let (r, seen) = l.go(&p, 0); r.unwrap(); assert_eq!(l.read(n).unwrap(), b"mine"); assert!(notes(&seen).iter().any(|t| t.contains(n))); assert_eq!(l.check().damaged, [n]);
    // deleted after the check: it is missing now, and comes back
    fs::remove_file(l.stick.join(n)).unwrap(); let f = look_on(&l.stick, &Default::default(), Some(&report)).unwrap(); assert!(!f.changed.contains(&n.to_string()) && !f.damaged.contains(&n.to_string())); l.go(&l.repair(&report, WANT_NEW), 0).0.unwrap(); l.finished("0.2.0");
    // the report survives the way through the window
    let r: check::Report = serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap(); assert_eq!(r, report);
}
/// Without its stick nothing can be read. That is no damage.
#[test]
fn a_stick_pulled_out_during_a_check_is_not_called_damaged() {
    let l = updated(); let done = AtomicBool::new(false); let r = check::run(&l.stick, &AtomicBool::new(false), &|_| if !done.swap(true, SeqCst) { let _ = fs::rename(&l.stick, l.dir.join("pulled")); });
    if cfg!(windows) && l.stick.exists() { return } // a folder with an open file is not renamed there
    let e = r.unwrap_err(); assert!(e.contains("pulled out") && e.contains("not finished"), "{e}");
}
/// An old edition is damaged and is to be replaced. While the new one is loaded, the person puts a file of their own in the place of the old one.
#[test]
fn a_yes_does_not_count_for_a_file_that_came_during_the_download() {
    for (n, b) in [("docs/zim/wiki_2026-06.zim", &b"mine, put here during the download"[..]), ("docs/zim/wiki_2026-06.zim", &data(9, 300_000)), ("apps/win-x64/ddayos.exe", b"my program")] {
        let l = lab("grub"); harm(&l, n, 5); let p = l.repair(&l.check(), WANT); assert!(p.changes.iter().any(|c| c.damaged == [n]));
        let done = AtomicBool::new(false); let (what, much) = if n.ends_with("exe") { ("base", 0) } else { ("update", 5 << 20) }; // after the yes, and before its turn comes
        let (r, seen) = l.go_while(&p, &|| l.open(), &|p| if p.phase == what && p.done >= much && (what == "base" || p.what == "The wiki") && !done.swap(true, SeqCst) { put(&l, n, b); });
        r.unwrap(); assert!(done.load(SeqCst)); assert!(l.read(n).is_some_and(|x| x == b), "{n} is gone"); assert!(notes(&seen).iter().any(|t| t.contains(n)), "{:?}", notes(&seen));
    }
}
/// Linux gives a file on an exFAT stick another number when it has forgotten it. Here: the same content and time, but another file for the system.
#[test]
fn a_damaged_file_with_another_number_is_still_repaired() {
    let mut l = updated(); let n = "models/model.gguf"; let i = l.item("model", "2", n, &data(4, 9 << 20)); l.rel.items[1] = i; harm(&l, n, 5); let p = l.repair(&l.check(), WANT_NEW); let at = l.stick.join(n);
    let done = AtomicBool::new(false); let (r, seen) = l.go_while(&p, &no_boot, &|p| if p.phase == "update" && p.done > 5 << 20 && !done.swap(true, SeqCst) { let t = fs::metadata(&at).unwrap().modified().unwrap(); let c = l.dir.join("copy"); fs::copy(&at, &c).unwrap(); let f = File::options().write(true).open(&c).unwrap(); f.set_modified(t).unwrap(); drop(f); fs::rename(&c, &at).unwrap(); });
    r.unwrap(); assert!(done.load(SeqCst)); assert!(notes(&seen).is_empty(), "{:?}", notes(&seen)); l.finished("0.2.0"); assert!(l.read(n).unwrap() == data(4, 9 << 20));
}
/// A document was being added, and that was stopped. The person takes its tick away again: nothing is left to change, but the parts have to go.
#[test]
fn a_download_that_is_taken_back_leaves_nothing() {
    let mut l = updated(); let i = l.item("big", "1", "docs/zim/big.zim", &data(7, 40 << 20)); l.rel.items.push(i); let mut w = WANT_NEW.to_vec(); w.push("big"); let p = l.plan(&w); assert!(!look(&l.stick).unwrap().unfinished);
    let stop = AtomicBool::new(false); let base = Base::Dir(l.dir.clone()); let tell = |p: Progress| if p.phase == "update" && p.done >= 32 << 20 { stop.store(true, SeqCst) };
    assert_eq!(run_on(&Job { net: &l.net, base: &base, release: &l.rel, cache: l.dir.clone(), journal: l.dir.join("j"), stop: &stop, tell: &tell }, &p, &l.stick, &no_boot).unwrap_err(), STOPPED);
    let f = look(&l.stick).unwrap(); assert!(f.unfinished && f.waiting >= 32 << 20, "{f:?}"); let p = l.plan(WANT_NEW); assert!(all_keep(&p)); l.go_with(&p, 0, &no_boot).0.unwrap(); let f = look(&l.stick).unwrap(); assert!(!f.unfinished && f.waiting == 0); l.finished("0.2.0");
    // only parts without lists, or lists that name nothing: the same
    let root = folder::root(&l.stick).unwrap(); folder::begin_stage(&root, &|_| true).unwrap(); fs::write(folder::staged(&root, "docs/zim/big.zim", &"a".repeat(64)), b"left").unwrap(); assert!(begun(&l.stick).is_empty() && look(&l.stick).unwrap().unfinished); l.go_with(&l.plan(WANT_NEW), 0, &no_boot).0.unwrap(); l.finished("0.2.0");
    folder::begin_stage(&root, &|_| true).unwrap(); Lists::read(&root).unwrap().save(&root).unwrap(); assert!(begun(&l.stick).is_empty() && look(&l.stick).unwrap().unfinished); l.go_with(&l.plan(WANT_NEW), 0, &no_boot).0.unwrap(); l.finished("0.2.0");
}
/// A part on the stick that is longer than the document. On Windows this blocked every further try.
#[test]
fn a_part_that_is_too_long_is_begun_anew() {
    let l = lab("grub"); let root = folder::root(&l.stick).unwrap(); folder::begin_stage(&root, &|_| true).unwrap(); let i = &l.rel.items[0]; fs::write(folder::staged(&root, &i.dest, &i.sha256), vec![0; i.size as usize + 1]).unwrap();
    l.go(&l.plan(WANT), 0).0.unwrap(); l.finished("0.2.0");
}
/// `folder::sync` does nothing in tests, so here is once what it relies on: a file opened only for adding can be flushed, on Windows too.
#[test]
fn a_file_opened_for_adding_can_be_flushed() { let p = std::env::temp_dir().join(format!("ddwiz-{}", hex(&crate::random::<4>()))); let mut f = File::options().read(true).append(true).create(true).open(&p).unwrap(); f.write_all(b"abc").unwrap(); let r = f.sync_all(); drop(f); let _ = fs::remove_file(&p); r.unwrap(); }
/// The power fails right after a model took its place. The next release does not have that model any more, and the person keeps it.
#[test]
fn what_arrived_before_a_power_cut_is_listed_as_it_is() {
    let n = "models/model.gguf"; for next in [true, false] { let mut met = 0;
        for cut in 0..60 { let mut l = lab("grub"); folder::CUT.set(Some(cut)); let r = l.go(&l.plan(WANT), 0).0; folder::CUT.set(None); if r.is_ok() { break }
            if !(Lists::read(&l.stick).unwrap().sha(n) == Some(&sha(&data(2, 200_000))) && l.read(n).is_some_and(|b| b == data(4, 250_000))) { continue } met += 1;
            if next { let mut items = l.rel.items.clone(); items.retain(|i| i.id != "model"); l.release("0.3.0", NEW, items, &boot_image(6)); }
            let p = l.go_on(WANT); if next { assert!(kinds(&p).contains(&("keep", "model"))); } let (r, seen) = l.go(&p, 0); r.unwrap(); assert!(notes(&seen).is_empty(), "{:?}", notes(&seen)); l.finished(if next { "0.3.0" } else { "0.2.0" });
            let f = look(&l.stick).unwrap(); let m = f.items.iter().find(|i| i.id == "model").unwrap(); assert_eq!((m.version.as_str(), m.size), ("2", 250_000)); let s = l.read("manifest.json").unwrap(); let s = String::from_utf8(s).unwrap(); assert!(!s.contains("\"coming\"") && !s.contains("\"next\"")); }
        assert!(met > 0); }
}
