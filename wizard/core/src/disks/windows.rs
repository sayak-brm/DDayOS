use super::{Found, Stick};
use crate::Res;
use crate::target::{First, Target, Window, check};
use std::io;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::DeviceIoControl;

const PROPERTY: u32 = 0x002D_1400;
const GEOMETRY_EX: u32 = 0x0007_00A0;
const EXTENTS: u32 = 0x0056_0000;
const IS_WRITABLE: u32 = 0x0007_0024;
const LOCK: u32 = 0x0009_0018;
const DISMOUNT: u32 = 0x0009_0020;
const DELETE_LAYOUT: u32 = 0x0007_C100;
const UPDATE: u32 = 0x0007_0140;

struct Handle(HANDLE);
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn handle(path: &str, access: u32, flags: u32) -> io::Result<Handle> {
    let h = unsafe { CreateFileW(wide(path).as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, flags, null_mut()) };
    if h == INVALID_HANDLE_VALUE { Err(io::Error::last_os_error()) } else { Ok(Handle(h)) }
}
fn control(h: &Handle, code: u32, input: &[u8], out: usize) -> io::Result<Vec<u8>> {
    let (mut o, mut n) = (vec![0u8; out], 0u32);
    let ok = unsafe { DeviceIoControl(h.0, code, input.as_ptr().cast(), input.len() as u32, o.as_mut_ptr().cast(), out as u32, &mut n, null_mut()) };
    if ok == 0 { return Err(io::Error::last_os_error()) }
    o.truncate(n as usize); Ok(o)
}
fn num<const N: usize>(b: &[u8], at: usize) -> u64 { let mut v = [0u8; 8]; if let Some(s) = b.get(at..at + N) { v[..N].copy_from_slice(s); } u64::from_le_bytes(v) }

/// Every volume with the places it lies on: number of the drive, start and length.
fn volumes() -> Vec<(String, Vec<(u32, u64, u64)>)> {
    let (mut out, mut b) = (vec![], [0u16; 64]);
    let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
    unsafe {
        let f = FindFirstVolumeW(b.as_mut_ptr(), 64);
        if f == INVALID_HANDLE_VALUE { return out }
        loop {
            let path = text(&b);
            if let Ok(h) = handle(path.trim_end_matches('\\'), 0, 0) {
                if let Ok(e) = control(&h, EXTENTS, &[], 8 + 24 * 32) { out.push((path, (0..num::<4>(&e, 0) as usize).map(|i| (num::<4>(&e, 8 + 24 * i) as u32, num::<8>(&e, 16 + 24 * i), num::<8>(&e, 24 + 24 * i))).collect())); }
            }
            if FindNextVolumeW(f, b.as_mut_ptr(), 64) == 0 { break }
        }
        FindVolumeClose(f);
    }
    out
}
fn letters(volume: &str) -> Vec<String> {
    let (mut b, mut n) = (vec![0u16; 1024], 0u32);
    if unsafe { GetVolumePathNamesForVolumeNameW(wide(volume).as_ptr(), b.as_mut_ptr(), 1024, &mut n) } == 0 { return vec![] }
    b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}
fn label(volume: &str) -> String {
    let mut l = [0u16; 64];
    if unsafe { GetVolumeInformationW(wide(volume).as_ptr(), l.as_mut_ptr(), 64, null_mut(), null_mut(), null_mut(), null_mut(), 0) } == 0 { return String::new() }
    String::from_utf16_lossy(&l[..l.iter().position(|c| *c == 0).unwrap_or(0)])
}
fn describe(volume: &str) -> String {
    let (mut label, mut kind) = ([0u16; 64], [0u16; 32]);
    let ok = unsafe { GetVolumeInformationW(wide(volume).as_ptr(), label.as_mut_ptr(), 64, null_mut(), null_mut(), null_mut(), kind.as_mut_ptr(), 32) } != 0;
    let t = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(wide(volume).as_ptr(), null_mut(), &mut total, &mut free) };
    let l = letters(volume).join(" ");
    if !ok { return if l.is_empty() { String::new() } else { format!("{l} not readable") } }
    let name = t(&label);
    format!("{l} {} {}, {:.1} GB used", if name.is_empty() { "no name".into() } else { format!("“{name}”") }, t(&kind), (total - free.min(total)) as f64 / 1e9).trim().to_string()
}

/// What a drive says about itself, through this handle.
struct Who { name: String, serial: String, size: u64, sector: u32, usb: bool, removable: bool }
fn who(h: &Handle) -> Option<Who> {
    let p = control(h, PROPERTY, &[0; 12], 1024).ok()?;
    let t = |at: usize| { let o = num::<4>(&p, at) as usize; if o == 0 || o >= p.len() { String::new() } else { String::from_utf8_lossy(p[o..].split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string() } };
    let g = control(h, GEOMETRY_EX, &[], 256).unwrap_or_default();
    Some(Who { name: format!("{} {}", t(12), t(16)).trim().to_string(), serial: t(24), size: num::<8>(&g, 24), sector: num::<4>(&g, 20) as u32, usb: num::<4>(&p, 28) == 7, removable: p.get(10).is_some_and(|r| *r != 0) && num::<4>(&g, 8) == 11 })
}
/// A number can go to another stick between looking and opening. So the open drive is asked itself; from then on the handle stays with it.
fn still(h: Handle, s: &Stick) -> Res<Handle> {
    if who(&h).is_some_and(|w| !w.serial.is_empty() && w.serial == s.serial && w.size == s.size && w.sector == 512 && w.usb && w.removable) { Ok(h) } else { Err(super::OTHER.into()) }
}
pub fn find() -> Res<Vec<Found>> {
    let vols = volumes();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())[..3].to_uppercase();
    let mut out = vec![];
    for n in 0..64u32 {
        let id = format!("\\\\.\\PhysicalDrive{n}");
        let Ok(h) = handle(&id, 0, 0) else { continue };
        let Some(w) = who(&h) else { continue };
        let mine: Vec<&(String, Vec<(u32, u64, u64)>)> = vols.iter().filter(|v| v.1.iter().any(|e| e.0 == n)).collect();
        // the drive Windows runs from, and any drive with a page file on it
        let system = mine.iter().any(|v| letters(&v.0).iter().any(|l| l.to_uppercase().starts_with(&windows) || std::path::Path::new(&format!("{l}pagefile.sys")).exists()));
        let usb = w.usb; // other drives are not looked into
        let folder = mine.iter().filter(|_| usb).find_map(|v| letters(&v.0).into_iter().next().filter(|l| super::is_ours(l, &label(&v.0)))).unwrap_or_default();
        let boot_folder = mine.iter().filter(|_| usb).find(|v| label(&v.0) == "DDAYBOOT").map(|v| v.0.clone()).unwrap_or_default();
        out.push(Found { id, name: w.name, serial: w.serial, size: w.size, holds: mine.iter().map(|v| describe(&v.0)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
            usb, folder, boot_folder, removable: w.removable, system,
            readonly: control(&h, IS_WRITABLE, &[], 0).is_err_and(|e| e.raw_os_error() == Some(19)), sector: w.sector });
    }
    Ok(out)
}

struct Raw { disk: Mutex<Handle>, size: u64, _held: Vec<Handle> }
pub fn open(s: &Stick) -> Res<Box<dyn Target>> {
    let n: u32 = s.id.trim_start_matches("\\\\.\\PhysicalDrive").parse().map_err(|_| "Odd drive name.")?;
    let mut held = vec![];
    for (v, disks) in volumes().into_iter().filter(|v| v.1.iter().any(|e| e.0 == n)) {
        if disks.len() != 1 { return Err("A volume spans several drives. Nothing was written.".into()) }
        held.push(hold(&v)?);
    }
    // the partition table goes only when really something is written: before that a download may fail, and the old stick is still good
    Ok(Box::new(First::new(writable(s, held, 0)?, |r: &Raw| {
        let h = r.disk.lock().unwrap();
        let _ = control(&h, DELETE_LAYOUT, &[], 0); // a stick without partitions has nothing to delete
        let _ = control(&h, UPDATE, &[], 0);
    })))
}
/// Lock and release one volume, so that no other program uses it while the handle lives.
fn hold(volume: &str) -> Res<Handle> {
    let h = handle(volume.trim_end_matches('\\'), GENERIC_READ | GENERIC_WRITE, 0).map_err(|e| format!("The stick could not be opened: {e}. Nothing was written."))?;
    // another program may let go in a moment
    if !(0..20).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(250)); } control(&h, LOCK, &[], 0).is_ok() }) { return Err("The stick is in use by another program. Close open files and Explorer windows on it and try again. Nothing was written.".into()) }
    control(&h, DISMOUNT, &[], 0).map_err(|e| format!("The stick could not be released: {e}. Nothing was written."))?;
    Ok(h)
}
/// The whole drive, only for reading. Nothing is locked.
pub fn peek(s: &Stick) -> Res<Box<dyn Target>> { Ok(Box::new(Raw { disk: Mutex::new(still(handle(&s.id, GENERIC_READ, 0).map_err(|e| format!("The stick could not be opened: {e}"))?, s)?), size: s.size, _held: vec![] })) }
/// Only the boot partition: its volume is locked, the one with the files stays in use, and a window keeps everything else out of reach.
pub fn open_part(s: &Stick, start: u64, len: u64) -> Res<Box<dyn Target>> {
    let n: u32 = s.id.trim_start_matches("\\\\.\\PhysicalDrive").parse().map_err(|_| "Odd drive name.")?;
    let mut held = vec![];
    for (v, places) in volumes().into_iter().filter(|v| v.1.iter().any(|e| e.0 == n && e.1 < start + len && start < e.1.saturating_add(e.2))) {
        if places != [(n, start, len)] { return Err("Windows sees the partitions of this stick differently. The boot partition was not changed.".into()) }
        held.push(hold(&v)?);
    }
    Ok(Box::new(Window::new(writable(s, held, start)?, start, len).map_err(|e| e.to_string())?))
}
/// Open the drive for writing and see whether that is allowed: the block at `at` is put back as it is.
fn writable(s: &Stick, held: Vec<Handle>, at: u64) -> Res<Raw> {
    let h = handle(&s.id, GENERIC_READ | GENERIC_WRITE, FILE_FLAG_WRITE_THROUGH).map_err(|e| match e.raw_os_error() { Some(5) => "Windows did not allow writing to this stick. A company PC may block USB drives.".to_string(), Some(19) => "The stick is write-protected.".into(), _ => format!("The stick could not be opened: {e}") })?;
    let h = still(h, s)?;
    // First see whether writing is allowed at all: put the first block back as it is. If something forbids it, the stick is still as it was.
    let raw = Raw { disk: Mutex::new(h), size: s.size, _held: held };
    let mut b = vec![0u8; 4096];
    raw.read(at, &mut b).map_err(|e| format!("The stick could not be read: {e}. Nothing was changed."))?;
    if let Err(e) = raw.write(at, &b) { return Err(if e.raw_os_error() == Some(5) { denied() } else { format!("Windows did not allow writing: {e}. Nothing was changed.") }) }
    Ok(raw)
}

/// Is "Controlled folder access" of Microsoft Defender on? 1: on, 3: only protects drives from direct writing. Read only: this program never changes it.
fn defender_guards_drives() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    ["SOFTWARE\\Policies\\Microsoft\\Windows Defender\\Windows Defender Exploit Guard\\Controlled Folder Access", "SOFTWARE\\Microsoft\\Windows Defender\\Windows Defender Exploit Guard\\Controlled Folder Access"].iter().any(|k| {
        let (mut v, mut n) = (0u32, 4u32);
        let ok = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(k).as_ptr(), wide("EnableControlledFolderAccess").as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut v).cast(), &mut n) } == 0;
        ok && (v == 1 || v == 3)
    })
}
fn denied() -> String {
    if defender_guards_drives() { "Windows Security stopped this program from writing to the stick. Nothing was changed. The setting is called “Controlled folder access”, and it protects drives against ransomware.\n\n\
        What you can do:\n• If this is your PC and you trust this program, allow it: Windows Security, Virus & threat protection, Manage ransomware protection, Allow an app through Controlled folder access. Then try again. You can remove it from the list afterwards.\n\
        • Or make the stick on another PC.\n• On a company PC, ask the people who manage it.\n\nThis program does not change security settings by itself.".into() }
    else { "Windows did not allow writing to the stick. Nothing was changed. A security program or a rule on a company PC may block USB drives. This program does not change security settings by itself. Try another PC, or ask the people who manage this one.".into() }
}
impl Raw {
    fn go(&self, at: u64, len: usize, f: impl Fn(HANDLE, usize, u32, *mut u32) -> i32) -> io::Result<()> {
        check(at, len, self.size)?;
        let h = self.disk.lock().unwrap();
        if unsafe { SetFilePointerEx(h.0, at as i64, null_mut(), FILE_BEGIN) } == 0 { return Err(io::Error::last_os_error()) }
        let mut done = 0;
        while done < len { let mut n = 0u32; if f(h.0, done, (len - done).min(4 << 20) as u32, &mut n) == 0 { return Err(io::Error::last_os_error()) } if n == 0 { return Err(io::ErrorKind::UnexpectedEof.into()) } done += n as usize; }
        Ok(())
    }
}
impl Target for Raw {
    fn size(&self) -> u64 { self.size }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { let p = b.as_mut_ptr() as usize; self.go(at, b.len(), |h, o, l, n| unsafe { ReadFile(h, (p + o) as *mut u8, l, n, null_mut()) }) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { let p = b.as_ptr() as usize; self.go(at, b.len(), |h, o, l, n| unsafe { WriteFile(h, (p + o) as *const u8, l, n, null_mut()) }) }
    fn flush(&self) -> io::Result<()> { if unsafe { FlushFileBuffers(self.disk.lock().unwrap().0) } == 0 { let e = io::Error::last_os_error(); if e.raw_os_error() != Some(1) { return Err(e) } } Ok(()) }
    fn finish(&self) -> io::Result<()> { self.flush()?; control(&self.disk.lock().unwrap(), UPDATE, &[], 0).map(|_| ()) }
}
