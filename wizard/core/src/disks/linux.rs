use super::{Found, Stick};
use crate::Res;
use crate::target::{Target, check};
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::process::Command;

pub fn find() -> Res<Vec<Found>> {
    let run = |mounts: &str| Command::new("lsblk").args(["-J", "-b", "-o", &format!("NAME,PKNAME,PATH,SIZE,MODEL,VENDOR,SERIAL,TRAN,RM,RO,TYPE,LOG-SEC,LABEL,PARTLABEL,FSTYPE,{mounts}")]).env("LC_ALL", "C").output();
    let mut o = run("MOUNTPOINTS").map_err(|e| format!("lsblk could not be started: {e}"))?;
    if !o.status.success() { o = run("MOUNTPOINT").map_err(|e| e.to_string())?; } // before util-linux 2.37
    parse(&o.stdout)
}
/// lsblk nests partitions below their drive or lists them flat, depending on version and columns. Both are read:
/// everything that descends from a drive, by nesting or by PKNAME, belongs to it.
fn parse(json: &[u8]) -> Res<Vec<Found>> {
    use serde_json::Value;
    let v: Value = serde_json::from_slice(json).map_err(|_| "The list of drives could not be read.")?;
    let t = |v: &Value| match v { Value::String(s) => s.trim().to_string(), Value::Null => String::new(), v => v.to_string() };
    let yes = |v: &Value| v.as_bool().unwrap_or_else(|| t(v) == "1");
    fn flat<'a>(d: &'a Value, parent: &str, out: &mut Vec<(String, &'a Value)>) {
        let p = d["pkname"].as_str().unwrap_or(parent).to_string(); out.push((p, d));
        for c in d["children"].as_array().into_iter().flatten() { flat(c, d["name"].as_str().unwrap_or(""), out) }
    }
    let mut all = vec![]; for d in v["blockdevices"].as_array().ok_or("The list of drives could not be read.")? { flat(d, "", &mut all) }
    let mut out = vec![];
    for (_, d) in all.iter().filter(|(_, d)| t(&d["type"]) == "disk") {
        let mut mine: Vec<&Value> = vec![d]; let mut k = 0;
        while k < mine.len() { let name = t(&mine[k]["name"]); if name.is_empty() { return Err("The list of drives could not be read.".into()) } for (p, c) in &all { if *p == name && !mine.iter().any(|m| std::ptr::eq(*m, *c)) { mine.push(c) } } k += 1; }
        let of = |p: &Value| -> Vec<String> { p["mountpoints"].as_array().cloned().unwrap_or_else(|| vec![p["mountpoint"].clone()]).iter().map(t).filter(|m| !m.is_empty()).collect() };
        let mounts: Vec<String> = mine.iter().flat_map(|p| of(p)).collect();
        let find = |yes: &dyn Fn(&Value, &str) -> bool| mine.iter().find_map(|p| of(p).into_iter().find(|m| m.starts_with('/') && yes(p, m))).unwrap_or_default();
        let folder = find(&|p, _| t(&p["partlabel"]) == "ddayos-data"); let folder = if folder.is_empty() { find(&|p, m| super::is_ours(m, &t(&p["label"]))) } else { folder };
        let boot_folder = find(&|p, _| t(&p["partlabel"]) == "ddayos-boot" || t(&p["label"]) == "DDAYBOOT");
        // mounted where only the system mounts things: this is not a stick someone plugged in
        let system = mounts.iter().any(|m| !["/media/", "/run/media/", "/mnt/"].iter().any(|p| m.starts_with(p)) && m != "/mnt");
        let holds: Vec<String> = mine.iter().filter(|p| !t(&p["fstype"]).is_empty()).map(|p| { let l = t(&p["label"]); if l.is_empty() { t(&p["fstype"]) } else { format!("{l} ({})", t(&p["fstype"])) } }).collect();
        out.push(Found { id: t(&d["path"]), name: format!("{} {}", t(&d["vendor"]), t(&d["model"])).trim().to_string(), serial: t(&d["serial"]), size: t(&d["size"]).parse().unwrap_or(0), holds: holds.join(", "),
            usb: t(&d["tran"]) == "usb", removable: yes(&d["rm"]), system, readonly: yes(&d["ro"]), sector: t(&d["log-sec"]).parse().unwrap_or(0), folder, boot_folder });
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    const DISK: &str = r#""name":"sdc","path":"/dev/sdc","size":8589934592,"model":"Stick","vendor":"X","serial":"S1","tran":"usb","rm":true,"ro":false,"type":"disk","log-sec":512,"label":null,"fstype":null,"mountpoints":[null]"#;
    fn part(n: u8, mount: &str) -> String { format!(r#""name":"sdc{n}","path":"/dev/sdc{n}","size":1,"tran":null,"rm":true,"ro":false,"type":"part","log-sec":512,"label":"L{n}","fstype":"vfat","mountpoints":[{mount}]"#) }
    #[test]
    fn partitions_belong_to_their_drive_in_both_forms() {
        for (mount, system) in [("\"/run/live/medium\"", true), ("\"/\"", true), ("\"/home\"", true), ("\"[SWAP]\"", true), ("\"/media/me/STICK\"", false), ("null", false)] {
            let nested = format!(r#"{{"blockdevices":[{{{DISK},"pkname":null,"children":[{{{},"pkname":"sdc"}},{{{},"pkname":"sdc"}}]}}]}}"#, part(1, "null"), part(2, mount));
            let flat = format!(r#"{{"blockdevices":[{{{DISK},"pkname":null}},{{{},"pkname":"sdc"}},{{{},"pkname":"sdc"}}]}}"#, part(1, "null"), part(2, mount));
            for j in [nested, flat] { let f = &parse(j.as_bytes()).unwrap()[0]; assert_eq!((f.system, f.holds.as_str(), f.usb, f.removable), (system, "L1 (vfat), L2 (vfat)", true, true), "{mount}"); }
        }
        let named = |n: u8, label: &str, mount: &str| part(n, mount).replace("\"fstype\"", &format!("\"partlabel\":\"{label}\",\"fstype\""));
        let j = format!(r#"{{"blockdevices":[{{{DISK},"pkname":null}},{{{},"pkname":"sdc"}},{{{},"pkname":"sdc"}}]}}"#, named(1, "ddayos-data", "\"/media/me/DDAYOS\""), named(2, "ddayos-boot", "null,\"/media/me/DDAYBOOT\""));
        let f = &parse(j.as_bytes()).unwrap()[0]; assert_eq!((f.folder.as_str(), f.boot_folder.as_str()), ("/media/me/DDAYOS", "/media/me/DDAYBOOT"));
        assert!(parse(b"{}").is_err()); assert!(parse(br#"{"blockdevices":[{"path":"/dev/sdc","type":"disk","tran":"usb"}]}"#).is_err()); // no names: do not guess
    }
}

struct Raw { file: File, size: u64 }
const BLKRRPART: libc::c_ulong = 0x125F;
const BLKFLSBUF: libc::c_ulong = 0x1261;

/// A name can go to another stick between looking and opening. The kernel does not give the number of an open drive to another one,
/// so: is the name still this open drive, does it have this size, and is the drive of that name the right one by all rules?
fn still(mut file: File, path: &str, s: &Stick, size: u64) -> Res<File> {
    if !is_at(&file, path) || io::Seek::seek(&mut file, io::SeekFrom::End(0)).ok() != Some(size) { return Err(super::OTHER.into()) }
    super::same(&s.id, &s.serial, s.size)?; Ok(file)
}
fn is_at(file: &File, path: &str) -> bool { use std::os::unix::fs::{FileTypeExt, MetadataExt}; matches!((file.metadata(), std::fs::metadata(path)), (Ok(a), Ok(b)) if a.file_type().is_block_device() == b.file_type().is_block_device() && (a.dev(), a.ino(), a.rdev()) == (b.dev(), b.ino(), b.rdev())) }
#[test] fn an_open_drive_is_known_again() { let f = File::open("/dev/null").unwrap(); assert!(is_at(&f, "/dev/null")); assert!(!is_at(&f, "/dev/zero")); assert!(!is_at(&f, "/dev/sdzz")); assert!(still(f, "/dev/null", &Stick { id: "/dev/null".into(), ..Default::default() }, 0).is_err()); }

pub fn open(s: &Stick) -> Res<Box<dyn Target>> {
    // Unmount whatever the desktop mounted by itself.
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    for m in mounts.lines().filter_map(|l| l.split(' ').next()).filter(|d| d.strip_prefix(&s.id).is_some_and(|r| r.strip_prefix('p').unwrap_or(r).chars().all(|c| c.is_ascii_digit()))) {
        let ok = Command::new("umount").arg(m).status().is_ok_and(|s| s.success());
        if !ok { return Err("The stick is in use by another program. Close it and try again. Nothing was written.".into()) }
    }
    // O_EXCL: the kernel refuses if anything still uses the drive
    let file = File::options().read(true).write(true).custom_flags(libc::O_EXCL).open(&s.id).map_err(|e| match e.raw_os_error() { Some(libc::EBUSY) => "The stick is in use by another program. Close it and try again. Nothing was written.".to_string(), _ => format!("The stick could not be opened: {e}") })?;
    Ok(Box::new(Raw { file: still(file, &s.id, s, s.size)?, size: s.size }))
}
/// The whole drive, only for reading. Nothing is unmounted.
pub fn peek(s: &Stick) -> Res<Box<dyn Target>> {
    let file = File::open(&s.id).map_err(|e| format!("The stick could not be opened: {e}"))?;
    unsafe { libc::ioctl(file.as_raw_fd(), BLKFLSBUF as _, 0) }; // the drive and its partitions are remembered apart: forget what was read before an update
    Ok(Box::new(Raw { file: still(file, &s.id, s, s.size)?, size: s.size }))
}
/// One partition through its own device: the kernel keeps everything else out of reach, and the other partitions stay mounted.
pub fn open_part(s: &Stick, start: u64, len: u64) -> Res<Box<dyn Target>> {
    let disk = s.id.strip_prefix("/dev/").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric())).ok_or("Odd drive name.")?;
    let num = |p: std::path::PathBuf| std::fs::read_to_string(p).ok().and_then(|t| t.trim().parse::<u64>().ok());
    let name = std::fs::read_dir(format!("/sys/class/block/{disk}")).map_err(|e| e.to_string())?.flatten().filter(|e| e.path().join("partition").exists() && num(e.path().join("start")) == Some(start / 512) && num(e.path().join("size")) == Some(len / 512)).map(|e| e.file_name().to_string_lossy().into_owned()).next()
        .ok_or("The system does not show the boot partition. Pull the stick out, plug it in again and try once more.")?;
    let dev = format!("/dev/{name}");
    let busy = "The boot partition is in use by another program. Close it and try again. The boot partition was not changed.";
    for m in std::fs::read_to_string("/proc/self/mounts").unwrap_or_default().lines().filter_map(|l| l.split(' ').next()).filter(|d| *d == dev) { if !Command::new("umount").arg(m).status().is_ok_and(|s| s.success()) { return Err(busy.into()) } }
    let file = File::options().read(true).write(true).custom_flags(libc::O_EXCL).open(&dev).map_err(|e| if e.raw_os_error() == Some(libc::EBUSY) { busy.into() } else { format!("The boot partition could not be opened: {e}") })?;
    Ok(Box::new(Part(Raw { file: still(file, &dev, s, len)?, size: len })))
}
struct Part(Raw);
impl Target for Part {
    fn size(&self) -> u64 { self.0.size() }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { self.0.read(at, b) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { self.0.write(at, b) }
    fn flush(&self) -> io::Result<()> { self.0.flush() }
    fn finish(&self) -> io::Result<()> { self.0.flush() } // no new partitions to look at
}
impl Target for Raw {
    fn size(&self) -> u64 { self.size }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { check(at, b.len(), self.size)?; self.file.read_exact_at(b, at) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { check(at, b.len(), self.size)?; self.file.write_all_at(b, at) }
    fn flush(&self) -> io::Result<()> { self.file.sync_data()?; if unsafe { libc::ioctl(self.file.as_raw_fd(), BLKFLSBUF as _, 0) } != 0 { return Err(io::Error::last_os_error()) } Ok(()) }
    fn finish(&self) -> io::Result<()> { self.flush()?; unsafe { libc::ioctl(self.file.as_raw_fd(), BLKRRPART as _, 0) }; Ok(()) } // if this fails, plugging in again does it
}
