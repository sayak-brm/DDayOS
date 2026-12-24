//! The mounted folder of a finished stick: its lists, its files, and which of them are ours.
//! A stick is untrusted input. A name from its lists is used only if it is a plain path inside the folder, outside
//! my-files, and if it really leads there: links and other detours are never followed.
use crate::fetch::STOPPED;
use crate::{Res, hex, text};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

/// New files wait here until they are checked. Only this program makes it, and it is gone when an update has ended.
pub const STAGE: &str = "ddayos-update";
/// The newest lists while an update runs. They are written here first; so if the power fails, either these or the real ones are whole.
const NEWEST: &str = "lists.json";
const DAMAGED: &str = "The lists of files on this stick are damaged, so its own files cannot be told apart from yours. Nothing was changed. Copy my-files to another place and make the stick new.";
/// Written anew by every update.
pub const LATE: [&str; 3] = ["manifest.json", "SHA256SUMS", "docs/maps/maps.json"];

/// Names that differ only in this are the same file on a stick.
pub fn fold(s: &str) -> String { s.to_uppercase().to_lowercase() }

/// A plain path with forward slashes that may belong to DDayOS.
pub fn good_name(p: &str) -> bool {
    let device = |c: &str| { let s = fold(c.split('.').next().unwrap_or("").trim_end()); ["con", "prn", "aux", "nul", "conin$", "conout$"].contains(&s.as_str()) || s.strip_prefix("com").or(s.strip_prefix("lpt")).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c))) };
    let short = |c: &str| c.split('~').skip(1).any(|x| x.starts_with(|c: char| c.is_ascii_digit())); // MY-FIL~1 is another name of my-files on some systems
    let one = |c: &str| !c.is_empty() && !c.ends_with(['.', ' ']) && !c.starts_with(' ') && c.encode_utf16().count() <= 255 && !c.chars().any(|c| c.is_control() || "\"*:<>?\\|".contains(c)) && !device(c) && !short(c);
    p.len() <= 1000 && p.split('/').all(one) && !["my-files", STAGE, "system volume information", "$recycle.bin"].contains(&fold(p.split('/').next().unwrap_or("")).as_str())
}
/// Text from the stick that is shown to a person.
pub(crate) fn plain(s: &str) -> String { s.chars().filter(|c| !c.is_control() && !('\u{202a}'..='\u{202e}').contains(c) && !('\u{2066}'..='\u{2069}').contains(c)).take(200).collect() }
fn version(v: &Value) -> String { v.as_str().filter(|s| s.len() <= 60 && s.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))).unwrap_or("").into() }
fn is_sha(s: &str) -> bool { s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }

pub enum Here { Nothing, File(u64), /** a folder, a link, or something that leads elsewhere */ Other }

pub fn root(folder: &Path) -> Res<PathBuf> {
    let r = fs::canonicalize(folder).map_err(|e| format!("{} cannot be opened: {e}", folder.display()))?;
    if r.is_dir() { Ok(r) } else { Err(format!("{} is not a folder.", folder.display())) }
}
/// The stick itself, not only the place where it is: another drive can get the same letter or folder. The folder is kept open. While it is, no
/// system gives the numbers of its drive to another one, so even two sticks with the same content can be told apart.
pub struct Volume { root: PathBuf, dir: File, id: (u64, u64) }
impl Volume {
    pub fn of(root: &Path) -> Res<Volume> { let e = text::<std::io::Error>("The stick could not be opened"); let dir = open_dir(root).map_err(&e)?; let id = numbers(root, &dir).map_err(&e)?; Ok(Volume { root: root.into(), dir, id }) }
    /// Is it still there, and in the same place?
    pub fn still(&self) -> bool { numbers(&self.root, &self.dir).is_ok_and(|n| n == self.id) && open_dir(&self.root).and_then(|d| numbers(&self.root, &d)).is_ok_and(|n| n == self.id) }
}
#[cfg(unix)] fn open_dir(p: &Path) -> std::io::Result<File> { File::open(p) }
#[cfg(unix)] fn numbers(_: &Path, d: &File) -> std::io::Result<(u64, u64)> { use std::os::unix::fs::MetadataExt; d.metadata().map(|m| (m.dev(), m.ino())) }
/// Only to ask about it: this keeps nobody else from using the folder.
#[cfg(windows)] fn open_dir(p: &Path) -> std::io::Result<File> { use std::os::windows::fs::OpenOptionsExt; File::options().access_mode(0x80).custom_flags(0x0200_0000).open(p) } // FILE_READ_ATTRIBUTES, FILE_FLAG_BACKUP_SEMANTICS
/// The serial number of the volume. A folder below the root (in tests) has a number of its own as well.
#[cfg(windows)] fn numbers(root: &Path, d: &File) -> std::io::Result<(u64, u64)> {
    use std::os::windows::io::AsRawHandle; use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
    let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(d.as_raw_handle() as _, &mut i) } == 0 { return Err(std::io::Error::last_os_error()) }
    Ok((i.dwVolumeSerialNumber.into(), if root.file_name().is_some() { u64::from(i.nFileIndexHigh) << 32 | u64::from(i.nFileIndexLow) } else { 0 }))
}
/// What tells this volume from others, as far as the system says it without special rights: it is made anew whenever a stick is written, so two
/// sticks with the same files have different ones, and a stick keeps it when it is plugged in again.
pub fn volume(root: &Path) -> String {
    #[cfg(windows)] return open_dir(root).and_then(|d| numbers(root, &d)).map_or(String::new(), |n| format!("{:x}-{:x}", n.0, n.1));
    #[cfg(unix)] { use std::os::unix::fs::MetadataExt; let Ok(m) = fs::metadata(root) else { return String::new() }; // the number of the drive is given out anew each time, so it is only used to find the name
        let name = fs::read_dir("/dev/disk/by-uuid").into_iter().flatten().flatten().find(|e| fs::metadata(e.path()).is_ok_and(|d| d.rdev() == m.dev())).map_or(String::new(), |e| e.file_name().to_string_lossy().into_owned());
        format!("{name}-{:x}", m.ino()) }
}
/// Size and times of what is in a place, as text: enough to see later whether somebody touched it. Without the number of the file, as Linux makes
/// that up anew for a stick that was plugged in again.
pub fn touched(root: &Path, name: &str) -> String {
    let t = |t: std::io::Result<std::time::SystemTime>| t.ok().map_or("-".into(), |t| match t.duration_since(std::time::UNIX_EPOCH) { Ok(d) => d.as_nanos().to_string(), Err(e) => format!("-{}", e.duration().as_nanos()) });
    match fs::symlink_metadata(name.split('/').fold(root.to_path_buf(), |p, x| p.join(x))) { Ok(m) if m.is_file() => format!("{} {} {}", m.len(), t(m.modified()), t(m.created())), Ok(_) => "no file".into(), Err(e) if e.kind() == ErrorKind::NotFound => "nothing".into(), Err(_) => "not readable".into() }
}
/// One checksum for which stick this is and what is on it, as far as it is ours: the volume, the lists, and size and times of every file they name.
/// A plan is made for exactly this. Files of the person do not count.
pub fn mark(root: &Path, l: &Lists) -> String {
    let mut h = Sha256::new(); h.update(json!([volume(root), l.sums, l.next, l.manifest]).to_string());
    for n in l.sums.values().map(|s| &s.0).chain(l.next.values().map(|n| &n.0)).chain(l.left().iter().map(|i| &i.dest)) { h.update(format!("\n{n}\n{}", touched(root, n))); }
    hex(&h.finalize())
}
/// Where a file of ours is, and what is there now. Call it again right before every change.
pub fn place(root: &Path, name: &str) -> Res<(PathBuf, Here)> {
    if !good_name(name) { return Err(format!("“{}” is not a name DDayOS uses. Nothing was done with it.", plain(name))) }
    let names: Vec<&str> = name.split('/').collect();
    let full = names.iter().fold(root.to_path_buf(), |p, n| p.join(n));
    let mut p = root.to_path_buf();
    for (k, n) in names.iter().enumerate() {
        p.push(n);
        let m = match fs::symlink_metadata(&p) { Ok(m) => m, Err(e) if e.kind() == ErrorKind::NotFound => return Ok((full, Here::Nothing)), Err(e) => return Err(format!("{name} cannot be read: {e}")) };
        // the system's own opinion of where this is; it sees through links, junctions and short names
        let there = fs::canonicalize(&p).is_ok_and(|r| fold(&r.to_string_lossy()) == fold(&p.to_string_lossy()));
        if m.file_type().is_symlink() || !there { return Ok((full, Here::Other)) }
        if k + 1 == names.len() { return Ok((full, if m.is_file() { Here::File(m.len()) } else { Here::Other })) }
        if !m.is_dir() { return Ok((full, Here::Other)) }
    }
    Ok((full, Here::Other))
}
/// Make the folders above a file, after `place` has found nothing in the way.
pub fn make_parent(p: &Path) -> Res<()> { p.parent().map_or(Ok(()), |d| fs::create_dir_all(d).map_err(text("A folder could not be made on the stick"))) }
/// Delete one file of ours, and folders that became empty by it.
pub fn remove(root: &Path, name: &str) -> Res<()> {
    let (p, here) = place(root, name)?;
    match here { Here::Nothing => { tidy(root, &p); return Ok(()) } Here::Other => return Err(format!("{name} is not a plain file any more. It was left alone.")), Here::File(_) => {} }
    rm(&p).map_err(|e| busy(name, &e))?;
    tidy(root, &p); Ok(())
}
/// Folders above a place that `place` has looked at, as far as they are empty.
fn tidy(root: &Path, p: &Path) {
    let mut d = p.parent();
    while let Some(x) = d.filter(|x| *x != root && x.starts_with(root)) { if fs::remove_dir(x).is_err_and(|e| e.kind() != ErrorKind::NotFound) { break } d = x.parent(); }
}
pub fn busy(name: &str, e: &std::io::Error) -> String { format!("{name} could not be replaced ({e}). If DDayOS is running from this stick, close it, then start the update again: it goes on from here.") }
/// What a rename did is on the stick, not only in memory.
pub fn settle(dir: &Path) { #[cfg(unix)] let _ = File::open(dir).and_then(|d| sync(&d)); #[cfg(not(unix))] let _ = dir; }

/// Every change of a name on the stick goes through these two, so that tests can let the power fail before any of them.
pub fn mv(from: &Path, to: &Path) -> std::io::Result<()> { power()?; fs::rename(from, to) }
pub fn rm(p: &Path) -> std::io::Result<()> { power()?; fs::remove_file(p) }
fn power() -> std::io::Result<()> { #[cfg(test)] if let Some(n) = CUT.get() { if n == 0 { return Err(std::io::Error::other("the power is gone")) } CUT.set(Some(n - 1)); } Ok(()) }
#[cfg(test)] thread_local! { /** changes of names until the power fails */ pub static CUT: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
/// Size, times and number of a file: enough to see whether somebody touched it since it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp { pub size: u64, changed: std::time::SystemTime, made: Option<std::time::SystemTime>, number: u64 }
impl Stamp {
    /// Linux makes up the number of a file on an exFAT or FAT stick when it looks the file up, and a new one when it had forgotten it meanwhile.
    /// So another number alone does not say that this is another file. Then its content has to be compared.
    pub fn but_for_number(&self, o: &Stamp) -> bool { self.size == o.size && self.changed == o.changed && self.made == o.made }
    pub fn size_and_time(&self, o: &Stamp) -> bool { self.size == o.size && self.changed == o.changed }
}
pub fn stamp(p: &Path) -> Option<Stamp> {
    let m = fs::symlink_metadata(p).ok().filter(|m| m.is_file())?;
    #[cfg(unix)] let number = std::os::unix::fs::MetadataExt::ino(&m); #[cfg(not(unix))] let number = 0;
    Some(Stamp { size: m.len(), changed: m.modified().ok()?, made: m.created().ok(), number })
}
/// A new file for us alone. Whatever had this name is taken away first; if it was a link, only the link.
pub fn fresh(p: &Path) -> std::io::Result<File> { match rm(p) { Err(e) if e.kind() != ErrorKind::NotFound => return Err(e), _ => {} } File::options().write(true).create_new(true).open(p) }
/// Everything written to this file is really on the stick. Left out in unit tests, which would take many minutes on a slow disk.
pub fn sync(f: &File) -> std::io::Result<()> { if cfg!(test) { Ok(()) } else { f.sync_all() } }
/// Checksum of a file as the stick gives it now, not as the system remembers it.
pub fn sha_cold(p: &Path, stop: &AtomicBool, seen: &mut dyn FnMut(u64)) -> Res<String> {
    let odd = text::<std::io::Error>("Reading from the stick failed");
    #[cfg(windows)] let mut f = { use std::os::windows::fs::OpenOptionsExt; File::options().read(true).custom_flags(0x2000_0000).open(p).map_err(&odd)? }; // FILE_FLAG_NO_BUFFERING
    #[cfg(not(windows))] let mut f = File::open(p).map_err(&odd)?;
    #[cfg(target_os = "linux")] { use std::os::fd::AsRawFd; unsafe { libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED); } }
    #[cfg(target_os = "macos")] { crate::target::forget(&f); use std::os::fd::AsRawFd; unsafe { libc::fcntl(f.as_raw_fd(), libc::F_NOCACHE, 1); } }
    const N: usize = 4 << 20; // whole blocks at a whole address, as reading without memory needs it
    let mut b = vec![0u8; N + 4096]; let at = b.as_ptr().align_offset(4096); let b = &mut b[at..at + N];
    let mut h = Sha256::new();
    loop {
        if stop.load(SeqCst) { return Err(STOPPED.into()) }
        let n = f.read(b).map_err(&odd)?;
        h.update(&b[..n]); seen(n as u64);
        if n == 0 || n % 4096 != 0 { return Ok(hex(&h.finalize())) }
    }
}
#[cfg(test)] thread_local! { /** tests of a full stick */ pub static ROOM: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) }; /** the size of the stick */ pub static DISK: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) }; }
pub fn free(p: &Path) -> Res<u64> {
    #[cfg(test)] if let Some(n) = ROOM.get() { return Ok(n) }
    #[cfg(test)] if let Some(n) = DISK.get() { fn all(p: &Path) -> u64 { fs::read_dir(p).map_or(0, |d| d.flatten().map(|e| if e.path().is_dir() { all(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()) } return Ok(n.saturating_sub(all(p))) }
    #[cfg(windows)] { use std::os::windows::ffi::OsStrExt; let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect(); let mut n = 0u64;
        if unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(w.as_ptr(), &mut n, std::ptr::null_mut(), std::ptr::null_mut()) } == 0 { return Err("The free space on the stick could not be read.".into()) } Ok(n) }
    #[cfg(unix)] #[allow(clippy::unnecessary_cast)] { use std::os::unix::ffi::OsStrExt; let c = std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string())?; let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return Err("The free space on the stick could not be read.".into()) } Ok(s.f_bavail as u64 * s.f_frsize as u64) }
}

/// One entry of manifest.json that is a single file: a document or a model.
#[derive(Clone, Debug)]
pub struct Own { pub id: String, pub title: String, pub version: String, pub dest: String, pub size: u64 }
/// SHA256SUMS and manifest.json. `sums`: folded name to name and checksum.
/// `next`: folded name to name and checksums that may be there too, because an update was about to change this file. If it was cut off there, the
/// file is still known as ours, whatever release the next update brings. In manifest.json "next", gone when an update has ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Lists { pub sums: BTreeMap<String, (String, String)>, pub next: BTreeMap<String, (String, Vec<String>)>, pub manifest: Value }
impl Lists {
    pub fn read(root: &Path) -> Res<Lists> {
        let (sums, man) = (root.join("SHA256SUMS"), root.join("manifest.json"));
        let plain_file = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() < 64 << 20);
        let newest = root.join(STAGE).join(NEWEST);
        if fs::symlink_metadata(root.join(STAGE)).is_ok_and(|m| m.is_dir()) && plain_file(&newest)
            && let Some(l) = fs::read(&newest).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| Lists::parse(v["sums"].as_str()?, v["manifest"].clone()).ok()) { return Ok(l) }
        if !plain_file(&sums) && !plain_file(&man) { return Err("There is no DDayOS in this folder.".into()) }
        if !plain_file(&sums) || !plain_file(&man) { return Err(DAMAGED.into()) }
        let s = fs::read_to_string(&sums).map_err(|_| DAMAGED)?;
        Lists::parse(&s, fs::read(&man).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or(DAMAGED)?)
    }
    /// One odd line and nothing of it is believed.
    pub fn parse(text: &str, manifest: Value) -> Res<Lists> {
        let mut sums = BTreeMap::new();
        for l in text.lines() {
            let (h, n) = l.split_once("  ").ok_or(DAMAGED)?;
            if !is_sha(h) || !good_name(n) || sums.insert(fold(n), (n.to_string(), h.to_string())).is_some() { return Err(DAMAGED.into()) }
        }
        if sums.is_empty() || !manifest["items"].is_array() || !(manifest["maps"].is_array() || manifest["maps"].is_null()) { return Err(DAMAGED.into()) }
        let (mut ids, mut dests) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        for i in manifest["items"].as_array().into_iter().flatten() {
            let (id, dest) = (i["id"].as_str().ok_or(DAMAGED)?, i["dest"].as_str().ok_or(DAMAGED)?);
            if id.is_empty() || id.len() > 200 || !id.bytes().all(|b| b.is_ascii_graphic()) || !good_name(dest) || !ids.insert(id) { return Err(DAMAGED.into()) }
            if sums.contains_key(&fold(dest)) && !dests.insert(fold(dest)) { return Err(DAMAGED.into()) }
        }
        let next = manifest["next"].as_object().into_iter().flatten().filter(|(n, _)| good_name(n)).map(|(n, l)| (fold(n), (n.clone(), l.as_array().into_iter().flatten().filter_map(|h| h.as_str().filter(|h| is_sha(h)).map(str::to_string)).collect()))).collect();
        Ok(Lists { sums, next, manifest })
    }
    /// Documents and models. Programs are listed as well, but with a folder as their place.
    pub fn items(&self) -> Vec<Own> {
        self.manifest["items"].as_array().into_iter().flatten().filter_map(|i| { let t = |k: &str| i[k].as_str().unwrap_or(""); let s = self.sums.get(&fold(t("dest")))?;
            (s.1 == t("sha256")).then(|| Own { id: t("id").into(), title: plain(if t("title").is_empty() { t("id") } else { t("title") }), version: plain(t("version")), dest: s.0.clone(), size: i["size"].as_u64().unwrap_or(0) }) }).collect()
    }
    /// Everything else that is listed: programs and pages.
    pub fn programs(&self) -> Vec<String> {
        let other: std::collections::HashSet<String> = LATE.iter().map(|n| fold(n)).chain(self.items().iter().map(|i| fold(&i.dest))).collect();
        self.sums.iter().filter(|(k, _)| !other.contains(*k) && is_program(k)).map(|(_, v)| v.0.clone()).collect()
    }
    /// What an update left out because a file of the person was in its place. The id of a program is "programs".
    pub fn left(&self) -> Vec<Own> {
        let t = |i: &Value, k: &str| i[k].as_str().unwrap_or("").to_string();
        self.manifest["left"].as_array().into_iter().flatten().filter(|i| { let id = t(i, "id"); !id.is_empty() && id.len() <= 200 && id.bytes().all(|b| b.is_ascii_graphic()) && good_name(&t(i, "dest")) })
            .map(|i| Own { id: t(i, "id"), title: plain(&t(i, "title")), version: plain(&t(i, "version")), dest: t(i, "dest"), size: 0 }).collect()
    }
    pub fn leave(&mut self, id: &str, title: &str, version: &str, dest: &str) {
        self.unleave(|_, d| fold(d) == fold(dest)); if !self.manifest["left"].is_array() { self.manifest["left"] = json!([]); }
        if let Some(a) = self.manifest["left"].as_array_mut() { a.push(json!({"id": id, "title": title, "version": version, "dest": dest})); }
    }
    pub fn unleave(&mut self, which: impl Fn(&str, &str) -> bool) {
        let Some(a) = self.manifest.get_mut("left").and_then(Value::as_array_mut) else { return };
        a.retain(|x| !which(x["id"].as_str().unwrap_or(""), x["dest"].as_str().unwrap_or(""))); if a.is_empty() && let Some(m) = self.manifest.as_object_mut() { m.shift_remove("left"); }
    }
    /// Title, date and file of each map.
    pub fn maps(&self) -> Vec<(String, String, String)> { self.manifest["maps"].as_array().into_iter().flatten().map(|m| { let t = |k: &str| plain(m[k].as_str().unwrap_or("")); (t("title"), t("date"), format!("docs/maps/{}", t("file"))) }).collect() }
    /// The release of the programs and of the boot partition. Empty: not known, or not finished.
    pub fn versions(&self) -> (String, String) {
        let m = &self.manifest;
        let old = m["built_from"].as_str().and_then(|s| s.strip_prefix("DDayOS release ")).and_then(|s| s.split(',').next()).map_or(Value::Null, |s| json!(s));
        let p = version(if m["release"].is_string() { &m["release"] } else { &old });
        let b = if m["boot"].is_object() { version(&m["boot"]["version"]) } else { p.clone() };
        (p, b)
    }
    /// The release it came from. Serial 0 when the stick does not say, or says nonsense.
    pub fn signed(&self) -> crate::release::Signed { serde_json::from_value::<crate::release::Signed>(self.manifest["signed"].clone()).ok().filter(|s| s.serial <= crate::release::MOST && s.key.notice <= crate::release::MOST).unwrap_or_default() }
    pub fn menu(&self) -> String { self.manifest["menu"].as_str().filter(|m| ["grub", "limine"].contains(m)).unwrap_or("").into() }
    pub fn sha(&self, name: &str) -> Option<&str> { self.sums.get(&fold(name)).map(|s| s.1.as_str()) }
    /// Is this content ours, in this place?
    pub fn allows(&self, name: &str, sha: &str) -> bool { self.sha(name) == Some(sha) || self.next.get(&fold(name)).is_some_and(|n| n.1.iter().any(|h| h == sha)) }
    /// This content is about to come. Save the lists before it does.
    pub fn expect(&mut self, name: &str, sha: &str) { if !self.allows(name, sha) { self.next.entry(fold(name)).or_insert_with(|| (name.into(), vec![])).1.push(sha.into()); } }
    pub fn list(&mut self, name: &str, sha: &str) { let k = fold(name); self.next.remove(&k); self.unleave(|_, d| fold(d) == k); self.sums.insert(k, (name.into(), sha.into())); }
    pub fn forget(&mut self, name: &str) { self.sums.remove(&fold(name)); self.next.remove(&fold(name)); }
    /// The same for a document or a model, with all that is to be said about it: after a power cut it may be there already, and the release that
    /// brought it may be gone. In manifest.json "coming", until it is listed.
    pub fn expect_item(&mut self, i: &crate::release::Item) { self.expect(&i.dest, &i.sha256); self.manifest["coming"] = item(i); }
    /// This content from `next` is what is really there. An item keeps its id, as a plan may name it.
    pub fn arrived(&mut self, name: &str, sha: &str, size: u64) {
        let new = self.manifest["coming"].clone(); let new = if new["sha256"] == json!(sha) && new["dest"].as_str().is_some_and(|d| fold(d) == fold(name)) { new } else { json!({"sha256": sha, "size": size}) };
        let old = self.sha(name).unwrap_or("").to_string();
        for i in self.manifest["items"].as_array_mut().into_iter().flatten().filter(|i| i["dest"].as_str().is_some_and(|d| fold(d) == fold(name)) && i["sha256"] == json!(old)) { for (k, v) in new.as_object().into_iter().flatten().filter(|(k, _)| *k != "id") { i[k] = v.clone(); } }
        self.list(name, sha);
    }
    pub fn put_item(&mut self, i: &crate::release::Item) {
        let v = item(i); if let Some(m) = self.manifest.as_object_mut() { m.shift_remove("coming"); }
        if let Some(a) = self.manifest["items"].as_array_mut() { a.retain(|x| x["id"] == json!(i.id) || x["dest"].as_str().is_none_or(|d| fold(d) != fold(&i.dest))); match a.iter_mut().find(|x| x["id"] == json!(i.id)) { Some(x) => *x = v, None => a.push(v) } }
        self.list(&i.dest, &i.sha256);
    }
    pub fn drop_item(&mut self, id: &str) { if let Some(a) = self.manifest["items"].as_array_mut() { a.retain(|x| x["id"] != json!(id)); } self.unleave(|i, _| i == id); }
    /// Put the lists on the stick: first both together in the staging folder, then each in its place.
    pub fn save(&mut self, root: &Path) -> Res<()> {
        if let Some(m) = self.manifest.as_object_mut() { if self.next.is_empty() { m.shift_remove("next"); } else { m.insert("next".into(), self.next.values().map(|(n, h)| (n.clone(), json!(h))).collect::<serde_json::Map<_, _>>().into()); } }
        let m = serde_json::to_vec_pretty(&self.manifest).map_err(|e| e.to_string())?;
        self.list("manifest.json", &hex(&Sha256::digest(&m)));
        let mut lines: Vec<&(String, String)> = self.sums.values().collect(); lines.sort();
        let s: String = lines.iter().map(|(n, h)| format!("{h}  {n}\n")).collect();
        let d = root.join(STAGE);
        if !is_real_folder(&d) { return Err(format!("The folder {STAGE} is not on the stick any more. Start the update again.")) }
        let put = |to: &Path, b: &[u8]| -> std::io::Result<()> { let new = d.join("list.new"); let mut f = fresh(&new)?; f.write_all(b)?; sync(&f)?; drop(f); mv(&new, to)?; settle(&d); settle(root); Ok(()) };
        let e = text("The lists on the stick could not be written");
        put(&d.join(NEWEST), json!({"sums": s, "manifest": self.manifest}).to_string().as_bytes()).map_err(&e)?;
        put(&root.join("manifest.json"), &m).map_err(&e)?; put(&root.join("SHA256SUMS"), s.as_bytes()).map_err(&e)
    }
}
/// By its folded name: not a map, and not a large file that belongs to no release.
pub fn is_program(k: &str) -> bool { !k.starts_with("docs/maps/") && ![".zim", ".gguf", ".pmtiles"].iter().any(|e| k.ends_with(e)) }
/// How an item stands in manifest.json.
pub fn item(i: &crate::release::Item) -> Value { json!({"id": i.id, "title": i.title, "version": i.version, "dest": i.dest, "url": i.url, "size": i.size, "sha256": i.sha256, "licence": i.licence}) }

/// What manifest.json says about the boot partition.
pub fn boot_note(r: &crate::release::Release) -> Value { json!({"version": r.version, "size": r.boot.raw_size, "sha256": r.boot.raw_sha256, "menu_at": r.bootmenu_at}) }

/// The staging folder. Its names say which file of which content they are, so a broken-off update finds its parts again.
pub fn staged(root: &Path, name: &str, sha: &str) -> PathBuf { root.join(STAGE).join(format!("{}-{}.part", &hex(&Sha256::digest(fold(name)))[..24], &sha[..sha.len().min(24)])) }
fn is_staged(n: &str) -> bool { n == NEWEST || n == "list.new" || n.strip_suffix(".part").is_some_and(|x| x.len() == 49 && x.bytes().enumerate().all(|(i, b)| if i == 24 { b == b'-' } else { b.is_ascii_hexdigit() })) }
fn is_real_folder(d: &Path) -> bool { fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) && fs::canonicalize(d).is_ok_and(|r| r == d) }
/// Files that systems put into any folder by themselves. They are in nobody's way, and stay.
pub fn litter(name: &str) -> bool { name.starts_with("._") || [".ds_store", "desktop.ini", "thumbs.db"].contains(&fold(name).as_str()) }
/// Our own files in the staging folder, and the names of others in it. An error if the folder or something with a name of ours leads elsewhere.
fn open_stage(root: &Path) -> Res<(Vec<PathBuf>, Vec<String>)> {
    let d = root.join(STAGE); let odd = |n: &str| format!("{STAGE}{n} on the stick was not made by this program. Rename it, then start again.");
    match fs::symlink_metadata(&d) { Err(e) if e.kind() == ErrorKind::NotFound => return Ok((vec![], vec![])), _ if is_real_folder(&d) => {}, _ => return Err(odd("")) }
    let (mut own, mut other) = (vec![], vec![]);
    for e in fs::read_dir(&d).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?; let n = e.file_name().to_string_lossy().into_owned();
        if is_staged(&n) { if !fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_file()) { return Err(odd(&format!("/{n}"))) } own.push(e.path()); } else if !litter(&n) { other.push(plain(&n)); }
    }
    Ok((own, other))
}
/// The parts that wait in the staging folder, with their sizes. They are used again or thrown away, so they count as free when a plan is made.
pub fn parts(root: &Path) -> Vec<(PathBuf, u64)> { open_stage(root).map_or(vec![], |s| s.0.into_iter().filter(|p| p.extension().is_some_and(|x| x == "part")).filter_map(|p| fs::symlink_metadata(&p).ok().map(|m| (p, m.len()))).collect()) }
pub fn waiting(root: &Path) -> u64 { parts(root).iter().map(|p| p.1).sum() }
/// Make the staging folder, and throw away parts that this update does not need. Files of others in it are never touched; but
/// if there is no list of ours beside them, the whole folder belongs to somebody else.
pub fn begin_stage(root: &Path, needed: &dyn Fn(&Path) -> bool) -> Res<()> {
    let (own, other) = open_stage(root).map_err(|e| format!("{e} Nothing was changed."))?;
    if !other.is_empty() && !own.iter().any(|p| p.ends_with(NEWEST)) { return Err(format!("There are files in the folder {STAGE} on the stick that this program did not make, for example {}. Move them to another place, then start again. Nothing was changed.", other[0])) }
    for p in own { if p.extension().is_some_and(|x| x == "part") && !needed(&p) { rm(&p).map_err(text("An old part could not be deleted from the stick"))?; } }
    fs::create_dir_all(root.join(STAGE)).map_err(|e| format!("The stick cannot be written: {e}. Nothing was changed."))
}
/// Everything is done: our own files in it go, and the folder too if nothing else is there.
pub fn end_stage(root: &Path) -> Res<()> {
    let own = open_stage(root).map_or(vec![], |s| s.0);
    // the lists first: left behind, they would count more than the real ones
    for p in own.iter().filter(|p| p.ends_with(NEWEST)).chain(own.iter().filter(|p| !p.ends_with(NEWEST))) { rm(p).map_err(|e| format!("Everything that was to be on the stick is there and right, but the folder {STAGE} on it could not be emptied: {e}. Start the update once more: it then only tidies up."))?; }
    let _ = fs::remove_dir(root.join(STAGE)); settle(root); Ok(())
}
/// Is something of ours in the staging folder?
pub fn unfinished(root: &Path) -> bool { open_stage(root).is_ok_and(|s| !s.0.is_empty()) }
pub fn begun(root: &Path) -> bool { root.join(STAGE).join(NEWEST).is_file() }

#[cfg(test)]
mod tests {
    use super::*;
    const H: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fn dir() -> PathBuf { let d = std::env::temp_dir().join(format!("ddwiz-{}", hex(&crate::random::<6>()))); fs::create_dir_all(&d).unwrap(); fs::canonicalize(d).unwrap() }
    #[test]
    fn names_that_may_be_ours() {
        for good in ["README.txt", "docs/zim/a_b-c.1.zim", "apps/linux-x64/libstdc++.so.6", "docs/my-files/x", "docs/html/größe.html", "common/x", "a/.keep"] { assert!(good_name(good), "{good}"); }
        for bad in ["", "/etc/passwd", "../x", "a/../b", "a//b", "a/", "./a", "C:/x", "c:x", "a\\b", "\\\\server\\x", "a/b:stream", "my-files/vault.age", "MY-FILES/x", "My-Files", "my-file\u{17f}/x", "my-files./x", "my-files /x", "MY-FIL~1/x", "docs/nul", "docs/NUL.txt", "com1", "lpt9.x", "a\nb", "a\u{0}", "ddayos-update/x", "System Volume Information/x", "a*"] { assert!(!good_name(bad), "{bad:?}"); }
    }
    #[test]
    fn lists_with_one_odd_line_are_not_believed() {
        let m = json!({"items": [], "maps": []});
        assert!(Lists::parse(&format!("{H}  a\n{H}  b/c\n"), m.clone()).is_ok());
        for bad in [String::new(), format!("{H}  ../x\n"), format!("{H}  a\n{H}  A\n"), "zz  a\n".into(), format!("{H} a\n"), format!("{H}  my-files/x\n"), format!("{}  a\n", H.to_uppercase())] { assert_eq!(Lists::parse(&bad, m.clone()).unwrap_err(), DAMAGED, "{bad}"); }
        let s = format!("{H}  a\n{H}  b\n"); let i = |id: &str, dest: &str| json!({"id": id, "dest": dest, "sha256": H, "size": 1, "version": "1"});
        assert_eq!(Lists::parse(&s, json!({"items": [i("x", "a"), i("y", "apps/folder"), i("z", "apps/folder")]})).unwrap().items().len(), 1); // the others are folders of programs
        for bad in [json!(null), json!({}), json!({"items": 5}), json!({"items": [i("x", "../a")]}), json!({"items": [i("x", "a"), i("x", "b")]}), json!({"items": [i("x", "a"), i("y", "A")]}), json!({"items": [i("\u{1b}[2J", "a")]}), json!({"items": [{"id": "x"}]}), json!({"items": [], "maps": "x"})] { assert!(Lists::parse(&s, bad.clone()).is_err(), "{bad}"); }
        let l = Lists::parse(&s, json!({"items": [], "built_from": "DDayOS release 0.2.0, with the wizard", "menu": "rm -rf", "maps": [{"title": "In\u{1b}dia", "date": "20261201", "file": "india.pmtiles"}]})).unwrap();
        assert_eq!((l.versions(), l.menu(), l.maps()[0].0.as_str()), (("0.2.0".into(), "0.2.0".into()), String::new(), "India"));
        assert_eq!(Lists::parse(&s, json!({"items": [], "release": "0.3\u{1b}"})).unwrap().versions().0, "");
    }
    #[test]
    fn lists_survive_a_cut_while_they_are_written() {
        let d = dir(); assert!(Lists::read(&d).unwrap_err().contains("no DDayOS"));
        fs::write(d.join("SHA256SUMS"), format!("{H}  a\n")).unwrap(); assert_eq!(Lists::read(&d).unwrap_err(), DAMAGED);
        fs::write(d.join("manifest.json"), "{\"items\": []}").unwrap(); let mut l = Lists::read(&d).unwrap();
        begin_stage(&d, &|_| true).unwrap(); l.list("b", H); l.save(&d).unwrap();
        fs::write(d.join("manifest.json"), "").unwrap(); assert!(Lists::read(&d).unwrap().sha("B").is_some()); // the real one was cut
        l.save(&d).unwrap(); fs::write(d.join(STAGE).join(NEWEST), "{\"sums").unwrap(); assert!(Lists::read(&d).unwrap().sha("b").is_some()); // the first one was cut
        end_stage(&d).unwrap(); assert!(!d.join(STAGE).exists()); assert!(Lists::read(&d).unwrap().sha("b").is_some()); fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_foreign_staging_folder_stays() {
        let d = dir(); fs::create_dir(d.join(STAGE)).unwrap(); fs::write(d.join(STAGE).join("mine.txt"), "x").unwrap();
        assert!(begin_stage(&d, &|_| false).unwrap_err().contains("did not make")); end_stage(&d).unwrap(); assert_eq!(fs::read(d.join(STAGE).join("mine.txt")).unwrap(), b"x"); assert_eq!(waiting(&d), 0); fs::remove_dir_all(d).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn links_are_never_followed() {
        use std::os::unix::fs::symlink;
        let (d, out) = (dir(), dir()); fs::create_dir_all(d.join("my-files")).unwrap(); fs::write(d.join("my-files/x"), "abc").unwrap(); fs::write(out.join("x"), "abc").unwrap();
        symlink(&out, d.join("docs")).unwrap(); symlink("my-files", d.join("apps")).unwrap(); symlink("my-files/x", d.join("y")).unwrap(); symlink("nowhere", d.join("z")).unwrap();
        for n in ["docs/x", "docs/new", "apps/x", "y", "z", "z/x"] { assert!(matches!(place(&d, n).unwrap().1, Here::Other), "{n}"); assert!(remove(&d, n).is_err(), "{n}"); }
        assert!(out.join("x").exists() && d.join("my-files/x").exists());
        symlink(&out, d.join(STAGE)).unwrap(); assert!(begin_stage(&d, &|_| true).is_err()); fs::remove_dir_all(d).unwrap(); fs::remove_dir_all(out).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn junctions_are_never_followed() {
        let (d, out) = (dir(), dir()); fs::write(out.join("x"), "abc").unwrap(); let show = |p: &Path| p.to_string_lossy().trim_start_matches("\\\\?\\").to_string();
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &show(&d.join("docs")), &show(&out)]).output().unwrap().status.success());
        for n in ["docs/x", "docs/new"] { assert!(matches!(place(&d, n).unwrap().1, Here::Other), "{n}"); assert!(remove(&d, n).is_err()); }
        assert!(out.join("x").exists()); fs::remove_dir(d.join("docs")).unwrap(); fs::remove_dir_all(d).unwrap(); fs::remove_dir_all(out).unwrap();
    }
    #[test]
    fn checksums_and_deleting() {
        let d = dir(); fs::create_dir_all(d.join("a/b")).unwrap(); let never = AtomicBool::new(false);
        for (n, size) in [("0", 0usize), ("1", 5), ("2", 4096), ("3", 4 << 20), ("4", (4 << 20) + 4097)] { let b: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect(); fs::write(d.join("a/b").join(n), &b).unwrap(); assert_eq!(sha_cold(&d.join("a/b").join(n), &never, &mut |_| {}).unwrap(), hex(&Sha256::digest(&b)), "{size}"); }
        assert!(free(&d).unwrap() > 0); assert!(matches!(place(&d, "a/b/2").unwrap().1, Here::File(4096))); assert!(matches!(place(&d, "a/b").unwrap().1, Here::Other)); assert!(matches!(place(&d, "a/b/2/x").unwrap().1, Here::Other)); assert!(matches!(place(&d, "q/r").unwrap().1, Here::Nothing));
        for n in ["0", "1", "2", "3"] { remove(&d, &format!("a/b/{n}")).unwrap(); } assert!(d.join("a/b").exists()); remove(&d, "a/b/4").unwrap(); assert!(!d.join("a").exists() && d.exists()); fs::remove_dir_all(d).unwrap();
    }
}
