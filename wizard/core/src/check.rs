//! Read a finished stick back and compare it with its lists. Changes nothing.
use crate::fetch::STOPPED;
use crate::folder::{self, Here, Lists, STAGE, place};
use crate::make::Progress;
use crate::target::Target;
use crate::{Res, disks, hex, update};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Report {
    /// Files that are as they were listed.
    pub good: u64,
    pub missing: Vec<String>, pub damaged: Vec<String>,
    /// Files and folders (with a / at the end) that are not in the lists: yours, or left over. my-files is not looked at.
    pub unlisted: Vec<String>,
    /// "good", or begins with "damaged: " or with "not checked: ".
    pub boot: String,
    /// Which volume was read, and for each damaged file, by its name alone, its size and times when it was read (`folder::touched`). Give the report
    /// to `update::look_on` as it is: a yes to replacing a damaged file is a yes for that very file.
    #[serde(default)] pub volume: String, #[serde(default)] pub stamps: BTreeMap<String, String>,
}
/// The name of a file in `Report.damaged`, without the reason that may stand behind it.
pub fn name(damaged: &str) -> &str { damaged.strip_suffix(" (cannot be read)").or(damaged.strip_suffix(" (not a plain file)")).unwrap_or(damaged) }
type Tell<'a> = &'a (dyn Fn(Progress) + Sync);

pub fn run(folder: &Path, stop: &AtomicBool, tell: Tell) -> Res<Report> {
    let root = folder::root(folder)?;
    let stick = folder::Volume::of(&root)?;
    let r = whole(&root, stop, tell);
    // without its stick every file "cannot be read", and with another one in its place the report would be about neither
    if stick.still() || r.as_ref().is_err_and(|e| e == STOPPED) { r } else { Err("The stick was pulled out, or another drive is in its place now. The check is not finished. Plug the stick in again and check it once more.".into()) }
}
fn whole(root: &Path, stop: &AtomicBool, tell: Tell) -> Res<Report> {
    let l = Lists::read(root)?;
    // while an update is under way, the lists in its folder count, and manifest.json may be one step behind them
    let mut r = files(root, l.sums.values().map(|s| (s.0.as_str(), s.1.as_str())), &|n, h| l.allows(n, h) || n == "manifest.json" && folder::begun(root), stop, tell)?;
    strays(root, "", &l, &mut r.unlisted, 0)?;
    r.boot = match &unfinished(&l) { Some(w) => w.clone(), None => match if cfg!(test) { None } else { disks::boot_folder(root) } { Some(b) => mounted(&b, stop, tell)?, None => "not checked: The system does not show the boot partition. It can be compared with the permission of an administrator.".into() } };
    if stop.load(SeqCst) { return Err(STOPPED.into()) }
    r.volume = folder::volume(root); Ok(r)
}
/// The boot partition itself, compared with the release it came from. `t`: the partition, place 0 at its start.
/// `release`: used if the stick does not say what it should be, as sticks from older wizards do not.
pub fn boot(folder: &Path, t: &dyn Target, release: Option<&crate::release::Release>, stop: &AtomicBool, tell: Tell) -> Res<String> {
    let l = Lists::read(&folder::root(folder)?)?;
    if let Some(w) = unfinished(&l) { return Ok(w) }
    let (_, version) = l.versions();
    // the signed list counts more than what the stick says about itself
    let signed = release.filter(|r| r.version == version).map(folder::boot_note);
    let own = &l.manifest["boot"];
    let n = signed.as_ref().unwrap_or(own); let num = |k: &str| n[k].as_u64();
    let (Some(size), Some(menu_at), Some(sha)) = (num("size"), num("menu_at"), n["sha256"].as_str()) else { return Ok(format!("not checked: This stick does not say how its boot partition should be{}.", if version.is_empty() { String::new() } else { format!(", and the release found is not {version}") })) };
    if size == 0 || size > t.size() || menu_at % 512 != 0 { return Ok("damaged: The boot partition is smaller than what should be on it.".into()) }
    let got = update::boot_sum(t, size, menu_at, &l.menu(), stop, &mut |d| tell(Progress { phase: "verify", done: d, total: size, what: "the DDayOS system".into() }))?;
    Ok(if got == sha { "good".into() } else { "damaged: The boot partition is not as it was written. It may be damaged, or a system has changed something on it. An update with repair writes it again.".into() })
}
fn unfinished(l: &Lists) -> Option<String> { (l.manifest["boot"]["writing"] != Value::Null).then(|| "damaged: An update stopped while it wrote the boot partition. No PC can start from this stick until the update has run to its end. The files on it are fine.".into()) }

impl Report { fn bad(&mut self, root: &Path, name: &str, why: &str) { self.stamps.insert(name.into(), folder::touched(root, name)); self.damaged.push(format!("{name}{why}")); } }
/// Compare files with their checksums. `also`: is this other content right too?
fn files<'a>(root: &Path, list: impl Iterator<Item = (&'a str, &'a str)>, also: &dyn Fn(&str, &str) -> bool, stop: &AtomicBool, tell: Tell) -> Res<Report> {
    let mut r = Report::default(); let mut todo = vec![];
    for (n, sha) in list { let name = n.to_string(); match place(root, n) { Ok((p, Here::File(s))) => todo.push((p, s, sha, name)), Ok((_, Here::Nothing)) => r.missing.push(name), Ok((_, Here::Other)) => r.bad(root, &name, " (not a plain file)"), Err(_) => r.bad(root, &name, " (cannot be read)") } }
    let total = todo.iter().map(|t| t.1).sum(); let mut done = 0;
    for (p, size, sha, name) in todo {
        let start = done; let was = folder::touched(root, &name);
        let got = folder::sha_cold(&p, stop, &mut |n| { done += n; tell(Progress { phase: "verify", done: done.min(total), total, what: name.clone() }) });
        match got { Ok(h) if h == sha || also(&name, &h) => r.good += 1, Ok(_) => { r.stamps.insert(name.clone(), was); r.damaged.push(name) } Err(e) if e == STOPPED => return Err(e), Err(_) => { r.damaged.push(format!("{name} (cannot be read)")); r.stamps.insert(name, was); } }
        done = start + size;
    }
    Ok(r)
}
/// What is there without being listed. A folder without any file of ours is named once, and not looked into.
fn strays(dir: &Path, front: &str, l: &Lists, out: &mut Vec<String>, deep: usize) -> Res<()> {
    let mut known: HashSet<String> = HashSet::new();
    for k in l.sums.keys().chain(l.next.keys()) { let mut at = 0; while let Some(i) = k[at..].find('/') { at += i + 1; known.insert(k[..at].into()); } }
    fn walk(dir: &Path, front: &str, l: &Lists, known: &HashSet<String>, out: &mut Vec<String>, deep: usize) -> std::io::Result<()> {
        let mut all: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?; all.sort_by_key(|e| e.file_name());
        for e in all {
            let name = format!("{front}{}", e.file_name().to_string_lossy()); let key = folder::fold(&name);
            // my-files, and what systems put on every stick by themselves
            if front.is_empty() && ["my-files", "sha256sums", "system volume information", "$recycle.bin", ".trashes", ".spotlight-v100", ".fseventsd", ".trash-1000", "lost+found", "lost.dir"].contains(&key.as_str()) { continue }
            let last = key.rsplit('/').next().unwrap_or(""); if folder::litter(last) { continue }
            let shown: String = name.chars().filter(|c| !c.is_control()).collect();
            let m = fs::symlink_metadata(e.path())?;
            if front.is_empty() && key == STAGE {
                if folder::unfinished(dir) { out.push(format!("{shown}/ (from an update that did not finish)")); }
                else if !m.is_dir() || fs::read_dir(e.path())?.flatten().any(|x| !folder::litter(&x.file_name().to_string_lossy())) { out.push(format!("{shown}/")); }
            }
            else if m.is_dir() { if known.contains(&format!("{key}/")) && deep < 40 { walk(&e.path(), &format!("{name}/"), l, known, out, deep + 1)?; } else { out.push(format!("{shown}/")); } }
            else if !l.sums.contains_key(&key) && !l.next.contains_key(&key) { out.push(shown); }
        }
        Ok(())
    }
    walk(dir, front, l, &known, out, deep).map_err(crate::text("The folders on the stick could not be read"))
}
/// The boot partition as the system shows it, compared with its own list.
fn mounted(b: &Path, stop: &AtomicBool, tell: Tell) -> Res<String> {
    let no = "not checked: The system does not let this program read the boot partition.".to_string();
    let (Ok(root), Ok(list)) = (folder::root(b), fs::read_to_string(b.join("SHA256SUMS"))) else { return Ok(no) };
    let list: Option<Vec<(&str, &str)>> = list.lines().map(|l| l.split_once("  ").map(|(h, n)| (n.trim_start_matches("./"), h)).filter(|x| x.1.len() == hex(&[0; 32]).len())).collect();
    let Some(list) = list.filter(|l| !l.is_empty()) else { return Ok("damaged: The list of files in the boot partition cannot be used.".into()) };
    let r = files(&root, list.into_iter(), &|_, _| false, stop, tell)?;
    let bad: Vec<&String> = r.missing.iter().chain(&r.damaged).collect();
    Ok(if bad.is_empty() { "good".into() } else { format!("damaged: {} files in the boot partition are missing or wrong, for example {}. An update with repair writes it again.", bad.len(), bad[0]) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::sync::Mutex;
    #[test]
    fn finds_what_is_wrong() {
        let d = std::env::temp_dir().join(format!("ddwiz-{}", hex(&crate::random::<6>()))); let no = AtomicBool::new(false); let quiet = |_: Progress| {};
        for n in ["docs/zim", "my-files/deep", "own/deep", "docs/mine"] { fs::create_dir_all(d.join(n)).unwrap(); }
        for n in ["README.txt", "docs/zim/a", "docs/zim/b", "docs/zim/c", "my-files/deep/x", "own/deep/x", "docs/mine/x", "docs/extra", "docs/._extra", ".DS_Store"] { fs::write(d.join(n), "abc").unwrap(); }
        let h = hex(&Sha256::digest("abc")); let m = "{\"items\": []}"; fs::write(d.join("manifest.json"), m).unwrap();
        let sums = format!("{h}  README.txt\n{h}  docs/zim/a\n{h}  docs/zim/b\n{h}  docs/zim/c\n{}  manifest.json\n", hex(&Sha256::digest(m))); fs::write(d.join("SHA256SUMS"), &sums).unwrap();
        let seen = Mutex::new(vec![]); let r = run(&d, &no, &|p| seen.lock().unwrap().push((p.phase, p.done, p.total))).unwrap();
        assert_eq!((r.good, r.missing.len(), r.damaged.len(), r.unlisted), (5, 0, 0, vec!["docs/extra".to_string(), "docs/mine/".into(), "own/".into()])); assert!(r.boot.starts_with("not checked: ")); assert!(seen.lock().unwrap().iter().all(|p| p.0 == "verify" && p.1 <= p.2));
        fs::write(d.join("docs/zim/a"), "abd").unwrap(); fs::remove_file(d.join("docs/zim/b")).unwrap(); fs::write(d.join("docs/zim/c"), "ab").unwrap();
        let r = run(&d, &no, &quiet).unwrap(); assert_eq!((r.good, r.missing, r.damaged), (2, vec!["docs/zim/b".to_string()], vec!["docs/zim/a".to_string(), "docs/zim/c".into()]));
        assert_eq!(run(&d, &AtomicBool::new(true), &quiet).unwrap_err(), STOPPED);
        for bad in ["../../etc/passwd", "/etc/passwd", "C:/x", "my-files/deep/x"] { fs::write(d.join("SHA256SUMS"), format!("{sums}{h}  {bad}\n")).unwrap(); assert!(run(&d, &no, &quiet).unwrap_err().contains("damaged"), "{bad}"); }
        fs::remove_file(d.join("SHA256SUMS")).unwrap(); assert!(run(&d, &no, &quiet).is_err()); fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_boot_partition_shown_as_a_folder() {
        let d = std::env::temp_dir().join(format!("ddwiz-{}", hex(&crate::random::<6>()))); let no = AtomicBool::new(false); let h = hex(&Sha256::digest("abc")); fs::create_dir_all(d.join("live")).unwrap(); fs::write(d.join("live/vmlinuz"), "abc").unwrap();
        assert!(mounted(&d, &no, &|_| {}).unwrap().starts_with("not checked: ")); fs::write(d.join("SHA256SUMS"), format!("{h}  ./live/vmlinuz\n")).unwrap(); assert_eq!(mounted(&d, &no, &|_| {}).unwrap(), "good");
        fs::write(d.join("live/vmlinuz"), "x").unwrap(); assert!(mounted(&d, &no, &|_| {}).unwrap().contains("live/vmlinuz")); fs::write(d.join("SHA256SUMS"), "?").unwrap(); assert!(mounted(&d, &no, &|_| {}).unwrap().starts_with("damaged: ")); fs::remove_dir_all(d).unwrap();
    }
}
