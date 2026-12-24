//! Never run on a real Mac by the author. Compiled and unit tested only.
use super::{Found, Stick};
use crate::Res;
use crate::target::{Target, check};
use plist::Value;
use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;
use std::process::Command;

fn diskutil(args: &[&str]) -> Res<Value> {
    let o = Command::new("/usr/sbin/diskutil").args(args).output().map_err(|e| format!("diskutil could not be started: {e}"))?;
    Value::from_reader(io::Cursor::new(o.stdout)).map_err(|_| "The list of drives could not be read.".into())
}
/// Serial numbers by drive name, from the USB tree.
fn serials() -> Vec<(String, String)> {
    let mut out = vec![];
    fn walk(v: &serde_json::Value, serial: &str, out: &mut Vec<(String, String)>) {
        match v {
            serde_json::Value::Array(a) => for x in a { walk(x, serial, out) },
            serde_json::Value::Object(o) => {
                let s = o.get("serial_num").or(o.get("USBDeviceKeySerialNumber")).and_then(|s| s.as_str()).unwrap_or(serial);
                if let Some(b) = o.get("bsd_name").and_then(|b| b.as_str()) { out.push((b.into(), s.trim().into())) }
                for x in o.values() { walk(x, s, out) }
            }
            _ => {}
        }
    }
    for kind in ["SPUSBDataType", "SPUSBHostDataType"] {
        if let Ok(o) = Command::new("/usr/sbin/system_profiler").args([kind, "-json"]).output() { if let Ok(v) = serde_json::from_slice(&o.stdout) { walk(&v, "", &mut out) } }
    }
    out
}
pub fn find() -> Res<Vec<Found>> {
    let l = diskutil(&["list", "-plist", "external", "physical"])?;
    let serials = serials();
    let mut out = vec![];
    for id in l.as_dictionary().and_then(|d| d.get("WholeDisks")).and_then(|w| w.as_array()).into_iter().flatten().filter_map(|d| d.as_string()) {
        let i = diskutil(&["info", "-plist", id])?;
        let Some(i) = i.as_dictionary() else { continue };
        let t = |k: &str| i.get(k).and_then(|v| v.as_string()).unwrap_or("").to_string();
        let b = |k: &str| i.get(k).and_then(|v| v.as_boolean()).unwrap_or(false);
        let n = |k: &str| i.get(k).and_then(|v| v.as_unsigned_integer()).unwrap_or(0);
        let parts = l.as_dictionary().and_then(|d| d.get("AllDisksAndPartitions")).and_then(|a| a.as_array()).into_iter().flatten().filter_map(|d| d.as_dictionary()).find(|d| d.get("DeviceIdentifier").and_then(|x| x.as_string()) == Some(id));
        let holds: Vec<String> = parts.and_then(|d| d.get("Partitions")).and_then(|p| p.as_array()).into_iter().flatten().filter_map(|p| p.as_dictionary()?.get("VolumeName")?.as_string().map(str::to_string)).collect();
        out.push(Found { id: id.into(), name: t("MediaName"), serial: serials.iter().find(|s| s.0 == id).map(|s| s.1.clone()).unwrap_or_default(), size: n("Size").max(n("TotalSize")), holds: holds.join(", "),
            usb: t("BusProtocol") == "USB", removable: b("RemovableMedia"), system: b("Internal") || b("SystemImage"), readonly: !b("WritableMedia"), sector: n("DeviceBlockSize") as u32 });
    }
    Ok(out)
}
struct Raw { file: File, size: u64, id: String }
pub fn open(s: &Stick) -> Res<Box<dyn Target>> {
    if !s.id.strip_prefix("disk").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) { return Err("Odd drive name.".into()) }
    if !Command::new("/usr/sbin/diskutil").args(["unmountDisk", &s.id]).status().is_ok_and(|s| s.success()) { return Err("The stick is in use by another program. Close it and try again. Nothing was written.".into()) }
    let file = File::options().read(true).write(true).open(format!("/dev/r{}", s.id)).map_err(|e| format!("The stick could not be opened: {e}. macOS may ask you to allow access to removable volumes."))?;
    Ok(Box::new(Raw { file, size: s.size, id: s.id.clone() }))
}
impl Target for Raw {
    fn size(&self) -> u64 { self.size }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { check(at, b.len(), self.size)?; self.file.read_exact_at(b, at) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { check(at, b.len(), self.size)?; self.file.write_all_at(b, at) }
    fn flush(&self) -> io::Result<()> { Ok(()) } // the raw device keeps nothing in memory
    fn finish(&self) -> io::Result<()> { let _ = Command::new("/usr/sbin/diskutil").args(["mountDisk", &self.id]).status(); Ok(()) }
}
