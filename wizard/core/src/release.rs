//! The signed list of a release: what it contains, how large it is and which checksums it must have.
//! `load` gets it, finds out with which key it must be signed, and refuses to go back to an older one.
use crate::fetch::{Base, Net};
use crate::folder::plain;
use crate::seen::Memory;
use crate::{Res, make, text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;

/// Made with minisign by the project owner. While this is the test key, the wizard says so in its window.
pub const KEY: &str = include_str!("../../release-key.pub");
/// Signs nothing but a notice that the release key has changed. The file has no key until the owner has made one.
const BACKUP: &str = include_str!("../../backup-key.pub");
/// The number of the release this wizard belongs to, and the number of the last key notice when it was built.
const NUMBERS: &str = include_str!("../../release-numbers.json");
/// Higher numbers are nonsense. JavaScript, too, can still count this far.
pub const MOST: u64 = 1_000_000_000;
pub fn is_test_key() -> bool { KEY.contains("TEST KEY") }

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Part { pub name: String, pub size: u64, pub sha256: String }
/// One zstd file, cut into parts because GitHub takes at most 2 GiB each.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Blob { pub parts: Vec<Part>, pub raw_size: u64, pub raw_sha256: String }
impl Blob { pub fn size(&self) -> u64 { self.parts.iter().map(|p| p.size).sum() } }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Item {
    pub id: String, pub title: String, pub group: String, pub size: u64, pub sha256: String, pub url: String, pub dest: String, pub licence: String, pub version: String,
    /// No clear licence: for private use, not to be passed on.
    #[serde(default)] pub private: bool,
    /// The publisher sometimes refuses downloads by a program: go on without it.
    #[serde(default)] pub optional: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Group { pub id: String, pub title: String, pub note: String }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Preset { pub id: String, pub title: String, pub note: String, pub stick_gb: u64, pub saved_mib: u64, pub zoom: u8, pub items: Vec<String> }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Region { pub name: String, pub continent: String, #[serde(default)] pub mb: u64, pub cells: BTreeMap<String, Vec<i32>> }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Limine { pub mbr: String, pub stage2: String, pub stage2_at: u64 }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Release {
    pub format: u32, /// one higher for each release
    pub serial: u64, /// the day the list was made
    pub made: String, pub version: String, pub boot: Blob, pub boot_mib: u64, /// where the one sector with the menu choice lies in the boot partition
    pub bootmenu_at: u64, pub limine: Limine, pub pack: Blob, pub groups: Vec<Group>, pub items: Vec<Item>, pub presets: Vec<Preset>, pub regions: BTreeMap<String, Region>,
    /// Address of a map build, with {date} in it.
    pub maps: String, pub world_mb: u64,
    /// Not in the list, but added by `load`: the key that signed it, and sentences the person should read.
    #[serde(default, skip_deserializing)] pub key: Key,
    #[serde(default, skip_deserializing)] pub notes: Vec<String>,
}
impl Release { pub fn signed(&self) -> Signed { Signed { serial: self.serial, key: self.key.clone() } } }

/// A release key and the number of the notice that brought it. 0: the first key, no notice yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Key { pub notice: u64, pub key: String }
/// Which release something came from, as it stands on a stick. Serial 0: not known.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Signed { pub serial: u64, #[serde(flatten)] pub key: Key }

/// "The project signs with another key from now on." Signed with the backup key.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Notice { pub format: u32, pub number: u64, pub made: String, pub release_key: String, #[serde(default)] pub reason: String }
impl Notice {
    pub fn read(notice: &[u8], signature: &str, backup: &str) -> Res<Notice> {
        verify(notice, signature, backup)?;
        let n: Notice = serde_json::from_slice(notice).map_err(|e| e.to_string())?;
        if n.format != 1 { return Err("it needs a newer wizard".into()) }
        if !(1..=MOST).contains(&n.number) || !is_day(&n.made) { return Err("its number or date is wrong".into()) }
        if bare(&n.release_key) == bare(backup) { return Err("it names the backup key itself".into()) }
        key_in(&n.release_key)?;
        Ok(n)
    }
    fn key(&self) -> Key { Key { notice: self.number, key: bare(&self.release_key).into() } }
}

/// What a wizard believes from the start.
struct Trust { key: Key, /** empty: none */ backup: String, least: u64 }
impl Trust {
    fn built_in() -> Res<Trust> {
        #[derive(Deserialize)] struct Numbers { serial: u64, notice: u64 }
        let n: Numbers = serde_json::from_str(NUMBERS).map_err(text("The numbers in this wizard are damaged"))?;
        Ok(Trust { key: Key { notice: n.notice, key: bare(KEY).into() }, backup: bare(BACKUP).into(), least: n.serial })
    }
}
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The text of a .pub file: releases of somebody else. Key notices and numbers of this project then have no say.
    pub key: Option<String>,
    /// Take an older release on purpose. Only from the command line, never by a button.
    pub allow_older: bool,
}

/// The list of the newest release at `base`. `settings`: where this PC remembers what it has used, see `seen::settings`.
pub fn load(net: &Net, base: &Base, settings: Option<&Path>, o: &Options) -> Res<Release> { load_as(net, base, settings, o, &Trust::built_in()?) }
fn load_as(net: &Net, base: &Base, settings: Option<&Path>, o: &Options, built_in: &Trust) -> Res<Release> {
    let never = AtomicBool::new(false);
    let mut notes = vec![];
    let mut memory = Memory::open(settings, &mut notes);
    let (key, least) = match &o.key {
        Some(k) => (Key { notice: 0, key: bare(k).into() }, 0),
        None => (newest_key(net, base, &mut memory, built_in, &mut notes)?, built_in.least),
    };
    let list = net.release_file(base, "release.json", &never).map_err(|e| if e.starts_with("Not found") { "There is no DDayOS release for this wizard yet. Look at the project page.".into() } else { e })?;
    let sig = net.release_file(base, "release.json.minisig", &never).map_err(|_| "The release list has no signature. Nothing from it is used.")?;
    let mut r = read(&list, &String::from_utf8_lossy(&sig), &key.key)?;
    let (serial, made) = (r.serial, &r.made);
    let older = if serial < least { Some(format!("This release is older than this wizard: it is number {serial}, from {made}, and the wizard came with number {least}.")) }
        else { memory.seen(&key.key).filter(|s| serial < s.serial).map(|s| format!("This release is older than one already used on this PC: it is number {serial}, from {made}. Number {} is from {}.", s.serial, s.made)) };
    match older {
        Some(w) if !o.allow_older => return Err(format!("{w} An old release can have known holes, so nothing from it is used. The newest one is on the project page. To take the old one on purpose, start the wizard from a command line with --allow-older.")),
        Some(w) => notes.push(format!("{w} It is used because of --allow-older.")),
        None => memory.add_release(&key.key, serial, made, &mut notes),
    }
    if over_a_year(made, &make::today()) { notes.push(format!("This release is from {made}, more than a year ago. Look at the project page for a newer one. If there is none, or the clock of this PC is wrong, go on.")); }
    (r.key, r.notes) = (key, notes);
    Ok(r)
}

/// The key that must have signed the release: the one from the newest notice known, otherwise the built-in one.
fn newest_key(net: &Net, base: &Base, memory: &mut Memory, t: &Trust, notes: &mut Vec<String>) -> Res<Key> {
    let never = AtomicBool::new(false);
    let known = memory.notice(&t.backup).map(|n| n.key()).filter(|k| k.notice > t.key.notice).unwrap_or(t.key.clone());
    if t.backup.is_empty() { notes.push("This wizard was built without a backup key, so it could not follow if the project had to change its signing key.".into()); }
    let bad = |why: String| format!("The notice about a new signing key (keys.json) of this release cannot be used: {why}. Nothing from the release is used, and the old key is not tried. If this stays so, get the newest wizard from the project page.");
    // Only a clear "not there" counts as no notice. Anything else could be somebody holding it back.
    let Some(b) = net.release_file_if_there(base, "keys.json", &never).map_err(|e| format!("Could not find out whether the project has changed its signing key. {e}"))? else { return Ok(known) };
    let sig = net.release_file_if_there(base, "keys.json.minisig", &never).map_err(&bad)?.ok_or_else(|| bad("it has no signature".into()))?;
    let sig = String::from_utf8_lossy(&sig).into_owned();
    let n = match Notice::read(&b, &sig, &t.backup) {
        Ok(n) => n,
        // It says exactly what is built in, so nothing is taken from it. Needed after a new backup key: the notice from before is
        // signed with the old one, must stay in the releases for old wizards, and must not lock out the new ones.
        Err(_) if t.key.notice > 0 && known == t.key && serde_json::from_slice::<Notice>(&b).is_ok_and(|n| n.key() == t.key) => return Ok(known),
        Err(e) => return Err(bad(e)),
    };
    if n.number < known.notice { return Err(bad(format!("it is number {}, and number {} is already known", n.number, known.notice))) }
    if n.number == known.notice && n.key() != known { return Err(bad(format!("there are two different ones with number {}", n.number))) }
    if n.number == known.notice {
        // built in here, but an older wizard on this PC may not know it yet
        if memory.notice(&t.backup).is_none() { memory.add_notice(&t.backup, String::from_utf8_lossy(&b).into_owned(), sig, notes); }
        return Ok(known)
    }
    // remembered before the list is looked at: from now on the old key is no longer good on this PC, whatever comes next
    memory.add_notice(&t.backup, String::from_utf8_lossy(&b).into_owned(), sig, notes);
    let why = plain(&n.reason); notes.push(format!("The project signs its releases with a new key since {}. The old one is no longer accepted.{}", n.made, if why.is_empty() { String::new() } else { format!(" The reason given: {why}") }));
    Ok(n.key())
}

pub(crate) fn is_day(d: &str) -> bool { d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }) }
/// Both like 2027-01-15.
fn over_a_year(made: &str, today: &str) -> bool { made[..4].parse::<u32>().is_ok_and(|y| format!("{:05}{}", y + 1, &made[4..]) < format!("0{today}")) }
/// The line with the key in the text of a .pub file, or nothing.
fn bare(file: &str) -> &str { file.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("untrusted comment")).unwrap_or("") }

/// The key in the text of a .pub file. Only the older kind of minisign (Ed25519, begins with RW) can be read.
pub(crate) fn key_in(file: &str) -> Res<minisign_verify::PublicKey> {
    match bare(file) { "" => Err("This wizard was built without a key for this.".into()), l => minisign_verify::PublicKey::from_base64(l).map_err(text("The key is damaged or of another kind")) }
}
fn verify(b: &[u8], signature: &str, key: &str) -> Res<()> {
    let sig = minisign_verify::Signature::decode(signature).map_err(text("the signature is damaged"))?;
    key_in(key)?.verify(b, &sig, false).map_err(|_| "it is not signed with the right key".to_string())
}

pub fn read(list: &[u8], signature: &str, key: &str) -> Res<Release> {
    verify(list, signature, key).map_err(|e| format!("The release list is not signed by the DDayOS project ({e}). Nothing from it is used."))?;
    let r: Release = serde_json::from_slice(list).map_err(text("The release list cannot be read"))?;
    if r.format != 1 { return Err("This release needs a newer wizard. Get it from the project page.".into()) }
    if !(1..=MOST).contains(&r.serial) || !is_day(&r.made) { return Err("The release list has a wrong number or date.".into()) }
    let ok = |s: &str| !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c));
    if !r.boot.parts.iter().chain(&r.pack.parts).all(|p| ok(&p.name)) || r.bootmenu_at % 512 != 0 { return Err("The release list has an odd entry.".into()) }
    Ok(r)
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
