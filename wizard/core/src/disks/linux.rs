use super::{Found, Stick};
use crate::Res;
use crate::target::{Target, check};
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::process::Command;

pub fn find() -> Res<Vec<Found>> {
    let run = |mounts: &str| Command::new("lsblk").args(["-J", "-b", "-o", &format!("NAME,PKNAME,PATH,SIZE,MODEL,VENDOR,SERIAL,TRAN,RM,RO,TYPE,LOG-SEC,LABEL,FSTYPE,{mounts}")]).env("LC_ALL", "C").output();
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
        let mounts: Vec<String> = mine.iter().flat_map(|p| p["mountpoints"].as_array().cloned().unwrap_or_else(|| vec![p["mountpoint"].clone()])).map(|m| t(&m)).filter(|m| !m.is_empty()).collect();
        // mounted where only the system mounts things: this is not a stick someone plugged in
        let system = mounts.iter().any(|m| !["/media/", "/run/media/", "/mnt/"].iter().any(|p| m.starts_with(p)) && m != "/mnt");
        let holds: Vec<String> = mine.iter().filter(|p| !t(&p["fstype"]).is_empty()).map(|p| { let l = t(&p["label"]); if l.is_empty() { t(&p["fstype"]) } else { format!("{l} ({})", t(&p["fstype"])) } }).collect();
        out.push(Found { id: t(&d["path"]), name: format!("{} {}", t(&d["vendor"]), t(&d["model"])).trim().to_string(), serial: t(&d["serial"]), size: t(&d["size"]).parse().unwrap_or(0), holds: holds.join(", "),
            usb: t(&d["tran"]) == "usb", removable: yes(&d["rm"]), system, readonly: yes(&d["ro"]), sector: t(&d["log-sec"]).parse().unwrap_or(0) });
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
        assert!(parse(b"{}").is_err()); assert!(parse(br#"{"blockdevices":[{"path":"/dev/sdc","type":"disk","tran":"usb"}]}"#).is_err()); // no names: do not guess
    }
}

struct Raw { file: File, size: u64 }
const BLKRRPART: libc::c_ulong = 0x125F;
const BLKFLSBUF: libc::c_ulong = 0x1261;

pub fn open(s: &Stick) -> Res<Box<dyn Target>> {
    // Unmount whatever the desktop mounted by itself.
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    for m in mounts.lines().filter_map(|l| l.split(' ').next()).filter(|d| d.strip_prefix(&s.id).is_some_and(|r| r.strip_prefix('p').unwrap_or(r).chars().all(|c| c.is_ascii_digit()))) {
        let ok = Command::new("umount").arg(m).status().is_ok_and(|s| s.success());
        if !ok { return Err("The stick is in use by another program. Close it and try again. Nothing was written.".into()) }
    }
    // O_EXCL: the kernel refuses if anything still uses the drive
    let file = File::options().read(true).write(true).custom_flags(libc::O_EXCL).open(&s.id).map_err(|e| match e.raw_os_error() { Some(libc::EBUSY) => "The stick is in use by another program. Close it and try again. Nothing was written.".to_string(), _ => format!("The stick could not be opened: {e}") })?;
    Ok(Box::new(Raw { file, size: s.size }))
}
impl Target for Raw {
    fn size(&self) -> u64 { self.size }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { check(at, b.len(), self.size)?; self.file.read_exact_at(b, at) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { check(at, b.len(), self.size)?; self.file.write_all_at(b, at) }
    fn flush(&self) -> io::Result<()> { self.file.sync_data()?; if unsafe { libc::ioctl(self.file.as_raw_fd(), BLKFLSBUF as _, 0) } != 0 { return Err(io::Error::last_os_error()) } Ok(()) }
    fn finish(&self) -> io::Result<()> { self.flush()?; unsafe { libc::ioctl(self.file.as_raw_fd(), BLKRRPART as _, 0) }; Ok(()) } // if this fails, plugging in again does it
}
