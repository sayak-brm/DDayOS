//! What this PC remembers of releases it has used, so that nobody can pass off an old one as the newest.
//!
//! - For each release key the highest number accepted. By key, because a thief could sign a list with a gigantic number: after a
//!   change of the key, counting starts again. And because two wizards of different age on one PC may use different keys.
//! - For each backup key the newest key notice, with its signature. It is checked again every time, so this file cannot bring in a key.
//! - Two copies, each with a checksum, each written beside the old one and then renamed. A cut or a bad sector costs one copy at most.
//! - Entries only ever go up, so copies are joined by taking the higher ones. Two wizards at the same time do not disturb each other.
//! - If both copies are broken the wizard goes on with what is built into it, and says so. Refusing would lock people out because of
//!   a disk error, and whoever can write this file on purpose could change the wizard itself as well.
use crate::release::{MOST, Notice, is_day, key_in};
use crate::{Res, hex};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

const FILES: [&str; 2] = ["releases.json", "releases-copy.json"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen { pub serial: u64, pub made: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stored { pub notice: String, pub signature: String }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Book { format: u32, releases: BTreeMap<String, Seen>, notices: BTreeMap<String, Stored> }
enum Copy { Missing, Good(Book), /** from a later wizard, with another format */ Later, Broken }

impl Stored { fn read(&self, backup: &str) -> Res<Notice> { Notice::read(self.notice.as_bytes(), &self.signature, backup) } }
impl Book {
    /// The last line is the checksum of everything before it.
    fn parse(b: &[u8]) -> Copy {
        let Some((body, sum)) = std::str::from_utf8(b).ok().and_then(|t| t.trim_end().rsplit_once('\n')) else { return Copy::Broken };
        if hex(&Sha256::digest(body)) != sum { return Copy::Broken }
        match serde_json::from_str::<Value>(body) { Ok(v) if v["format"].as_u64().is_some_and(|f| f > 1) => return Copy::Later, Ok(_) => {} Err(_) => return Copy::Broken }
        match serde_json::from_str::<Book>(body) {
            Ok(b) if b.format == 1 && b.releases.iter().all(|(k, s)| key_in(k).is_ok() && (1..=MOST).contains(&s.serial) && is_day(&s.made)) && b.notices.iter().all(|(k, s)| s.read(k).is_ok()) => Copy::Good(b),
            _ => Copy::Broken,
        }
    }
    fn text(&self) -> Res<String> { let b = serde_json::to_string(self).map_err(|e| e.to_string())?; Ok(format!("{b}\n{}\n", hex(&Sha256::digest(&b)))) }
    fn join(&mut self, other: Book) {
        for (k, s) in other.releases { if self.releases.get(&k).is_none_or(|o| o.serial < s.serial) { self.releases.insert(k, s); } }
        for (k, s) in other.notices { let n = |s: &Stored| s.read(&k).map_or(0, |n| n.number); if self.notices.get(&k).is_none_or(|o| n(o) < n(&s)) { self.notices.insert(k, s); } }
    }
}

pub struct Memory { folder: Option<PathBuf>, book: Book, later: bool }
impl Memory {
    pub fn open(folder: Option<&Path>, notes: &mut Vec<String>) -> Memory {
        let mut m = Memory { folder: folder.map(Path::to_path_buf), book: Book { format: 1, ..Default::default() }, later: false };
        if folder.is_none() { say(notes, "This PC gave the wizard no place for its settings. It cannot notice if it is offered an older release than last time."); }
        let (good, broken) = m.join_copies();
        if m.later { say(notes, "A newer wizard was used on this PC, and this one cannot read what it remembered about releases. Use the newer wizard."); }
        else if broken && !good { say(notes, &format!("What the wizard remembered about earlier releases on this PC is damaged. It starts again with what is built into it. Compare the release it found with the newest one on the project page. (Folder: {})", m.folder.as_deref().unwrap_or(Path::new("")).display())); }
        m
    }
    /// Is there a good copy, and is there a broken one?
    fn join_copies(&mut self) -> (bool, bool) {
        let (mut good, mut broken) = (false, false);
        for f in FILES { match self.folder.as_ref().map_or(Copy::Missing, |d| read(&d.join(f))) { Copy::Good(b) => { good = true; self.book.join(b) } Copy::Later => self.later = true, Copy::Broken => broken = true, Copy::Missing => {} } }
        (good, broken)
    }
    pub fn seen(&self, key: &str) -> Option<&Seen> { self.book.releases.get(key) }
    pub fn notice(&self, backup: &str) -> Option<Notice> { self.book.notices.get(backup)?.read(backup).ok() }
    pub fn add_release(&mut self, key: &str, serial: u64, made: &str, notes: &mut Vec<String>) { self.add(Book { releases: BTreeMap::from([(key.into(), Seen { serial, made: made.into() })]), ..Default::default() }, notes) }
    pub fn add_notice(&mut self, backup: &str, notice: String, signature: String, notes: &mut Vec<String>) { self.add(Book { notices: BTreeMap::from([(backup.into(), Stored { notice, signature })]), ..Default::default() }, notes) }
    fn add(&mut self, b: Book, notes: &mut Vec<String>) {
        self.book.join(b);
        if let Err(e) = self.save() { say(notes, &format!("The wizard could not remember this release ({e}). It cannot notice if it is offered an older one next time.")); }
    }
    fn save(&mut self) -> Res<()> {
        self.join_copies(); // another wizard may have written since
        let Some(d) = self.folder.clone().filter(|_| !self.later) else { return Ok(()) };
        let text = self.book.text()?;
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        for f in FILES { let f = d.join(f); if std::fs::read(&f).is_ok_and(|b| b == text.as_bytes()) { continue } write(&f, text.as_bytes()).map_err(|e| format!("{}: {e}", f.display()))?; }
        Ok(())
    }
}
fn say(notes: &mut Vec<String>, s: &str) { if !notes.iter().any(|n| n == s) { notes.push(s.into()); } }
fn read(f: &Path) -> Copy {
    let mut b = vec![];
    match std::fs::File::open(f).and_then(|h| h.take((1 << 20) + 1).read_to_end(&mut b)) { Ok(n) if n <= 1 << 20 => Book::parse(&b), Err(e) if e.kind() == ErrorKind::NotFound => Copy::Missing, _ => Copy::Broken }
}
/// Beside the old file, then in its place: whoever reads it finds the old one or the new one, never half of one.
pub(crate) fn write(f: &Path, b: &[u8]) -> std::io::Result<()> {
    let t = f.with_extension(format!("{}.tmp", hex(&crate::random::<4>())));
    let r = std::fs::File::options().write(true).create_new(true).open(&t).and_then(|mut h| { h.write_all(b)?; h.sync_all() }).and_then(|()| std::fs::rename(&t, f));
    if r.is_err() { let _ = std::fs::remove_file(&t); }
    r
}

/// The folder for this, the same one for the window and the command line.
pub fn settings() -> Option<PathBuf> {
    let v = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let d = if cfg!(windows) { v("APPDATA") } else if cfg!(target_os = "macos") { v("HOME").map(|h| h.join("Library/Application Support")) } else { v("XDG_CONFIG_HOME").or_else(|| v("HOME").map(|h| h.join(".config"))) };
    d.map(|d| d.join("ddayos-wizard"))
}
