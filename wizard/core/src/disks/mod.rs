//! Finding USB sticks and opening one. The same rules as tools/write-image.ps1 and .sh, checked again by the helper
//! right before it opens the stick.
use crate::Res;
use crate::target::Target;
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
    /// Why it cannot be used. Empty when it can.
    pub problem: String,
}

/// What a system tells about a drive.
#[derive(Clone, Debug, Default)]
struct Found { id: String, name: String, serial: String, size: u64, holds: String, usb: bool, removable: bool, system: bool, readonly: bool, sector: u32 }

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
        Stick { id: f.id, name: f.name, serial: f.serial, size: f.size, holds: f.holds, problem: problem.into() }
    }).collect()
}

/// All USB drives, usable or not.
pub fn list() -> Res<Vec<Stick>> { Ok(judge(system::find()?)) }

/// Look again, and open the stick only if exactly this one is still there and nothing speaks against it.
pub fn open(id: &str, serial: &str, size: u64) -> Res<Box<dyn Target>> {
    let s = list()?.into_iter().find(|s| s.id == id).ok_or("The stick is no longer there. Nothing was written.")?;
    if serial.is_empty() || s.serial != serial || s.size != size { return Err("A different drive is in that place now. Nothing was written.".into()) }
    if !s.problem.is_empty() { return Err(format!("{} Nothing was written.", s.problem)) }
    system::open(&s)
}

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
    fn opening_needs_the_right_drive() { assert!(open("no such drive", "1", 1).is_err()); }
}
