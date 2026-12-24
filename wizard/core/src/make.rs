//! From a selection to a finished stick. Everything is laid out first; then each byte has its place, downloads go
//! straight there, and a broken-off run goes on where it stopped.
use crate::fetch::{Base, Net, PIECE, STOPPED, unpack};
use crate::gpt::MIB;
use crate::pmtiles::{self, Box4};
use crate::release::{Blob, Release};
use crate::target::Target;
use crate::{Res, exfat, folder, gpt, hex, random, text};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::Instant;

const MARK_AT: u64 = 1024 * 512; // in the empty space before the first partition
const WORLD_ZOOM: u8 = 8;
const CHUNK: usize = 4 << 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Selection {
    pub items: Vec<String>,
    /// Names from the region list, or Title=west,south,east,north.
    pub regions: Vec<String>,
    pub world: bool,
    pub zoom: u8,
    pub saved_mib: u64,
    /// "grub" or "limine"
    pub menu: String,
}

/// What the window shows while it works.
#[derive(Clone, Debug, Serialize)]
pub struct Progress { pub phase: &'static str, pub done: u64, pub total: u64, pub what: String }
pub struct Job<'a> { pub net: &'a Net, pub base: &'a Base, pub release: &'a Release, pub cache: PathBuf, pub journal: PathBuf, pub stop: &'a AtomicBool, pub tell: &'a (dyn Fn(Progress) + Sync) }

enum Source { Bytes(Vec<u8>), Pack(usize), Item(usize), Map(usize), Late }
struct Entry { path: String, size: u64, from: Source }
struct Map { id: String, title: String, boxes: Option<Vec<Box4>>, z0: u8, z1: u8, plan: pmtiles::Plan }

#[derive(Default, Serialize, Deserialize)]
struct Journal { plan: String, stick: String, seed: String, date: String, boot: bool, meta: bool, items: BTreeMap<String, u64>, /// for each map, the finished reads and what they wrote: place, length, checksum
    maps: BTreeMap<String, BTreeMap<usize, Vec<(u64, u64, String)>>> }

/// Bytes the user's files can have in all, for the bar in the window. Rounded down a little.
pub fn room(disk: u64, boot_mib: u64, saved_mib: u64) -> u64 { gpt::divide(disk, boot_mib * MIB, saved_mib * MIB).map_or(0, |p| p.data.1.saturating_sub(24 * MIB + p.data.1 / 8192)) }

fn sha(b: &[u8]) -> String { hex(&Sha256::digest(b)) }

pub fn region(r: &Release, name: &str) -> Res<(String, String, Vec<Box4>)> {
    if let Some((t, b)) = name.split_once('=') {
        let v: Vec<f64> = b.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let id: String = t.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
        return match v[..] { [w, s, e, n] if !id.is_empty() && id != "world" && -180.0 <= w && w < e && e <= 180.0 && -85.0 <= s && s < n && n <= 85.0 => Ok((id, t.trim().into(), vec![[w, s, e, n]])), _ => Err(format!("This is not a map area: {name}")) }
    }
    let g = r.regions.get(name).ok_or_else(|| format!("Unknown region: {name}"))?;
    Ok((name.into(), g.name.clone(), pmtiles::boxes(g)))
}

struct Made { entries: Vec<Entry>, maps: Vec<Map>, tar: Vec<u8>, stage2: Vec<u8>, date: String, boot_files: Vec<PathBuf>, menu: String }

/// Parts of the base pack in the cache folder of this PC, checked: one list of files for each blob.
pub(crate) fn fetch_base(j: &Job, blobs: &[&Blob]) -> Res<Vec<Vec<PathBuf>>> {
    let count = AtomicU64::new(0);
    let total = blobs.iter().map(|b| b.size()).sum();
    blobs.iter().map(|b| b.parts.iter().map(|p| j.net.part(j.base, p, &j.cache, j.stop, &mut |b| { let d = count.fetch_add(b, SeqCst) + b; (j.tell)(Progress { phase: "base", done: d.min(total), total, what: "the DDayOS system".into() }) })).collect()).collect()
}
/// The programs and pages, unpacked in memory.
pub(crate) fn unpack_programs(r: &Release, files: Vec<PathBuf>) -> Res<Vec<u8>> {
    let mut tar = Vec::with_capacity(r.pack.raw_size as usize);
    unpack(files)?.take(r.pack.raw_size + 1).read_to_end(&mut tar).map_err(text("The base pack could not be unpacked"))?;
    if tar.len() as u64 != r.pack.raw_size || sha(&tar) != r.pack.raw_sha256 { return Err("The base pack is damaged.".into()) }
    Ok(tar)
}
/// Name, place and size of each file in it, and the second part of Limine.
pub(crate) fn list_programs(r: &Release, tar: &[u8]) -> Res<(Vec<(String, usize, u64)>, Vec<u8>)> {
    let (mut out, mut stage2) = (vec![], vec![]);
    for f in tar::Archive::new(tar).entries().map_err(|e| e.to_string())? {
        let f = f.map_err(|e| e.to_string())?;
        if !f.header().entry_type().is_file() { continue }
        let path = f.path().map_err(|e| e.to_string())?.to_string_lossy().trim_start_matches("./").to_string();
        let (at, size) = (f.raw_file_position() as usize, f.size());
        if path == r.limine.stage2 { stage2 = tar[at..at + size as usize].to_vec(); continue }
        out.push((path, at, size));
    }
    Ok((out, stage2))
}
/// Pages with links to documents that may have been left out.
pub(crate) const PAGES: [&str; 2] = ["START-HERE.html", "docs/html/survival/index.html"];
pub(crate) fn trim_page(page: &[u8], left_out: &[&str]) -> Res<Vec<u8>> {
    let t = std::str::from_utf8(page).map_err(|e| e.to_string())?;
    Ok(t.split_inclusive('\n').filter(|l| !left_out.iter().any(|x| l.contains(&format!("/{x}\"")))).collect::<String>().into_bytes())
}

/// Fetch the base pack and find out the exact size of everything. Nothing is written to the stick.
fn prepare(j: &Job, sel: &Selection, date: &str) -> Res<Made> {
    let r = j.release;
    let mut parts = fetch_base(j, &[&r.boot, &r.pack])?;
    let (pack_files, boot_files) = (parts.pop().unwrap_or_default(), parts.pop().unwrap_or_default());
    let tar = unpack_programs(r, pack_files)?;

    (j.tell)(Progress { phase: "plan", done: 0, total: 0, what: "Working out the exact sizes".into() });
    let (programs, stage2) = list_programs(r, &tar)?;
    let mut entries: Vec<Entry> = programs.into_iter().map(|(path, at, size)| Entry { path, size, from: Source::Pack(at) }).collect();
    // chosen documents and models
    let mut left_out: Vec<&str> = vec![];
    for (i, it) in r.items.iter().enumerate() {
        let chosen = sel.items.contains(&it.id);
        if chosen && !(it.optional && j.net.refused(&it.url, j.stop)) { entries.push(Entry { path: it.dest.clone(), size: it.size, from: Source::Item(i) }); }
        else if it.dest.starts_with("docs/html/") { left_out.push(it.dest.rsplit('/').next().unwrap()); }
        if j.stop.load(SeqCst) { return Err(STOPPED.into()) }
    }
    if let Some(x) = sel.items.iter().find(|x| !r.items.iter().any(|i| i.id == **x)) { return Err(format!("This release has no {x}.")) }
    // the start pages must not link to what is not there
    for e in &mut entries { if PAGES.contains(&e.path.as_str()) && let Source::Pack(at) = e.from { let b = trim_page(&tar[at..at + e.size as usize], &left_out)?; e.size = b.len() as u64; e.from = Source::Bytes(b); } }
    // maps
    let mut areas: Vec<(String, String, Option<Vec<Box4>>, u8, u8)> = vec![];
    if sel.world { areas.push(("world".into(), "World".into(), None, 0, WORLD_ZOOM)); }
    for n in &sel.regions { let (id, title, b) = region(r, n)?; if areas.iter().any(|a| a.0 == id) { return Err(format!("{title} is there twice.")) } areas.push((id, title, Some(b), WORLD_ZOOM + 1, sel.zoom)); }
    let (mut maps, mut day) = (vec![], date.to_string());
    if !areas.is_empty() {
        if day.is_empty() { day = pmtiles::newest(j.net, &r.maps, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400), j.stop)?; }
        for (id, title, boxes, z0, z1) in areas {
            (j.tell)(Progress { phase: "plan", done: 0, total: 0, what: format!("Measuring the map: {title}") });
            let plan = pmtiles::plan(j.net, &r.maps.replace("{date}", &day), boxes.as_deref(), z0, z1, j.stop)?;
            entries.push(Entry { path: format!("docs/maps/{id}.pmtiles"), size: plan.size, from: Source::Map(maps.len()) });
            maps.push(Map { id, title, boxes, z0, z1, plan });
        }
        entries.push(Entry { path: "docs/maps/maps.json".into(), size: 0, from: Source::Late });
    }
    for p in ["manifest.json", "SHA256SUMS"] { entries.push(Entry { path: p.into(), size: 0, from: Source::Late }); }
    // The late files hold checksums. A checksum always has 64 characters, so their size is known now.
    let none = HashMap::new();
    let sizes = late(r, &entries, &maps, &day, &sel.menu, &none);
    for e in &mut entries { if let Source::Late = e.from { e.size = sizes[&e.path].len() as u64; } }
    entries.sort_by(|a, b| (a.size > MIB, &a.path).cmp(&(b.size > MIB, &b.path))); // many small ones together, then the large ones
    Ok(Made { entries, maps, tar, stage2, date: day, boot_files, menu: sel.menu.clone() })
}

/// maps.json, manifest.json and SHA256SUMS. `sums`: checksums known so far; the others are shown as zeros.
fn late(r: &Release, entries: &[Entry], maps: &[Map], date: &str, menu: &str, sums: &HashMap<String, String>) -> HashMap<String, Vec<u8>> {
    let zero = "0".repeat(64);
    let sum = |p: &str| sums.get(p).cloned().unwrap_or_else(|| zero.clone());
    let list: Vec<Value> = maps.iter().map(|m| json!({"id": m.id, "title": m.title, "file": format!("{}.pmtiles", m.id), "boxes": m.boxes, "minzoom": m.z0, "maxzoom": m.z1, "date": date, "source": m.plan.url, "size": m.plan.size, "sha256": sum(&format!("docs/maps/{}.pmtiles", m.id)), "licence": "ODbL 1.0, © OpenStreetMap contributors"})).collect();
    let nice = |v: &Value| serde_json::to_vec_pretty(v).unwrap_or_default();
    let mut out = HashMap::new();
    if !maps.is_empty() { out.insert("docs/maps/maps.json".to_string(), nice(&json!({"maps": list}))); }
    let items: Vec<Value> = entries.iter().filter_map(|e| if let Source::Item(i) = e.from { let i = &r.items[i]; Some(folder::item(i)) } else { None }).collect();
    out.insert("manifest.json".to_string(), nice(&json!({"built_from": format!("DDayOS release {}, with the wizard", r.version), "release": r.version, "signed": r.signed(), "made": today(), "menu": menu, "boot": folder::boot_note(r), "items": items, "maps": list, "programs": "see licenses/, and the sources named in the release"})));
    let mut own: HashMap<String, String> = out.iter().map(|(k, v)| (k.clone(), sha(v))).collect();
    if sums.is_empty() { own.clear(); }
    let mut names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).filter(|p| *p != "SHA256SUMS").collect(); names.sort_unstable();
    out.insert("SHA256SUMS".into(), names.iter().map(|p| format!("{}  {p}\n", own.get(*p).cloned().unwrap_or_else(|| sum(p)))).collect::<String>().into_bytes());
    out
}

/// Collects bytes into large blocks. The end is filled up to a whole 4 KiB with zeros.
struct Pen<'a> { t: &'a dyn Target, at: u64, buf: Vec<u8> }
impl Pen<'_> {
    fn put(&mut self, mut b: &[u8]) -> Res<()> {
        while !b.is_empty() { let n = b.len().min(CHUNK - self.buf.len()); self.buf.extend(&b[..n]); b = &b[n..]; if self.buf.len() == CHUNK { self.out()?; } }
        Ok(())
    }
    fn out(&mut self) -> Res<()> { if self.buf.is_empty() { return Ok(()) } self.t.write(self.at, &self.buf).map_err(text("Writing to the stick failed"))?; self.at += self.buf.len() as u64; self.buf.clear(); Ok(()) }
    fn end(mut self) -> Res<()> { let n = self.buf.len().next_multiple_of(4096); self.buf.resize(n, 0); self.out() }
}
/// Bytes from the stick that need not begin or end on a block.
fn read(t: &dyn Target, at: u64, len: u64, stop: &AtomicBool, mut f: impl FnMut(&[u8]) -> Res<()>) -> Res<()> {
    let (mut a, end) = (at, at + len);
    let mut b = vec![0u8; CHUNK];
    while a < end {
        if stop.load(SeqCst) { return Err(STOPPED.into()) }
        let from = a / 4096 * 4096; let n = ((end - from).next_multiple_of(4096)).min(CHUNK as u64).min(t.size() - from) as usize;
        t.read(from, &mut b[..n]).map_err(text("Reading from the stick failed"))?;
        let to = (from + n as u64).min(end);
        f(&b[(a - from) as usize..(to - from) as usize])?; a = to;
    }
    Ok(())
}
/// Write bytes at any place: the blocks at both ends are read, changed and written back.
fn patch(t: &dyn Target, lock: &Mutex<()>, at: u64, d: &[u8]) -> Res<()> {
    let (from, to) = (at / 4096 * 4096, (at + d.len() as u64).next_multiple_of(4096));
    let _g = lock.lock().unwrap(); // two neighbours may share a block
    let mut b = vec![0u8; (to - from) as usize];
    let e = text("Writing to the stick failed");
    if from < at { t.read(from, &mut b[..4096]).map_err(&e)?; }
    if to > at + d.len() as u64 { let l = b.len(); t.read(to - 4096, &mut b[l - 4096..]).map_err(&e)?; }
    b[(at - from) as usize..][..d.len()].copy_from_slice(d);
    t.write(from, &b).map_err(&e)
}

pub(crate) const BAD: &str = "The stick gave back different data than was written. It may be worn out or a fake. Try another stick or another USB port.";

/// Sticks that lie about their size write in circles. Marks all over the stick show it before anything is downloaded.
fn honest(t: &dyn Target) -> Res<()> {
    let n = 24u64;
    let at = |i: u64| (t.size() / 4096 - 1) * i / (n - 1) * 4096;
    let marks: Vec<[u8; 32]> = (0..n).map(|_| random()).collect();
    let block = |i: u64| marks[i as usize].repeat(128);
    for i in 0..n { t.write(at(i), &block(i)).map_err(text("Writing to the stick failed"))?; }
    t.flush().map_err(text("Writing to the stick failed"))?;
    for i in 0..n { let mut b = vec![0; 4096]; t.read(at(i), &mut b).map_err(text("Reading from the stick failed"))?; if b != block(i) { return Err("This stick does not have the size it claims. It is probably a fake. Do not use it.".into()) } }
    Ok(())
}

/// Make the stick. `stick` names it for going on later: the serial number, or a file name in tests.
pub fn run(j: &Job, sel: &Selection, t: &dyn Target, stick: &str) -> Res<()> {
    let r = j.release;
    if !["grub", "limine"].contains(&sel.menu.as_str()) || !(9..=15).contains(&sel.zoom) { return Err("The selection is not valid.".into()) }
    let mut old: Journal = std::fs::read(&j.journal).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let what = sha(format!("{}|{}|{}|{stick}|{}", r.version, serde_json::to_string(sel).unwrap_or_default(), t.size(), r.boot.raw_sha256).as_bytes());
    if old.stick != what { old = Journal { stick: what, seed: hex(&random::<32>()), ..Default::default() }; }
    let made = prepare(j, sel, &old.date)?;
    let secret = old.seed.clone();
    let seed = |n: &str| -> [u8; 16] { Sha256::digest(format!("{secret}{n}"))[..16].try_into().unwrap() };

    let parts = gpt::divide(t.size(), r.boot_mib * MIB, sel.saved_mib * MIB).ok_or("The stick is too small.")?;
    let list: Vec<(String, u64)> = made.entries.iter().map(|e| (e.path.clone(), e.size)).collect();
    let when = made.date.parse::<u64>().ok().map_or(exfat::stamp(1_766_000_000), |_| exfat::stamp(day_of(&made.date) * 86400));
    let fs = exfat::lay_out(parts.data.0, parts.data.1, u32::from_le_bytes(seed("volume")[..4].try_into().unwrap()), "DDAYOS", &list, &["my-files"], when)?;
    let place = |e: &Entry| parts.data.0 + fs.files.get(&e.path).copied().unwrap_or(0);
    let plan = sha(format!("{list:?}{}", old.seed).as_bytes());

    // Is this the stick we were working on? Then its marker is still there.
    let mut mark = vec![0u8; 4096]; let m = format!("DDayOS stick in progress {plan}"); mark[..m.len()].copy_from_slice(m.as_bytes());
    let mut b = vec![0u8; 4096];
    let going_on = old.plan == plan && old.boot | old.meta | !old.items.is_empty() | !old.maps.is_empty() && t.read(MARK_AT, &mut b).is_ok() && b == mark;
    if !going_on {
        old = Journal { plan, stick: old.stick, seed: old.seed.clone(), date: made.date.clone(), ..Default::default() };
        (j.tell)(Progress { phase: "check", done: 0, total: 0, what: "Checking that the stick is as large as it says".into() });
        honest(t)?;
        // no old partition table at either end, and a saved area that looks empty
        let z = vec![0u8; CHUNK]; let e = text("Writing to the stick failed");
        t.write(0, &z[..MIB as usize]).map_err(&e)?; t.write(t.size() / MIB * MIB - MIB, &z[..MIB as usize]).map_err(&e)?;
        if t.size() % MIB != 0 { let n = t.size() % MIB / 512 * 512; t.write(t.size() / 512 * 512 - n, &z[..n as usize]).map_err(&e)?; }
        for i in 0..16.min(parts.saved.1 / CHUNK as u64) { t.write(parts.saved.0 + i * CHUNK as u64, &z).map_err(&e)?; }
        t.write(MARK_AT, &mark).map_err(&e)?;
    }
    let journal = Mutex::new(old);
    let save = || -> Res<()> { t.flush().map_err(text("Writing to the stick failed"))?; let b = serde_json::to_vec(&*journal.lock().unwrap()).map_err(|e| e.to_string())?; let p = j.journal.with_extension("new"); std::fs::write(&p, b).and_then(|_| std::fs::rename(&p, &j.journal)).map_err(text("The progress could not be noted on this PC")) };
    save()?;

    // ---- write
    let total: u64 = r.boot.raw_size + made.entries.iter().map(|e| e.size).sum::<u64>();
    let done = AtomicU64::new(0);
    let step = |n: u64, what: &str| { let d = done.fetch_add(n, SeqCst) + n; (j.tell)(Progress { phase: "write", done: d, total, what: what.into() }) };
    if !journal.lock().unwrap().meta {
        for (at, b) in &fs.meta { let mut p = Pen { t, at: parts.data.0 + at, buf: vec![] }; p.put(b)?; p.end()?; }
        // the many small files in one go: whole blocks over their clusters
        for e in &made.entries { if j.stop.load(SeqCst) { return Err(STOPPED.into()) } let b: &[u8] = match &e.from { Source::Bytes(b) => b, Source::Pack(at) => &made.tar[*at..*at + e.size as usize], _ => continue }; if !b.is_empty() { let mut p = Pen { t, at: place(e), buf: vec![] }; p.put(b)?; p.end()?; } step(e.size, "programs and pages"); }
        for m in &made.maps { let e = made.entries.iter().find(|e| e.path == format!("docs/maps/{}.pmtiles", m.id)).unwrap(); let mut p = Pen { t, at: place(e), buf: vec![] }; p.put(&m.plan.front)?; p.end()?; }
        journal.lock().unwrap().meta = true; save()?;
    } else { step(made.entries.iter().filter(|e| matches!(e.from, Source::Bytes(_) | Source::Pack(_))).map(|e| e.size).sum(), "programs and pages"); }
    if !journal.lock().unwrap().boot {
        let mut from = unpack(made.boot_files.clone())?; let mut p = Pen { t, at: parts.boot.0, buf: vec![] }; let (mut b, mut n) = (vec![0u8; 1 << 20], 0u64);
        loop {
            if j.stop.load(SeqCst) { return Err(STOPPED.into()) }
            let k = from.read(&mut b).map_err(text("The base pack could not be unpacked"))?; if k == 0 { break }
            n += k as u64; if n > r.boot.raw_size { return Err("The base pack is damaged.".into()) }
            p.put(&b[..k])?; step(k as u64, "the DDayOS system");
        }
        p.end()?; journal.lock().unwrap().boot = true; save()?;
    } else { step(r.boot.raw_size, "the DDayOS system"); }

    // documents, models and maps, several at once
    enum Work { Item(usize), Piece(usize, usize) }
    let mut todo: Vec<Work> = made.entries.iter().enumerate().filter(|(_, e)| matches!(e.from, Source::Item(_))).map(|(i, _)| Work::Item(i)).collect();
    todo.sort_by_key(|w| if let Work::Item(i) = w { made.entries[*i].size } else { 0 }); // largest first, as they are taken from the end
    let mut pieces = vec![];
    for (n, m) in made.maps.iter().enumerate() { let g = journal.lock().unwrap(); let had = g.maps.get(&m.id); for i in 0..m.plan.reads.len() { match had.and_then(|h| h.get(&i)) { Some(w) => step(w.iter().map(|x| x.1).sum(), &m.title), None => pieces.push(Work::Piece(n, i)) } } step(m.plan.front.len() as u64, &m.title); }
    let work = Mutex::new((todo, pieces));
    let (fault, edge, noted) = (Mutex::new(None::<String>), Mutex::new(()), Mutex::new(Instant::now()));
    let halt = || j.stop.load(SeqCst) || fault.lock().unwrap().is_some();
    let note = || -> Res<()> { let mut n = noted.lock().unwrap(); if n.elapsed().as_secs() >= 10 { save()?; *n = Instant::now(); } Ok(()) };
    let one = |w: Work| -> Res<()> { match w {
        Work::Item(i) => {
            let e = &made.entries[i]; let Source::Item(k) = e.from else { return Ok(()) }; let it = &r.items[k];
            let had = journal.lock().unwrap().items.get(&it.id).copied().unwrap_or(0).min(e.size);
            let mut h = Sha256::new();
            if had > 0 { read(t, place(e), had, j.stop, |b| { h.update(b); Ok(()) })?; step(had, &it.title); }
            let mut at = had;
            let mirrors = j.net.mirrors(&it.url, j.stop);
            while at < e.size {
                if halt() { return Err(STOPPED.into()) }
                // four pieces at once
                let mut reads = vec![]; let mut a = at; while a < e.size && reads.len() < 4 { let n = PIECE.min(e.size - a); reads.push((a, n)); a += n; }
                for b in pmtiles::many(&reads, |a, n| j.net.piece(&mirrors, a, n, j.stop))? {
                    h.update(&b); let n = b.len() as u64;
                    let mut p = Pen { t, at: place(e) + at, buf: vec![] }; p.put(&b)?; p.end()?;
                    at += n; step(n, &it.title);
                    journal.lock().unwrap().items.insert(it.id.clone(), at);
                }
                note()?;
            }
            if hex(&h.finalize()) != it.sha256 { journal.lock().unwrap().items.remove(&it.id); let _ = save(); return Err(format!("“{}” is not the file it should be: the checksum is wrong. It may have been changed by its publisher, or the stick lost something. Start again; if it happens twice, leave it out.", it.title)) }
        }
        Work::Piece(n, i) => {
            let m = &made.maps[n]; let at = place(made.entries.iter().find(|e| matches!(e.from, Source::Map(k) if k == n)).unwrap());
            let mut wrote = vec![];
            for (o, b) in m.plan.fetch(j.net, i, j.stop)? { patch(t, &edge, at + o, &b)?; wrote.push((o, b.len() as u64, sha(&b)[..24].to_string())); step(b.len() as u64, &m.title); }
            journal.lock().unwrap().maps.entry(m.id.clone()).or_default().insert(i, wrote); note()?;
        }
    } Ok(()) };
    std::thread::scope(|s| for n in 0..6 { let (work, one, fault, halt) = (&work, &one, &fault, &halt); s.spawn(move || loop {
        if halt() { break }
        // Two workers begin with the documents, the others with the maps; then they help each other.
        let w = { let mut w = work.lock().unwrap(); if n < 3 { w.0.pop().or_else(|| w.1.pop()) } else { w.1.pop().or_else(|| w.0.pop()) } };
        let Some(w) = w else { break };
        if let Err(e) = one(w) { let mut f = fault.lock().unwrap(); if f.is_none() || f.as_deref() == Some(STOPPED) { *f = Some(e); } break }
    }); });
    save()?;
    if let Some(e) = fault.into_inner().unwrap() { return Err(e) }
    if j.stop.load(SeqCst) { return Err(STOPPED.into()) }

    // ---- read everything back from the stick
    t.flush().map_err(text("Writing to the stick failed"))?;
    done.store(0, SeqCst);
    let seen = |n: u64, what: &str| { let d = done.fetch_add(n, SeqCst) + n; (j.tell)(Progress { phase: "verify", done: d.min(total), total, what: what.into() }) };
    let mut sums: HashMap<String, String> = HashMap::new();
    for e in &made.entries {
        let (want, name): (Option<String>, &str) = match &e.from { Source::Bytes(b) => (Some(sha(b)), "programs and pages"), Source::Pack(at) => (Some(sha(&made.tar[*at..*at + e.size as usize])), "programs and pages"), Source::Item(i) => (Some(r.items[*i].sha256.clone()), &r.items[*i].title), Source::Map(n) => (None, &made.maps[*n].title), Source::Late => continue };
        let mut h = Sha256::new();
        if let Source::Map(n) = e.from {
            // every stretch as it was written, in order; together they are the whole file
            let m = &made.maps[n]; let g = journal.lock().unwrap(); let empty = BTreeMap::new();
            let mut runs: Vec<&(u64, u64, String)> = g.maps.get(&m.id).unwrap_or(&empty).values().flatten().collect(); runs.sort();
            let mut front = vec![]; read(t, place(e), m.plan.front.len() as u64, j.stop, |b| { front.extend(b); Ok(()) })?;
            if front != m.plan.front { return Err(BAD.into()) }
            h.update(&front); let mut at = front.len() as u64; seen(at, name);
            for (o, n, want) in runs { if *o != at { return Err("A part of the map is missing. Start again.".into()) } let mut k = Sha256::new(); read(t, place(e) + o, *n, j.stop, |b| { k.update(b); h.update(b); seen(b.len() as u64, name); Ok(()) })?; if hex(&k.finalize())[..24] != **want { return Err(BAD.into()) } at += n; }
            if at != e.size { return Err("A part of the map is missing. Start again.".into()) }
        } else { read(t, place(e), e.size, j.stop, |b| { h.update(b); seen(b.len() as u64, name); Ok(()) })?; }
        let got = hex(&h.finalize());
        if want.is_some_and(|w| w != got) { if let Source::Item(i) = e.from { journal.lock().unwrap().items.remove(&r.items[i].id); } else { journal.lock().unwrap().meta = false; } let _ = save(); return Err(BAD.into()) }
        sums.insert(e.path.clone(), got);
    }
    let last = late(r, &made.entries, &made.maps, &made.date, &made.menu, &sums);
    for e in made.entries.iter().filter(|e| matches!(e.from, Source::Late)) {
        let b = &last[&e.path]; if b.len() as u64 != e.size { return Err("The list of checksums came out with another size than planned.".into()) }
        let mut p = Pen { t, at: place(e), buf: vec![] }; p.put(b)?; p.end()?;
    }
    // the boot partition, then the choice of the boot menu in its one sector
    let mut h = Sha256::new(); let mut n = 0u64;
    let menu = format!("{:<511}\n", format!("set menu={} #", sel.menu)).into_bytes();
    let original = format!("{:<511}\n", "set menu=grub #").into_bytes(); // as the release was made
    read(t, parts.boot.0, r.boot.raw_size, j.stop, |b| {
        let (from, to) = (n, n + b.len() as u64); n = to; seen(b.len() as u64, "the DDayOS system");
        if (from..to).contains(&r.bootmenu_at) { let k = (r.bootmenu_at - from) as usize; h.update(&b[..k]); h.update(&original); h.update(&b[k + 512..]); } else { h.update(b); }
        Ok(())
    })?;
    if hex(&h.finalize()) != r.boot.raw_sha256 { journal.lock().unwrap().boot = false; let _ = save(); return Err(BAD.into()) }
    let e = text("Writing to the stick failed");
    let mut b = vec![0u8; 4096]; let at = parts.boot.0 + r.bootmenu_at / 4096 * 4096; t.read(at, &mut b).map_err(&e)?;
    let k = (r.bootmenu_at % 4096) as usize; if !b[k..].starts_with(b"set menu=") { return Err("The boot menu setting was not found.".into()) }
    b[k..k + 512].copy_from_slice(&menu); t.write(at, &b).map_err(&e)?;

    // ---- last: the partition table. Until here every system sees an empty stick.
    let limine = sel.menu == "limine";
    let code: Vec<u8> = if limine { (0..r.limine.mbr.len() / 2).filter_map(|i| u8::from_str_radix(r.limine.mbr.get(2 * i..2 * i + 2)?, 16).ok()).collect() } else { vec![] };
    let (first, end) = gpt::build(t.size() / 512 * 512, &parts, ["disk", "data", "boot", "saved", "bios"].map(seed), &code);
    let mut head = vec![0u8; MIB as usize]; head[..first.len()].copy_from_slice(&first);
    if limine { let a = r.limine.stage2_at as usize; if made.stage2.is_empty() || a < 34 * 512 || a + made.stage2.len() > MIB as usize { return Err("The base pack lacks Limine.".into()) } head[a..a + made.stage2.len()].copy_from_slice(&made.stage2); }
    let tail = t.size() / 512 * 512 - end.len() as u64;
    t.flush().map_err(&e)?;
    t.write(tail, &end).map_err(&e)?; t.write(0, &head).map_err(&e)?; t.flush().map_err(&e)?;
    let (mut a, mut z) = (vec![0u8; head.len()], vec![0u8; end.len()]); t.read(0, &mut a).map_err(&e)?; t.read(tail, &mut z).map_err(&e)?;
    if a != head || z != end { return Err(BAD.into()) }
    for e in made.entries.iter().filter(|e| matches!(e.from, Source::Late)) { let mut h = Sha256::new(); read(t, place(e), e.size, j.stop, |b| { h.update(b); Ok(()) })?; if hex(&h.finalize()) != sha(&last[&e.path]) { return Err(BAD.into()) } }
    t.finish().map_err(text("The stick is written, but the system did not notice it yet. Pull it out and plug it in again"))?;
    let _ = std::fs::remove_file(&j.journal);
    (j.tell)(Progress { phase: "done", done: total, total, what: String::new() });
    Ok(())
}

/// Always ten characters.
pub(crate) fn today() -> String { let d = pmtiles::date(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400)); format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]) }
fn day_of(d: &str) -> u64 { let (y, m, d): (i64, i64, i64) = (d[..4].parse().unwrap_or(2026), d[4..6].parse().unwrap_or(1), d[6..].parse().unwrap_or(1)); let y = if m <= 2 { y - 1 } else { y }; let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400)); let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; (era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468) as u64 }

/// Items a preset names, only those the release has.
pub fn preset(r: &Release, id: &str) -> Option<Selection> {
    let p = r.presets.iter().find(|p| p.id == id)?;
    let have: HashSet<&str> = r.items.iter().map(|i| i.id.as_str()).collect();
    Some(Selection { items: p.items.iter().filter(|i| have.contains(i.as_str())).cloned().collect(), regions: vec![], world: true, zoom: p.zoom, saved_mib: p.saved_mib, menu: "grub".into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The lists of a new stick are what an update reads later.
    #[test]
    fn an_update_understands_the_lists() {
        let r: Release = serde_json::from_str(&include_str!("../tests/signed/r1-5.json").replace("\"items\":[]", r#""items":[{"id":"a_2026-01","title":"A","group":"g","size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","url":"u","dest":"docs/zim/a.zim","licence":"l","version":"2026-01"}]"#)).unwrap();
        let e = |p: &str, from| Entry { path: p.into(), size: 3, from };
        let entries = [e("README.txt", Source::Pack(0)), e("docs/zim/a.zim", Source::Item(0)), e("manifest.json", Source::Late), e("SHA256SUMS", Source::Late)];
        let zero = late(&r, &entries, &[], "", "limine", &HashMap::new()); let sums = HashMap::from([("README.txt".to_string(), sha(b"abc")), ("docs/zim/a.zim".to_string(), sha(b"abc"))]); let l = late(&r, &entries, &[], "", "limine", &sums);
        for k in ["manifest.json", "SHA256SUMS"] { assert_eq!(zero[k].len(), l[k].len()); }
        let l = folder::Lists::parse(std::str::from_utf8(&l["SHA256SUMS"]).unwrap(), serde_json::from_slice(&l["manifest.json"]).unwrap()).unwrap();
        assert_eq!((l.versions(), l.menu().as_str(), l.items()[0].title.as_str(), l.sums.len()), (("0.5.0".into(), "0.5.0".into()), "limine", "A", 3)); assert_eq!(l.signed(), r.signed()); assert_eq!(today().len(), 10);
    }
}
