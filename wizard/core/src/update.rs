//! Bring a finished stick up to a newer release, or change what is on it. The person's files are never touched.
//!
//! - The partition with the files is changed through the system's own mounted folder, as ordinary files and without
//!   administrator rights. Writing its exFAT ourselves, as `make` does, would mean understanding whatever is there by now.
//! - The boot partition is written as blocks through the helper, which can reach only that partition.
//! - Order: download and check the base pack on the PC, ask for permission, then what is taken off, programs, documents and
//!   models, and the boot partition last. Until that last step the stick starts PCs as before, and stopping costs nothing. The last
//!   step is short, needs no network, and is the only one in which the stick cannot start a PC.
//! - A new file is written into a staging folder on the stick, read back, and only then takes its place. The lists on the stick
//!   are brought up to date after every document, so a stopped update leaves a stick whose check is right.
//! - Going on needs no memory of the last run: what already has the right content is left as it is.
//! - Only files in the stick's own lists are replaced or deleted, and only if they still have the content they were listed with. They are
//!   read to find that out, large ones too: a minute or two for a large model, little beside its download. They are looked at once more
//!   right before the change, as a download takes long; for files over 64 MiB size and times are enough the second time.
//! - Maps stay as they are: their source keeps no old builds, so there is no signed version to compare with.
//! - Limine keeps a small part outside the boot partition, for PCs without UEFI. It is compared, never written.
use crate::fetch::{STOPPED, sha_file, unpack};
use crate::folder::{self, Here, Lists, Own, Stamp, place};
use crate::gpt::MIB;
use crate::make::{self, BAD, Job, Progress};
use crate::release::{self, Item, Release, Signed};
use crate::target::Target;
use crate::{Res, check, disks, fetch, gpt, helper, hex, pmtiles, text};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::cell::Cell;
use std::cmp::Ordering;
use std::fs::{self, File};
use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::SeqCst;

const MARGIN: u64 = 64 * MIB; // for the file system itself and the unused ends of the last blocks
const LARGE: u64 = 64 * MIB;
const CHUNK: usize = 4 << 20;
const GONE: &str = "The stick is not in its place any more, or another drive is there now. Nothing more was written. Plug the stick in again and start the update once more: it goes on from where it was.";

/// What is on a mounted DDayOS stick.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Found {
    /// Empty: not known, or the last update did not finish.
    pub version: String,
    /// The day it was made or last updated, or empty.
    pub made: String,
    pub items: Vec<Have>, pub maps: Vec<HaveMap>, pub free: u64,
    /// "grub" or "limine", or empty when the lists do not say.
    pub menu: String,
    pub folder: String,
    /// Which release it came from last. An unfinished update counts already.
    #[serde(default)] pub signed: Signed,
    /// Programs and pages that are not on the stick although they should be. The plan brings them back.
    #[serde(default)] pub lost: Vec<String>,
    /// Not filled by `look`, as it takes reading everything: `look_on` does it, from the report of a check. The plan then says that these files are
    /// replaced, and a yes to the plan is a yes to that.
    #[serde(default)] pub damaged: Vec<String>,
    /// Files that a check called damaged and that somebody touched since. They are not in `damaged`: nobody knows what is in them now.
    /// One that was deleted is in neither: it is missing, and the plan brings it back.
    #[serde(default)] pub changed: Vec<String>,
    /// An update did not finish and left something behind, and how many bytes of downloads wait there; `free` counts them as free. Then a plan is worth
    /// running even if nothing in it changes: it tidies up. `begun` alone does not say this, as it can be an empty list.
    #[serde(default)] pub unfinished: bool, #[serde(default)] pub waiting: u64,
    /// Which stick this is and what is on it (`folder::mark`), its volume alone, and serial number and size of the drive. The plan keeps the first and
    /// the last, and is carried out only where they still fit.
    #[serde(default)] pub mark: String, #[serde(default)] pub volume: String, #[serde(default)] pub drive: String,
}
/// A document or a model. Size 0: it is listed, but the file is not there.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Have { pub id: String, pub title: String, pub version: String, pub size: u64, /** where it is on the stick */ #[serde(default)] pub dest: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct HaveMap { pub title: String, pub date: String, pub size: u64 }

/// One line of the plan. `kind`: "add", "replace", "remove", "boot", "programs" or "keep". `id`: an item, "programs" or "boot".
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub kind: String, pub id: String, pub title: String,
    /// Versions. Empty: nothing there before or afterwards, or not known.
    pub from: String, pub to: String,
    pub download: u64,
    /// Free space that must be there while it is done.
    pub needs: u64,
    /// No room for old and new together: the old one is deleted before the new one is downloaded.
    pub delete_first: bool,
    /// Files on the stick that are not as they were put there, and that this change replaces or deletes even so. The title says it too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub damaged: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct UpdatePlan {
    /// In the order in which they are done.
    pub changes: Vec<Change>, pub download: u64,
    /// Free bytes afterwards, roughly: programs count as no larger than before.
    pub room_after: i64,
    /// Why this cannot be done. Empty when it can.
    pub problem: String,
    /// `Found.mark` and `Found.drive` of the stick it was made for.
    #[serde(default)] pub mark: String, #[serde(default)] pub drive: String,
}
const OTHER: &str = "The stick is not the one this plan was made for, or something on it changed since then. Look at the stick again and make a new plan. Nothing was changed.";

/// `look`, for a drive that the person has chosen. `stick`: that drive, or one with an empty id in tests. `checked`: the report of a check of it. A file
/// that it calls damaged counts as damaged only if it is still that very file.
pub fn look_on(folder: &Path, stick: &disks::Stick, checked: Option<&check::Report>) -> Res<Found> {
    let mut f = look(folder)?; f.drive = drive(stick); same_drive(stick, folder)?; // after looking: what was looked at is on this drive
    if let Some(r) = checked { let root = folder::root(folder)?;
        let (same, other): (Vec<&String>, Vec<&String>) = r.damaged.iter().partition(|d| { let n = check::name(d); r.volume == f.volume && r.stamps.get(n).is_some_and(|s| *s == folder::touched(&root, n)) });
        f.damaged = same.into_iter().cloned().collect(); f.changed = other.into_iter().map(|d| check::name(d).to_string()).filter(|n| folder::touched(&root, n) != "nothing").collect(); }
    Ok(f)
}
fn drive(s: &disks::Stick) -> String { if s.serial.is_empty() { String::new() } else { format!("{} {}", s.serial, s.size) } }
/// Is exactly this drive still there, with this folder on it? One with an empty id is not looked for.
pub fn same_drive(stick: &disks::Stick, folder: &Path) -> Res<disks::Stick> {
    if stick.id.is_empty() { return Ok(stick.clone()) }
    let now = disks::list()?.into_iter().find(|s| s.id == stick.id && s.serial == stick.serial && s.size == stick.size).ok_or("The stick is not in its place any more. Plug it in, then choose it again. Nothing was changed.")?;
    if now.folder.is_empty() || !disks::same_folder(now.folder.as_ref(), folder) { return Err("The files are not on that stick, or it has another drive letter or folder now. Choose the stick again. Nothing was changed.".into()) }
    Ok(now)
}

pub fn look(folder: &Path) -> Res<Found> {
    let root = folder::root(folder)?;
    let l = Lists::read(&root)?;
    let size = |n: &str| match place(&root, n) { Ok((_, Here::File(s))) => s, _ => 0 };
    let (p, b) = l.versions();
    let mut items: Vec<Have> = l.items().into_iter().map(|i| Have { size: size(&i.dest), id: i.id, title: i.title, version: i.version, dest: i.dest }).collect();
    let mut lost: Vec<String> = l.programs().into_iter().filter(|n| fs::symlink_metadata(n.split('/').fold(root.clone(), |p, x| p.join(x))).is_err_and(|e| e.kind() == ErrorKind::NotFound)).collect();
    // left out last time, because something was in the way: now there is room for it
    for i in l.left() { if matches!(place(&root, &i.dest), Ok((_, Here::Nothing))) { if i.id == "programs" { lost.push(i.dest) } else if !items.iter().any(|h| h.id == i.id) { items.push(Have { id: i.id, title: i.title, version: i.version, size: 0, dest: i.dest }) } } }
    let made = l.manifest["made"].as_str().filter(|d| release::is_day(d)).unwrap_or("").to_string();
    Ok(Found { version: if p.is_empty() || b.is_empty() { String::new() } else if order(&p, &b) == Some(Ordering::Less) { p } else { b }, made,
        items, lost, damaged: vec![],
        maps: l.maps().into_iter().map(|(title, date, file)| HaveMap { title, date, size: size(&file) }).collect(),
        free: folder::free(&root)? + folder::waiting(&root), menu: l.menu(), folder: folder.display().to_string(), signed: l.signed(), changed: vec![], unfinished: folder::unfinished(&root), waiting: folder::waiting(&root), mark: folder::mark(&root, &l), volume: folder::volume(&root), drive: String::new() })
}
/// What an update that did not finish was to put on this stick. Empty when there is none.
pub fn begun(folder: &Path) -> Vec<String> {
    let Ok(root) = folder::root(folder) else { return vec![] };
    if !folder::begun(&root) { return vec![] }
    Lists::read(&root).map(|l| l.manifest["update"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Which version is newer? None when one of them is not made of numbers.
fn order(a: &str, b: &str) -> Option<Ordering> {
    let n = |s: &str| s.trim_start_matches('v').split(['-', '+']).next()?.split('.').map(|x| x.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    let (mut a, mut b) = (n(a)?, n(b)?); let k = a.len().max(b.len()); a.resize(k, 0); b.resize(k, 0); Some(a.cmp(&b))
}
/// Why this release would be a step back for this stick. The number of the key notice counts first: a thief of an old key can sign
/// any serial, and must not keep the stick from honest releases after the key was changed.
fn way_back(f: &Found, r: &Release) -> Option<String> {
    let (s, now) = (&f.signed, r.signed());
    let what = if f.version.is_empty() { "This stick".to_string() } else { format!("This stick has DDayOS {} and", f.version) };
    if s.serial == 0 || s.key.notice == now.key.notice && s.key.key != now.key.key { // nothing to compare but the version
        return (order(&f.version, &r.version) == Some(Ordering::Greater)).then(|| format!("This stick has DDayOS {}, which is newer than the release this wizard found ({}). Nothing needs to be done.", f.version, r.version))
    }
    if s.key.notice > now.key.notice { return Some(format!("{what} was made or updated with a newer signing key of the project than this wizard knows. Get the newest wizard from the project page. Nothing was changed.")) }
    (s.key.notice == now.key.notice && s.serial > now.serial).then(|| format!("{what} is from release number {}, which is newer than the one this wizard found (DDayOS {}, number {}). Nothing needs to be done.", s.serial, r.version, now.serial))
}
/// Names of documents end with their month. Without it, old and new have the same name.
fn family(id: &str) -> &str {
    let b = id.as_bytes(); let n = if b.last().is_some_and(|c| c.is_ascii_lowercase()) { b.len() - 1 } else { b.len() };
    let is = |t: &[u8]| t.len() == 8 && (t[0] == b'_' || t[0] == b'-') && t[5] == b'-' && [1, 2, 3, 4, 6, 7].iter().all(|i| t[*i].is_ascii_digit());
    if n > 8 && is(&b[n - 8..n]) { &id[..n - 8] } else { id }
}
const BROKEN: &str = " (the one on the stick is damaged or was changed)";
fn linked(i: &Item) -> bool { i.dest.starts_with("docs/html/") }
/// The first names of a list.
fn some(l: &[&str]) -> String { format!("{}{}", l[..l.len().min(5)].join(", "), if l.len() > 5 { format!(" and {} more", l.len() - 5) } else { String::new() }) }
fn gb(n: u64) -> String { format!("{:.1} GB", n.div_ceil(100_000_000).max(1) as f64 / 10.0) }

/// `wanted`: the items that should be on the stick afterwards. The id of an older edition on the stick stands for the edition in this release.
/// An item that this release does not have can stay, but not come.
pub fn plan(found: &Found, release: &Release, wanted: &[String]) -> Res<UpdatePlan> {
    let r = release;
    if let Some(problem) = way_back(found, r) { return Ok(UpdatePlan { problem, room_after: found.free as i64, ..Default::default() }) }
    let (mut want, mut stay): (Vec<&Item>, Vec<&Have>) = (vec![], vec![]);
    for w in wanted {
        let have = found.items.iter().find(|h| h.id == *w);
        if let Some(i) = r.items.iter().find(|i| i.id == *w).or_else(|| have.and_then(|h| r.items.iter().find(|i| family(&i.id) == family(&h.id)))) { if !want.iter().any(|x| x.id == i.id) { want.push(i) } }
        else if let Some(h) = have { if !stay.iter().any(|x| x.id == h.id) { stay.push(h) } }
        else { return Err(format!("This release has no {w}.")) }
    }
    let same = |a: &str, b: &str| !a.is_empty() && folder::fold(a) == folder::fold(b);
    let twice = want.iter().enumerate().find_map(|(k, a)| want[k + 1..].iter().find(|b| same(&a.dest, &b.dest)).map(|b| (a, b)));
    if let Some((a, b)) = twice { return Ok(UpdatePlan { problem: format!("This release has “{}” and “{}” for one place on the stick. Take one of them off the list.", a.title, b.title), room_after: found.free as i64, ..Default::default() }) }
    // what a check has found: its names may have a reason behind them
    let bad: Vec<&str> = found.damaged.iter().map(|d| check::name(d)).collect();
    let is_bad = |h: &Have| bad.iter().any(|b| same(b, &h.dest));
    let its = |h: &Have| if is_bad(h) { vec![h.dest.clone()] } else { vec![] };
    // a document cannot stay where another one is to be
    let needed = |h: &Have| want.iter().find(|i| i.id != h.id && same(&i.dest, &h.dest)).copied();
    stay.retain(|h| needed(h).is_none());
    let mut used: Vec<&str> = stay.iter().map(|h| h.id.as_str()).collect();
    let (mut swap, mut add, mut keep) = (vec![], vec![], vec![]);
    for i in &want {
        let h = found.items.iter().find(|h| h.id == i.id).or_else(|| found.items.iter().find(|h| !want.iter().any(|w| w.id == h.id) && !used.contains(&h.id.as_str()) && family(&h.id) == family(&i.id))).or_else(|| found.items.iter().find(|h| !want.iter().any(|w| w.id == h.id) && !used.contains(&h.id.as_str()) && same(&h.dest, &i.dest)));
        if let Some(h) = h { used.push(&h.id); }
        match h { Some(h) if h.size > 0 => if h.id == i.id && h.version == i.version && h.size == i.size && !is_bad(h) && needed(h).is_none() { keep.push((*i, h)) } else { swap.push((*i, h)) }, _ => add.push(*i) }
    }
    let line = |kind: &str, id: &str, title: &str, from: &str, to: &str, download: u64| Change { kind: kind.into(), id: id.into(), title: title.into(), from: from.into(), to: to.into(), download, ..Default::default() };
    let mut out = vec![];
    let mut room = found.free;
    let gone: Vec<&Have> = found.items.iter().filter(|h| !used.contains(&h.id.as_str())).collect();
    for h in &gone { room += h.size; out.push(Change { damaged: its(h), ..line("remove", &h.id, &format!("{}{}", h.title, if let Some(i) = needed(h) { format!(" (its place is needed for “{}”)", i.title) } else if is_bad(h) { BROKEN.into() } else { String::new() }), &h.version, "", 0) }); }
    // the start pages link to some of the documents, so they change with them
    let pages = add.iter().any(|i| linked(i)) || swap.iter().any(|(i, h)| linked(i) && i.id != h.id) || gone.iter().any(|h| r.items.iter().any(|i| i.id == h.id && linked(i)));
    let new = found.version != r.version;
    let from = if found.version.is_empty() { "" } else { &found.version };
    let broken: Vec<String> = bad.iter().filter(|b| !found.items.iter().any(|h| same(b, &h.dest)) && folder::is_program(&folder::fold(b))).map(|b| b.to_string()).collect();
    let mut title = "Programs, pages and emergency cards".to_string();
    let files = |n: usize| if n == 1 { "1 file".to_string() } else { format!("{n} files") };
    if !new && !found.lost.is_empty() { title += &format!(" ({} missing)", files(found.lost.len())); }
    if !broken.is_empty() { title += &format!(" (replaces {} that {} damaged or changed)", files(broken.len()), if broken.len() == 1 { "is" } else { "are" }); }
    let programs = new || pages || !found.lost.is_empty() || !broken.is_empty();
    if programs {
        let beside = room >= r.pack.raw_size + MARGIN;
        out.push(Change { needs: if beside { r.pack.raw_size } else { 0 }, delete_first: !beside, damaged: broken, ..line("programs", "programs", &title, from, &r.version, r.pack.size()) });
    } else { keep.sort_by_key(|k| &k.0.id); }
    // what frees space first, what needs the most last
    swap.sort_by_key(|(i, h)| (i.size as i128 - h.size as i128, &i.id)); add.sort_by_key(|i| (i.size, &i.id));
    let mut after = room as i128;
    for (i, h) in &swap {
        let beside = after >= (i.size + MARGIN) as i128;
        out.push(Change { needs: if beside { i.size } else { i.size.saturating_sub(h.size) }, delete_first: !beside, damaged: its(h), ..line("replace", &i.id, &format!("{}{}{}", i.title, if h.id != i.id && family(&h.id) != family(&i.id) { format!(" (takes the place of “{}”)", h.title) } else { String::new() }, if is_bad(h) { BROKEN } else { "" }), &h.version, &i.version, i.size) });
        after += h.size as i128 - i.size as i128;
    }
    for i in &add { after -= i.size as i128; out.push(Change { needs: i.size, ..line("add", &i.id, &i.title, "", &i.version, i.size) }); }
    for (i, h) in &keep { out.push(line("keep", &i.id, &i.title, &h.version, &i.version, 0)); }
    for h in &stay { out.push(line("keep", &h.id, &format!("{}{}", h.title, if is_bad(h) { " (damaged or changed, and this release does not have it)" } else { "" }), &h.version, "", 0)); }
    if !programs { out.push(line("keep", "programs", "Programs, pages and emergency cards", from, &r.version, 0)); }
    out.push(line(if new { "boot" } else { "keep" }, "boot", "The system that starts from the stick", from, &r.version, if new { r.boot.size() } else { 0 }));
    let grows = !swap.is_empty() || !add.is_empty();
    let problem = if grows && after < MARGIN as i128 { format!("There is not enough room on the stick: {} too little. Take something off the list, or move some of your own files away from the stick.", gb((MARGIN as i128 - after) as u64)) } else { String::new() };
    Ok(UpdatePlan { download: out.iter().map(|c| c.download).sum(), changes: out, room_after: after as i64, problem, mark: found.mark.clone(), drive: found.drive.clone() })
}

/// Do what the plan says. `stick`: the drive the folder is on, or one with an empty id to leave the boot partition alone.
/// To repair a stick, the kinds of "programs" and "boot" may be set by hand in the plan. Besides the phases of `make` there is "note":
/// a sentence for the person, about something that was not done.
pub fn run(job: &Job, plan: &UpdatePlan, folder: &Path, stick: &disks::Stick) -> Res<()> {
    let open = || -> Res<Option<Boot>> {
        if stick.id.is_empty() { return Ok(None) }
        let now = same_drive(stick, folder)?; if !now.problem.is_empty() { return Err(format!("{} Nothing was changed.", now.problem)) }
        (job.tell)(Progress { phase: "ask", done: 0, total: 0, what: "Waiting for your permission to write to the boot partition of the stick".into() });
        helper::open_boot(&now, true).map(|(t, limine)| Some(Boot { t: Box::new(t), limine }))
    };
    // whatever the plan holds: it may not touch the files of another drive either
    if !plan.drive.is_empty() && plan.drive != drive(stick) { return Err(OTHER.into()) }
    same_drive(stick, folder)?;
    run_on(job, plan, folder, &open)
}
/// The boot partition, place 0 at its start, and `gpt::limine_mark` of the stick.
pub struct Boot { pub t: Box<dyn Target>, pub limine: String }

struct Run<'a> { j: &'a Job<'a>, root: PathBuf, stick: &'a folder::Volume, lists: Lists, /** ids that are on the stick afterwards */ ids: Vec<String>, /** files that are not as they were put there, and may be replaced even so: folded names, and which files they were when the update began */ agreed: HashMap<String, (Stamp, Option<String>)>, /** programs may be replaced one by one */ one_by_one: bool, done: Cell<u64>, total: Cell<u64> }
/// What to do with the place of a file of ours.
#[derive(Debug, PartialEq)]
enum Do { /** what was there when it was looked at: nothing, or a file of ours */ Write(Option<Stamp>), /** it is there and right */ Keep, /** something that is not ours, or was changed */ Leave }

/// `run`, with the way to the boot partition given: the helper, or an ordinary file in tests.
pub fn run_on(job: &Job, plan: &UpdatePlan, folder: &Path, open: &dyn Fn() -> Res<Option<Boot>>) -> Res<()> {
    if !plan.problem.is_empty() { return Err(plan.problem.clone()) }
    let root = folder::root(folder)?;
    let stick = folder::Volume::of(&root)?; // before anything is read from it: from here on it is this one or none
    work(job, plan, root, &stick, open).map_err(|e| if e != STOPPED && !stick.still() { GONE.into() } else { e }) // a stick that was pulled out fails in many ways
}
fn work(job: &Job, plan: &UpdatePlan, root: PathBuf, stick: &folder::Volume, open: &dyn Fn() -> Res<Option<Boot>>) -> Res<()> {
    let (j, r) = (job, job.release);
    // A yes was given to this plan, for this stick as it was then. Anything else needs a new plan. It is made again even so, and may only do less.
    let damaged: Vec<String> = plan.changes.iter().flat_map(|c| c.damaged.clone()).collect();
    let found = Found { damaged: damaged.clone(), ..look(&root)? };
    if plan.mark.is_empty() || plan.mark != found.mark { return Err(OTHER.into()) }
    let kind = |id: &str| plan.changes.iter().find(|c| c.id == id).map_or("", |c| c.kind.as_str());
    let wanted: Vec<String> = plan.changes.iter().filter(|c| ["add", "replace", "keep"].contains(&c.kind.as_str()) && c.id != "programs" && c.id != "boot").map(|c| c.id.clone()).collect();
    let mut now = self::plan(&found, r, &wanted)?;
    if !now.problem.is_empty() { return Err(now.problem) }
    let less = "The stick has less room now than when the plan was made. Make the plan again. Nothing was changed.";
    for c in now.changes.iter().filter(|c| c.id != "programs" && c.id != "boot") {
        let same = plan.changes.iter().find(|p| p.id == c.id);
        let agreed = match c.kind.as_str() { "remove" => same.is_some_and(|p| p.kind == "remove") || plan.changes.iter().any(|p| p.kind == "replace" && family(&p.id) == family(&c.id)), "replace" | "add" => same.is_some_and(|p| p.to == c.to), _ => true };
        if !agreed { return Err("The stick or the release is not the one this plan was made for. Look at the stick again and make a new plan. Nothing was changed.".into()) }
        if c.delete_first && same.is_none_or(|p| !p.delete_first) { return Err(less.into()) }
    }
    let programs = now.changes.iter().find(|c| c.id == "programs").cloned().unwrap_or_default();
    let (do_programs, do_boot) = (kind("programs") == "programs", kind("boot") == "boot");
    let one_by_one = plan.changes.iter().any(|c| c.id == "programs" && c.delete_first);
    if do_programs && programs.delete_first && !one_by_one { return Err(less.into()) }
    let ids = now.changes.iter().filter(|c| c.kind != "remove").map(|c| c.id.clone()).collect();
    now.changes.retain(|c| ["add", "replace", "remove"].contains(&c.kind.as_str()));
    let nothing = now.changes.is_empty() && !do_programs && !do_boot;
    let mut w = Run { j, lists: Lists::read(&root)?, root, stick, ids, agreed: HashMap::new(), one_by_one, done: Cell::new(0), total: Cell::new(0) };
    if nothing { if folder::begun(&w.root) { w.settle()?; w.close()?; } if folder::unfinished(&w.root) { w.here()?; folder::end_stage(&w.root)?; } (j.tell)(Progress { phase: "done", done: 0, total: 0, what: String::new() }); return Ok(()) }
    for n in &damaged { w.agree(n)?; }

    // ---- on the PC only
    let mut blobs = vec![]; if do_programs { blobs.push(&r.pack) } if do_boot { blobs.push(&r.boot) }
    let mut files = make::fetch_base(j, &blobs)?;
    let boot_files = if do_boot { files.pop().unwrap_or_default() } else { vec![] };
    let tar = if do_programs { make::unpack_programs(r, files.pop().unwrap_or_default())? } else { vec![] };
    let (list, stage2) = make::list_programs(r, &tar)?;
    if do_boot { w.tell("base", "Checking the DDayOS system"); let mut h = Sha256::new(); let n = image(j, &boot_files, &mut |b| { h.update(b); Ok(()) })?; if n != r.boot.raw_size || hex(&h.finalize()) != r.boot.raw_sha256 { return Err("The base pack is damaged. Nothing was changed.".into()) } }
    let boot = if do_boot { open()? } else { None };
    let menu = match &boot {
        Some(b) => {
            if b.t.size() < r.boot_mib * MIB || b.t.size() < r.boot.raw_size.next_multiple_of(4096) { return Err("The boot partition of this stick is too small for this release. Make the stick new; copy my-files to another place first. Nothing was changed.".into()) }
            let m = if w.lists.menu().is_empty() { w.tell("base", "Looking for the boot menu setting"); w.menu_on(&*b.t)? } else { w.lists.menu() };
            if m.is_empty() { w.note("The stick does not say which boot menu it uses. It gets GRUB, the default."); "grub".to_string() } else { m }
        }
        None => String::new(),
    };
    if w.stopped() { return Err(STOPPED.into()) }

    // some publishers refuse programs now and then: this is found out before anything links to the document
    let mut refused = vec![];
    for c in &now.changes { if c.kind != "remove" && let Some(i) = r.items.iter().find(|i| i.id == c.id && i.optional) && j.net.refused(&i.url, j.stop) {
        w.halt()?; w.note(&format!("“{}” could not be had from its publisher now. It was left out.", i.title)); refused.push((c.id.clone(), c.kind == "add")); } }
    now.changes.retain(|c| !refused.iter().any(|r| r.0 == c.id));
    if w.stopped() { return Err(STOPPED.into()) }

    // ---- the partition with the files
    let mut texts: Vec<(String, Cow<[u8]>)> = vec![];
    if do_programs {
        let ids: Vec<&str> = plan.changes.iter().filter(|c| c.kind != "remove" && !refused.iter().any(|r| r.1 && r.0 == c.id)).map(|c| c.id.as_str()).collect();
        let out: Vec<&str> = r.items.iter().filter(|i| linked(i) && !ids.contains(&i.id.as_str())).filter_map(|i| i.dest.rsplit('/').next()).collect();
        for (n, at, size) in &list {
            if !folder::good_name(n) || folder::fold(n).ends_with(".zim") { return Err(format!("The base pack has an odd file: {n}. Nothing was changed.")) }
            if folder::LATE.contains(&n.as_str()) || n.starts_with("docs/maps/") { continue }
            let b = &tar[*at..*at + *size as usize]; texts.push((n.clone(), if make::PAGES.contains(&n.as_str()) { make::trim_page(b, &out)?.into() } else { b.into() }));
        }
    }
    let items: Vec<(&Change, &Item)> = now.changes.iter().filter(|c| c.kind != "remove").map(|c| r.items.iter().find(|i| i.id == c.id).map(|i| (c, i)).ok_or("The plan does not fit to the release.")).collect::<Result<_, _>>()?;
    if let Some((_, i)) = items.iter().find(|(_, i)| !folder::good_name(&i.dest)) { return Err(format!("The release has an odd place for {}. Nothing was changed.", i.title)) }
    let sums: Vec<String> = texts.iter().map(|t| hex(&Sha256::digest(&t.1))).collect();
    let needed: Vec<PathBuf> = texts.iter().zip(&sums).map(|(t, s)| folder::staged(&w.root, &t.0, s)).chain(items.iter().map(|(_, i)| folder::staged(&w.root, &i.dest, &i.sha256))).collect();
    // The download may have taken an hour. Is it still the same stick, and is it as it was?
    w.halt()?;
    if Lists::read(&w.root)? != w.lists { return Err("Another program changed the lists on this stick meanwhile. Nothing was changed. Look at the stick again, then start the update once more.".into()) }
    folder::begin_stage(&w.root, &|p| needed.iter().any(|n| n == p))?;
    w.settle()?;
    w.lists.manifest["update"] = json!(wanted); w.lists.manifest["signed"] = json!(r.signed());
    if !w.lists.manifest["boot"].is_object() { let v = w.lists.versions().1; w.lists.manifest["boot"] = json!({"version": v}); } // from here on programs and boot partition may differ
    if do_programs && w.lists.versions().0 == r.version { w.lists.manifest["release"] = json!(""); } // a repair that stops is to be done again
    w.save()?;
    w.total.set(items.iter().map(|(_, i)| i.size).sum::<u64>() + texts.iter().map(|t| t.1.len() as u64).sum::<u64>());
    for c in now.changes.iter().filter(|c| c.kind == "remove") { w.halt()?; w.take_off(&c.id, &c.title)?; w.save()?; }
    if do_programs { w.programs(&texts, &sums)?; w.lists.manifest["release"] = json!(r.version); w.lists.manifest["built_from"] = json!(format!("DDayOS release {}, with the wizard", r.version)); w.save()?; }
    for (c, i) in &items { w.halt()?; w.item(i, c.delete_first)?; }
    w.lists.manifest["made"] = json!(make::today()); w.save()?;

    // ---- the boot partition, last
    if let Some(b) = &boot {
        if menu == "limine" { let code: Vec<u8> = (0..r.limine.mbr.len() / 2).filter_map(|i| u8::from_str_radix(r.limine.mbr.get(2 * i..2 * i + 2)?, 16).ok()).collect();
            if !b.limine.is_empty() && do_programs && gpt::limine_mark(&code, &stage2) != b.limine { w.note("This release has another version of the Limine menu. A small part of it lies outside the boot partition and is not changed by an update. PCs without UEFI, from before about 2012, may not start from this stick any more. If you need them, make the stick new."); } }
        w.halt()?;
        w.lists.manifest["menu"] = json!(menu); w.lists.manifest["boot"] = json!({"version": "", "writing": r.version}); w.save()?;
        w.boot(&*b.t, &boot_files, &menu)?;
        w.lists.manifest["boot"] = folder::boot_note(r); w.save()?;
        b.t.finish().map_err(text("The boot partition is written, but the system did not notice it yet. Pull the stick out and plug it in again"))?;
    } else if do_boot || kind("boot") == "keep" && w.lists.versions().1 != r.version {
        w.note("The boot partition was left as it was. Files on the stick are up to date, but a PC started from it runs the older system.");
    }
    let lost: Vec<&str> = w.lists.sums.values().filter(|s| !matches!(place(&w.root, &s.0), Ok((_, Here::File(_))))).map(|s| s.0.as_str()).collect();
    if !lost.is_empty() { w.note(&format!("These files are listed but not on the stick: {}.", some(&lost))); }
    w.close()?;
    w.here()?; folder::end_stage(&w.root)?;
    (j.tell)(Progress { phase: "done", done: w.total.get(), total: w.total.get(), what: String::new() });
    Ok(())
}

/// The unpacked boot image, piece by piece.
fn image(j: &Job, files: &[PathBuf], f: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<u64> {
    let mut from = unpack(files.to_vec())?; let (mut b, mut sum) = (vec![0u8; CHUNK], 0u64);
    loop {
        if j.stop.load(SeqCst) { return Err(STOPPED.into()) }
        let mut n = 0; while n < CHUNK { let k = from.read(&mut b[n..]).map_err(text("The base pack could not be unpacked"))?; if k == 0 { break } n += k; }
        if n == 0 { return Ok(sum) }
        sum += n as u64; if sum > j.release.boot.raw_size { return Err("The base pack is damaged.".into()) }
        f(&b[..n])?;
    }
}

impl Run<'_> {
    fn stopped(&self) -> bool { self.j.stop.load(SeqCst) }
    /// The last run may have been cut off right after a file took its place. What is really there goes into the lists first: the next steps may not
    /// touch that file at all, and this release may not know it.
    fn settle(&mut self) -> Res<()> {
        for (name, sums) in self.lists.next.values().cloned().collect::<Vec<_>>() { let (p, Here::File(n)) = place(&self.root, &name)? else { continue };
            if let Some(h) = self.content(&p, &name, n)? && sums.contains(&h) && self.lists.sha(&name) != Some(h.as_str()) { self.lists.arrived(&name, &h, n); } }
        Ok(())
    }
    /// Nothing is under way any more.
    fn close(&mut self) -> Res<()> { if let Some(m) = self.lists.manifest.as_object_mut() { m.shift_remove("update"); m.shift_remove("coming"); } self.lists.next.clear(); self.save() }
    /// Call it right before every change: may it go on, and is it still the same stick?
    fn halt(&self) -> Res<()> { if self.stopped() { Err(STOPPED.into()) } else { self.here() } }
    fn here(&self) -> Res<()> { if self.stick.still() { Ok(()) } else { Err(GONE.into()) } }
    fn save(&mut self) -> Res<()> { self.here()?; self.lists.save(&self.root) }
    fn tell(&self, phase: &'static str, what: &str) { (self.j.tell)(Progress { phase, done: 0, total: 0, what: what.into() }) }
    fn note(&self, what: &str) { self.tell("note", what) }
    fn step(&self, n: u64, what: &str) { self.done.set(self.done.get() + n); (self.j.tell)(Progress { phase: "update", done: self.done.get().min(self.total.get()), total: self.total.get(), what: what.into() }) }

    /// A part that is not right goes away, if this is still the same stick.
    fn throw(&self, part: &Path) -> Res<()> { self.here()?; folder::rm(part).map_err(text("Writing to the stick failed")) }

    /// Checksum of a file that may be replaced or deleted. For a large one the person sees what takes so long.
    fn sha(&self, p: &Path, name: &str, size: u64) -> Res<String> {
        if size <= LARGE { return sha_file(p, self.j.stop) }
        let mut n = 0; folder::sha_cold(p, self.j.stop, &mut |k| { n += k; self.step(0, &format!("{name}: looking whether it was changed, before it is replaced or deleted ({}%)", (n * 100 / size).min(100))) })
    }
    /// Could a file of this size be the one that was listed? `listed`: the size in the lists, where they say it.
    fn may_be_ours(&self, name: &str, size: u64, listed: Option<u64>) -> bool { self.lists.next.contains_key(&folder::fold(name)) || self.lists.sha(name).is_some() && listed.is_none_or(|l| l == size) }
    /// The checksum of what is there. None: it cannot be read.
    fn content(&self, p: &Path, name: &str, size: u64) -> Res<Option<String>> { match self.sha(p, name, size) { Ok(h) => Ok(Some(h)), Err(_) => { self.halt()?; Ok(None) } } }
    /// The person knows that this file is not as it was put there, and said yes to replacing it. The yes is for the file that is there now.
    fn agree(&mut self, name: &str) -> Res<()> {
        let (p, Here::File(n)) = place(&self.root, name)? else { return Ok(()) };
        if let Some(s) = folder::stamp(&p) { let sha = self.content(&p, name, n)?; self.agreed.insert(folder::fold(name), (s, sha)); } Ok(())
    }
    /// Is this still the very file that the yes was for? Touched by nobody, or at least with the same size, time and content.
    fn agreed(&self, name: &str, p: &Path) -> Res<bool> {
        let (Some((was, sha)), Some(now)) = (self.agreed.get(&folder::fold(name)), folder::stamp(p)) else { return Ok(false) };
        Ok(now == *was || now.size_and_time(was) && self.content(p, name, now.size)? == *sha)
    }
    /// What to do with the place of a new file.
    fn decide(&self, name: &str, sha: &str, size: u64, listed: Option<u64>) -> Res<Do> {
        let (p, here) = place(&self.root, name)?;
        let n = match here { Here::Nothing => return Ok(Do::Write(None)), Here::Other => return Ok(Do::Leave), Here::File(n) => n };
        let seen = folder::stamp(&p);
        if n != size && self.agreed(name, &p)? { return Ok(Do::Write(seen)) }
        if n != size && !self.may_be_ours(name, n, listed) { return Ok(Do::Leave) }
        Ok(match self.content(&p, name, n)? { Some(h) if h == sha => Do::Keep, Some(h) if self.lists.allows(name, &h) => Do::Write(seen), _ if self.agreed(name, &p)? => Do::Write(seen), _ => Do::Leave })
    }
    /// `decide` once more, right before the change. `quick`: also a small file is not read again if nobody touched it since `seen`.
    fn again(&self, name: &str, sha: &str, size: u64, listed: Option<u64>, seen: &Option<Stamp>, quick: bool) -> Res<Do> {
        self.here()?;
        let (p, here) = place(&self.root, name)?;
        match here { Here::Nothing => Ok(Do::Write(None)), Here::File(n) if (quick || n > LARGE) && seen.is_some() && folder::stamp(&p) == *seen => Ok(Do::Write(seen.clone())), _ => self.decide(name, sha, size, listed) }
    }
    /// Delete a file if it is still ours. `seen`: it was read already, and looked like this then. False: it was left where it is.
    fn delete(&self, name: &str, listed: Option<u64>, seen: &Option<Stamp>) -> Res<bool> {
        let (p, here) = place(&self.root, name)?;
        let n = match here { Here::Nothing => { self.here()?; folder::remove(&self.root, name)?; return Ok(true) } /* perhaps an empty folder is left */ Here::Other => return Ok(false), Here::File(n) => n };
        let now = folder::stamp(&p);
        let known = n > LARGE && now.is_some() && now == *seen || self.agreed(name, &p)?;
        if !known && !(self.may_be_ours(name, n, listed) && self.content(&p, name, n)?.is_some_and(|h| self.lists.allows(name, &h))) { return Ok(false) }
        if !matches!((folder::stamp(&p), &now), (Some(a), Some(b)) if a.but_for_number(b)) { return Ok(false) } // touched while it was read
        self.here()?; folder::remove(&self.root, name)?; Ok(true)
    }
    fn left(&self, name: &str) { self.note(&if self.lists.sha(name).is_some() { format!("{name} is not as it was put on the stick, so it was left alone. If you did not change it, it is damaged: delete it and start the update again.") } else { format!("There is a file of yours in the place of a new file: {name}. It was left alone, and the new one was left out. Move yours to my-files and start the update again.") }) }
    fn left_behind(&self, name: &str) { self.note(&format!("{name} is not needed any more, but it is not as it was put on the stick, so it was not deleted. It counts as your own file from now on. Delete it yourself if you do not want it.")) }
    /// The right content, but no update of ours put it there.
    fn not_ours(&self, name: &str, sha: &str) -> bool { self.lists.sha(name).is_none() && !self.lists.allows(name, sha) }
    fn taken_over(&self, names: &[&str]) { if !names.is_empty() { self.note(&format!("On the stick already, with exactly the content of the new files: {}. From now on this belongs to DDayOS, so a later update may replace or delete it. If you want to keep it, put a copy into my-files.", some(names))) } }
    fn own(&self, id: &str) -> Option<Own> { self.lists.items().into_iter().find(|i| i.id == id) }

    fn take_off(&mut self, id: &str, title: &str) -> Res<()> {
        self.step(0, title);
        let Some(o) = self.own(id) else { self.lists.drop_item(id); return Ok(()) };
        // a changed file is the person's from now on: it stays, and is not listed any more
        if !self.delete(&o.dest, Some(o.size), &None)? { self.left_behind(&o.dest); }
        self.lists.forget(&o.dest); self.lists.drop_item(id); Ok(())
    }
    /// Move a checked file into its place.
    fn put(&self, staged: &Path, name: &str) -> Res<()> {
        self.here()?; let (p, here) = place(&self.root, name)?; if let Here::Other = here { return Err(format!("Something is in the way of {name}. It was left alone.")) }
        folder::make_parent(&p)?;
        folder::mv(staged, &p).map_err(|e| folder::busy(name, &e))?; if let Some(d) = p.parent() { folder::settle(d); } Ok(())
    }

    fn left_program(&mut self, n: &str) { self.left(n); if self.lists.sha(n).is_none() { self.lists.leave("programs", "", "", n); } }
    /// Is there room for so many bytes more? If not, parts of other documents that wait in the staging folder go; they are only downloads.
    fn make_room(&self, need: u64, what: &str, keep: &dyn Fn(&Path) -> bool) -> Res<()> {
        let free = folder::free(&self.root)?; if need <= free { return Ok(()) }
        let mut parts: Vec<(PathBuf, u64)> = folder::parts(&self.root).into_iter().filter(|p| !keep(&p.0)).collect(); parts.sort_by_key(|p| p.1);
        let all: u64 = parts.iter().map(|p| p.1).sum();
        if need > free + all { return Err(format!("There is not enough room on the stick for {what}: {} too little. Take a document or a model off the list, or move some of your own files away from the stick. Then start the update again: it goes on from here.", gb(need - free - all))) }
        let mut got = free; while got < need && let Some((p, n)) = parts.pop() { self.throw(&p)?; got += n; }
        self.note(&format!("To make room for {what}, a part of another document that was downloaded already had to go. It is downloaded once more.")); Ok(())
    }
    fn programs(&mut self, texts: &[(String, Cow<[u8]>)], sums: &[String]) -> Res<()> {
        const WHAT: &str = "programs and pages";
        let (mut todo, mut same) = (vec![], vec![]);
        self.lists.unleave(|i, _| i == "programs");
        for (k, (n, b)) in texts.iter().enumerate() {
            self.halt()?;
            match self.decide(n, &sums[k], b.len() as u64, None)? { Do::Keep => { if self.not_ours(n, &sums[k]) { same.push(n.as_str()); } self.lists.list(n, &sums[k]); self.step(b.len() as u64, WHAT) } Do::Leave => { self.left_program(n); self.step(b.len() as u64, WHAT) } Do::Write(seen) => todo.push((k, seen)) }
        }
        self.taken_over(&same);
        // programs and pages that this release does not have any more, also from an update that was cut off
        let mine: HashSet<String> = texts.iter().map(|t| folder::fold(&t.0)).chain(folder::LATE.iter().map(|n| folder::fold(n))).collect();
        let cut = self.lists.next.iter().filter(|(k, _)| !self.lists.sums.contains_key(*k) && folder::is_program(k)).map(|(_, v)| v.0.clone());
        let old: Vec<String> = self.lists.programs().into_iter().chain(cut).filter(|n| !mine.contains(&folder::fold(n))).collect();
        // Is there room for the new ones beside the old? What is in the staging folder takes up room too, but for the parts of these same programs.
        let block = |n: u64| n.next_multiple_of(128 << 10);
        let size = |n: &str| match place(&self.root, n) { Ok((_, Here::File(s))) => block(s), _ => 0 };
        let place_of = |root: &Path, k: usize| folder::staged(root, &texts[k].0, &sums[k]);
        let here = |k: usize| fs::symlink_metadata(place_of(&self.root, k)).map_or(0, |m| block(m.len()));
        let need: u64 = todo.iter().map(|(k, _)| block(texts[*k].1.len() as u64).saturating_sub(here(*k))).sum();
        let gain: u64 = if self.one_by_one { todo.iter().map(|(k, _)| size(&texts[*k].0)).sum() } else { 0 };
        let own: Vec<PathBuf> = todo.iter().map(|(k, _)| place_of(&self.root, *k)).collect();
        self.make_room(need.saturating_sub(gain), "the new programs", &|p| own.iter().any(|o| o == p))?;
        let one_by_one = self.one_by_one && need > folder::free(&self.root)?;
        if one_by_one { todo.sort_by_key(|(k, _)| block(texts[*k].1.len() as u64) as i128 - size(&texts[*k].0) as i128); } // what frees room first
        // If this is cut off, the next update has to know the new ones as ours too.
        for (k, _) in &todo { self.lists.expect(&texts[*k].0, &sums[*k]); }
        self.halt()?; self.save()?;
        for part in if one_by_one { todo.chunks_mut(1).collect::<Vec<_>>() } else { vec![&mut todo[..]] } {
            for (k, seen) in &mut *part { self.halt()?; let (n, b) = &texts[*k]; let len = b.len() as u64;
                if one_by_one { match self.again(n, &sums[*k], len, None, seen, false)? { Do::Write(Some(_)) => { folder::remove(&self.root, n)?; *seen = None; } Do::Write(None) => *seen = None, _ => { self.step(len, WHAT); continue } } } // changed meanwhile: seen again below
                let p = place_of(&self.root, *k);
                if !(fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && m.len() == len) && sha_file(&p, self.j.stop)? == sums[*k]) { self.here()?; folder::fresh(&p).and_then(|mut f| { f.write_all(b)?; folder::sync(&f) }).map_err(text("Writing to the stick failed"))?; }
                self.step(len, WHAT); }
            for (k, _) in &*part { let p = place_of(&self.root, *k); if p.exists() && folder::sha_cold(&p, self.j.stop, &mut |_| {})? != sums[*k] { self.throw(&p)?; return Err(BAD.into()) } }
            // All are there and right. The old ones are looked at once more, as writing took a while.
            let mut ready = vec![];
            for (k, seen) in &*part { self.halt()?; let (n, b) = &texts[*k]; match self.again(n, &sums[*k], b.len() as u64, None, seen, false)? { Do::Write(now) => ready.push((*k, now)), Do::Keep => self.lists.list(n, &sums[*k]), Do::Leave => self.left_program(n) } }
            // Now they change places quickly, without stopping in between: old and new programs are not to be mixed for long.
            self.halt()?;
            for (k, seen) in &ready { let (n, b) = &texts[*k]; match self.again(n, &sums[*k], b.len() as u64, None, seen, true)? {
                Do::Write(_) => { if let Err(e) = self.put(&place_of(&self.root, *k), n) { let _ = self.save(); return Err(e) } self.lists.list(n, &sums[*k]); }
                Do::Keep => self.lists.list(n, &sums[*k]), Do::Leave => self.left_program(n) } }
        }
        for n in old { if !self.delete(&n, None, &None)? { self.left_behind(&n); } self.lists.forget(&n); }
        if let Some(m) = self.lists.manifest.as_object_mut() { m.shift_remove("built_here"); }
        let sums = self.lists.sums.clone();
        if let Some(a) = self.lists.manifest["items"].as_array_mut() { a.retain(|i| i["dest"].as_str().is_some_and(|d| sums.contains_key(&folder::fold(d)))); } // folders of the old programs
        Ok(())
    }

    fn item(&mut self, i: &Item, delete_first: bool) -> Res<()> {
        let base = self.done.get();
        let old: Vec<Own> = self.lists.items().into_iter().filter(|o| o.id == i.id || family(&o.id) == family(&i.id) && !self.ids.contains(&o.id) || folder::fold(&o.dest) == folder::fold(&i.dest)).collect();
        let same = |o: &Own| folder::fold(&o.dest) == folder::fold(&i.dest);
        let listed = old.iter().find(|o| same(o)).map(|o| o.size);
        let alone = old.is_empty(); // no older edition: this one is to be remembered
        let leave = |w: &mut Self, name: &str| { w.left(name); if alone { w.lists.leave(&i.id, &i.title, &i.version, &i.dest); } w.done.set(base + i.size); w.step(0, &i.title); Ok(()) };
        match self.decide(&i.dest, &i.sha256, i.size, listed)? {
            Do::Leave => return leave(self, &i.dest),
            Do::Keep => if self.not_ours(&i.dest, &i.sha256) { self.taken_over(&[&i.dest]) },
            Do::Write(seen) => {
                let staged = folder::staged(&self.root, &i.dest, &i.sha256);
                if delete_first {
                    // is the new one really to be had? Only then is the old one deleted
                    if fs::metadata(&staged).map_or(0, |m| m.len()) < i.size && let Err(e) = self.j.net.range(&i.url, 0, 1, None, self.j.stop) {
                        if self.stopped() { return Err(STOPPED.into()) }
                        return Err(format!("{e} The old “{}” was not deleted.", i.title))
                    }
                }
                if delete_first { for o in &old { if !self.delete(&o.dest, Some(o.size), if same(o) { &seen } else { &None })? { return leave(self, &o.dest) } } }
                let had = fs::symlink_metadata(&staged).map_or(0, |m| m.len());
                self.make_room(i.size.saturating_sub(had), &format!("“{}”", i.title), &|p| p == staged)?;
                self.fetch(i, &staged)?;
                // the download took long: is there still nothing, or the same file of ours?
                self.halt()?;
                match self.again(&i.dest, &i.sha256, i.size, listed, &seen, false)? {
                    Do::Leave => return leave(self, &i.dest),
                    Do::Keep => if self.not_ours(&i.dest, &i.sha256) { self.taken_over(&[&i.dest]) },
                    Do::Write(now) => {
                        // The lists come first. Nothing there: a cut leaves a listed file missing, never an unlisted one that takes up room.
                        // Something there: both contents are ours, whichever is there after a cut.
                        let before = self.lists.clone();
                        if now.is_none() { self.lists.put_item(i) } else { self.lists.expect_item(i) }
                        self.save()?;
                        match self.again(&i.dest, &i.sha256, i.size, listed, &now, true)? { Do::Write(_) => self.put(&staged, &i.dest)?, Do::Keep => {}, Do::Leave => { self.lists = before; self.save()?; return leave(self, &i.dest) } }
                    }
                }
            }
        }
        self.lists.put_item(i);
        for o in &old {
            if !same(o) { if !self.delete(&o.dest, Some(o.size), &None)? { self.left_behind(&o.dest); } self.lists.forget(&o.dest); }
            if o.id != i.id { self.lists.drop_item(&o.id); }
        }
        self.done.set(base + i.size); self.save()
    }
    /// Download into the staging folder, going on with what is there, and read it back.
    fn fetch(&self, i: &Item, p: &Path) -> Res<()> {
        let (base, bad) = (self.done.get(), text::<std::io::Error>("Writing to the stick failed"));
        loop {
            self.done.set(base); self.halt()?;
            if fs::symlink_metadata(p).is_ok_and(|m| !m.is_file()) { fs::remove_file(p).map_err(&bad)?; } // a link: never write through it
            let mut f = File::options().read(true).append(true).create(true).open(p).map_err(&bad)?;
            let had = f.metadata().map_err(&bad)?.len(); if had > i.size { drop(f); self.throw(p)?; continue } // Windows does not let a file that is only added to be shortened
            let mut h = Sha256::new(); let mut b = vec![0u8; 1 << 20]; let mut at = 0;
            while at < had { self.halt()?; let n = f.read(&mut b).map_err(text("Reading from the stick failed"))?; if n == 0 { break } h.update(&b[..n]); at += n as u64; self.step(n as u64, &i.title); }
            if at < i.size {
                let mirrors = self.j.net.mirrors(&i.url, self.j.stop);
                while at < i.size {
                    self.halt()?;
                    let mut reads = vec![]; let mut a = at; while a < i.size && reads.len() < 4 { let n = fetch::PIECE.min(i.size - a); reads.push((a, n)); a += n; }
                    for b in pmtiles::many(&reads, |a, n| self.j.net.piece(&mirrors, a, n, self.j.stop))? { h.update(&b); f.write_all(&b).map_err(&bad)?; at += b.len() as u64; self.step(b.len() as u64, &i.title); }
                }
            }
            folder::sync(&f).map_err(&bad)?; drop(f);
            if hex(&h.finalize()) != i.sha256 {
                self.throw(p)?;
                if had > 0 { continue } // the part from the last time may have been cut short by a pulled stick: once more from the start
                return Err(format!("“{}” is not the file it should be: the checksum is wrong. It may have been changed by its publisher, or the stick lost something. Start again; if it happens twice, leave it out.", i.title))
            }
            if folder::sha_cold(p, self.j.stop, &mut |_| {})? != i.sha256 { self.throw(p)?; return Err(BAD.into()) }
            return Ok(())
        }
    }

    /// The choice of the boot menu is one sector somewhere in the boot partition. Empty: not found, or not clear.
    fn menu_on(&self, t: &dyn Target) -> Res<String> {
        let (mut b, mut at, mut seen) = (vec![0u8; CHUNK], 0, vec![]);
        while at < t.size() { self.halt()?; let n = (t.size() - at).min(CHUNK as u64) as usize; t.read(at, &mut b[..n]).map_err(text("Reading from the stick failed"))?;
            for s in b[..n].chunks(512) { for m in ["grub", "limine"] { if *s == *setting(m) && !seen.contains(&m) { seen.push(m) } } } at += n as u64; }
        Ok(if let [m] = seen[..] { m.into() } else { String::new() })
    }
    /// Write what differs, then read all of it back. The first block goes first to zero and last to its new content: a boot partition that was
    /// not finished is then none at all, and a PC does not start half of it.
    fn boot(&self, t: &dyn Target, files: &[PathBuf], menu: &str) -> Res<()> {
        let r = self.j.release; let total = r.boot.raw_size; let at = Cell::new(0u64);
        let e = text::<std::io::Error>("Writing to the boot partition failed. Until an update has finished, no PC can start from this stick; the files on it are fine");
        let odd = "Reading from the stick failed"; let what = "the DDayOS system. Do not pull the stick out: until this is done, no PC can start from it";
        let tell = |phase, n: u64, what: &str| (self.j.tell)(Progress { phase, done: n.min(total), total, what: what.into() });
        let full = |b: &[u8]| { let mut b = b.to_vec(); let n = b.len().next_multiple_of(4096); b.resize(n, 0); b };
        let (mut first, mut blank) = (vec![], false);
        tell("boot", 0, what);
        let done = image(self.j, files, &mut |b| {
            let a = at.get(); let mut new = full(b);
            if (a..a + b.len() as u64).contains(&r.bootmenu_at) { let k = (r.bootmenu_at - a) as usize; if new[k..k + 512] != *setting("grub") { return Err("The boot menu setting was not found in the release. The boot partition was not finished.".into()) } new[k..k + 512].copy_from_slice(&setting(menu)); }
            let mut old = vec![0u8; new.len()]; t.read(a, &mut old).map_err(text(odd))?;
            if a == 0 { first = new; blank = old != first; if blank { t.write(0, &vec![0; old.len().min(64 << 10)]).map_err(&e)?; t.flush().map_err(&e)?; } }
            else if old != new { if !blank { blank = true; t.write(0, &vec![0; first.len().min(64 << 10)]).map_err(&e)?; t.flush().map_err(&e)?; } t.write(a, &new).map_err(&e)?; }
            at.set(a + b.len() as u64); tell("boot", at.get(), what); Ok(())
        });
        if let Err(x) = done { if blank { self.note("The boot partition was not finished. No PC can start from this stick until the update has run to its end. The files on it are fine."); } return Err(x) }
        t.flush().map_err(&e)?;
        if blank { t.write(0, &first).map_err(&e)?; t.flush().map_err(&e)?; }
        let got = boot_sum(t, r.boot.raw_size, r.bootmenu_at, menu, self.j.stop, &mut |n| tell("verify", n, "the DDayOS system"))?;
        if got != r.boot.raw_sha256 { return Err(BAD.into()) }
        Ok(())
    }
}
/// The sector with the choice of the boot menu.
fn setting(menu: &str) -> Vec<u8> { format!("{:<511}\n", format!("set menu={menu} #")).into_bytes() }
/// Checksum of the first `size` bytes of a boot partition, with the menu setting as the release had it. `menu`: the one that should be there.
pub(crate) fn boot_sum(t: &dyn Target, size: u64, menu_at: u64, menu: &str, stop: &std::sync::atomic::AtomicBool, seen: &mut dyn FnMut(u64)) -> Res<String> {
    let (mut h, mut b, mut a) = (Sha256::new(), vec![0u8; CHUNK], 0u64);
    while a < size {
        if stop.load(SeqCst) { return Err(STOPPED.into()) }
        let n = (size - a).min(CHUNK as u64) as usize; let k = n.next_multiple_of(512); t.read(a, &mut b[..k]).map_err(text("Reading from the stick failed"))?;
        if (a..a + n as u64).contains(&menu_at) { let k = (menu_at - a) as usize; if k + 512 <= n && (b[k..k + 512] == *setting(menu) || menu.is_empty() && ["grub", "limine"].iter().any(|m| b[k..k + 512] == *setting(m))) { b[k..k + 512].copy_from_slice(&setting("grub")); } }
        h.update(&b[..n]); a += n as u64; seen(a);
    }
    Ok(hex(&h.finalize()))
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
