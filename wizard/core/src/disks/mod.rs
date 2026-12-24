//! Finding USB sticks and opening one. The same rules as tools/write-image.ps1 and .sh, checked again by the helper
//! right before it opens the stick.
use crate::Res;
use crate::target::{Target, Window};
use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")] #[path = "linux.rs"] mod system;
#[cfg(target_os = "macos")] #[path = "macos.rs"] mod system;
#[cfg(windows)] #[path = "windows.rs"] mod system;

/// 256 GB sticks are the largest that are accepted: larger drives are more often a backup disk than a stick.
const LARGEST: u64 = 300 << 30;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stick {
    /// How the system calls it, for example \\.\PhysicalDrive9, /dev/sdb or disk4.
    pub id: String,
    pub name: String,
    pub serial: String,
    pub size: u64,
    /// What is on it now, for the person to recognise it.
    pub holds: String,
    /// Where the partition with the files is mounted. Empty when it is not mounted, or when this is not a DDayOS stick.
    #[serde(default)] pub folder: String,
    /// Why it cannot be used. Empty when it can.
    pub problem: String,
}

/// What a system tells about a drive.
#[derive(Clone, Debug, Default)]
struct Found { id: String, name: String, serial: String, size: u64, holds: String, usb: bool, removable: bool, system: bool, readonly: bool, sector: u32, folder: String, boot_folder: String }

fn judge(all: Vec<Found>) -> Vec<Stick> {
    let serials: Vec<String> = all.iter().filter(|f| f.usb).map(|f| f.serial.clone()).collect();
    all.into_iter().filter(|f| f.usb && f.size > 0).map(|f| {
        let same = serials.iter().filter(|s| **s == f.serial).count() > 1;
        let problem = if f.system { "This drive belongs to the running system." }
            else if !f.removable { "This is a USB hard disk, not a stick." }
            else if f.size > LARGEST { "Larger than 256 GB. Refused, in case it is not a stick." }
            else if f.serial.is_empty() { "It has no serial number, so it cannot be told apart safely." }
            else if same { "Two drives have this serial number. Unplug the other one." }
            else if f.readonly { "It is write-protected." }
            else if f.sector != 512 { "It has an unusual sector size." }
            else { "" };
        Stick { id: f.id, name: f.name, serial: f.serial, size: f.size, holds: f.holds, folder: f.folder, problem: problem.into() }
    }).collect()
}

/// All USB drives, usable or not.
pub fn list() -> Res<Vec<Stick>> { Ok(judge(system::find()?)) }

/// Is this how the system calls a whole drive, and nothing else? It may come from a command line.
pub fn good_id(id: &str) -> bool {
    let (start, ok): (&str, fn(&u8) -> bool) = if cfg!(windows) { ("\\\\.\\PhysicalDrive", u8::is_ascii_digit) } else if cfg!(target_os = "macos") { ("disk", u8::is_ascii_digit) } else { ("/dev/", u8::is_ascii_alphanumeric) };
    id.strip_prefix(start).is_some_and(|n| (1..=if cfg!(target_os = "linux") { 32 } else { 3 }).contains(&n.len()) && n.as_bytes().iter().all(ok))
}
const OTHER: &str = "A different drive is in that place now. Nothing was written.";
/// Look again, and open the stick only if exactly this one is still there and nothing speaks against it. Each system then makes sure that
/// what it has opened is this stick, as it may be swapped between looking and opening.
pub fn open(id: &str, serial: &str, size: u64) -> Res<Box<dyn Target>> { system::open(&same(id, serial, size)?) }
fn same(id: &str, serial: &str, size: u64) -> Res<Stick> {
    if !good_id(id) { return Err("Odd drive name. Nothing was written.".into()) }
    let s = list()?.into_iter().find(|s| s.id == id).ok_or("The stick is no longer there. Nothing was written.")?;
    if serial.is_empty() || s.serial != serial || s.size != size { return Err(OTHER.into()) }
    if !s.problem.is_empty() { return Err(format!("{} Nothing was written.", s.problem)) }
    Ok(s)
}
/// Only the boot partition of a finished stick, and the mark of Limine at its start. The partition with the files stays mounted.
/// `write`: false only looks at it, and then nothing is unmounted at all.
pub fn open_boot(id: &str, serial: &str, size: u64, write: bool) -> Res<(Box<dyn Target>, String)> {
    let s = same(id, serial, size)?;
    let disk = system::peek(&s)?;
    let (start, len) = crate::gpt::boot_part(&*disk)?;
    let limine = crate::gpt::limine_on(&*disk).map_err(crate::text("Reading from the stick failed"))?;
    Ok((if write {
        let part = system::open_part(&s, start, len)?;
        // held now: is it still the place the table names?
        if crate::gpt::boot_part(&*system::peek(&s)?)? != (start, len) { return Err(OTHER.into()) }
        part
    } else { Box::new(Window::new(disk, start, len).map_err(|e| e.to_string())?) }, limine))
}
/// Do both paths lead to the same folder?
pub fn same_folder(a: &std::path::Path, b: &std::path::Path) -> bool { matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b) }
/// The stick a mounted folder is on.
pub fn of_folder(folder: &std::path::Path) -> Res<Option<Stick>> { Ok(list()?.into_iter().find(|s| !s.folder.is_empty() && same_folder(s.folder.as_ref(), folder))) }
/// Where the boot partition of the same stick can be read as a folder, if the system shows it at all.
pub fn boot_folder(folder: &std::path::Path) -> Option<std::path::PathBuf> { system::find().ok()?.into_iter().find(|f| !f.folder.is_empty() && same_folder(f.folder.as_ref(), folder)).map(|f| f.boot_folder).filter(|b| !b.is_empty()).map(Into::into) }
/// Is this mounted partition the one with the files of a DDayOS stick?
#[allow(dead_code)] fn is_ours(mount: &str, label: &str) -> bool { label == "DDAYOS" || label == "ddayos-data" || ["manifest.json", "SHA256SUMS", "START-HERE.html"].iter().all(|n| std::path::Path::new(mount).join(n).is_file()) }

#[cfg(test)]
mod tests {
    use super::*;
    fn f(id: &str, serial: &str) -> Found { Found { id: id.into(), serial: serial.into(), size: 32 << 30, usb: true, removable: true, sector: 512, ..Default::default() } }
    fn why(v: Vec<Found>) -> Vec<bool> { judge(v).iter().map(|s| s.problem.is_empty()).collect() }
    #[test]
    fn only_plain_sticks_pass() {
        assert_eq!(why(vec![f("a", "1"), f("b", "2")]), [true, true]);
        assert_eq!(why(vec![Found { usb: false, ..f("internal", "1") }]), Vec::<bool>::new());
        assert_eq!(why(vec![Found { size: 0, ..f("empty card reader", "1") }]), Vec::<bool>::new());
        for bad in [Found { system: true, ..f("a", "1") }, Found { removable: false, ..f("a", "1") }, Found { size: 1 << 40, ..f("a", "1") }, f("a", ""), Found { readonly: true, ..f("a", "1") }, Found { sector: 4096, ..f("a", "1") }] { assert_eq!(why(vec![bad.clone()]), [false], "{bad:?}"); }
        assert_eq!(why(vec![f("a", "same"), f("b", "same"), f("c", "3")]), [false, false, true]);
        // the twin counts even if it could not be used itself
        assert_eq!(why(vec![f("a", "same"), Found { size: 0, ..f("b", "same") }]), [false]);
    }
    #[test]
    fn opening_needs_the_right_drive() { assert!(open("no such drive", "1", 1).is_err()); assert!(open_boot("no such drive", "1", 1, true).is_err()); assert!(of_folder(&std::env::temp_dir()).is_ok_and(|s| s.is_none()) || list().is_err()); }
}
