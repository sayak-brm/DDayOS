//! The part with administrator rights. It is the same program started a second time, and it knows only this:
//! open one checked USB stick, read and write blocks on it, close it. It downloads nothing and reads no files.
//! For an update it opens only the boot partition of a finished stick. It finds that partition by itself, and nothing outside can be reached.
//!
//! **What the person agrees to is fixed at that moment.** The whole order stands on the command line, which the system shows in its question
//! (Windows: "Show more details"): what may be done, drive, serial number and size. Nothing of it comes over the line later, so a yes to
//! "boot-partition-only" of one stick can never become anything else. The helper looks at the drive again by itself (`disks::open`).
//!
//! **Both ends prove themselves before anything is believed.** The window makes a random word, keeps it in its memory, and puts only the
//! checksum of it on the command line, which other programs can read. It gives the word away only after the system has said that the
//! other end is the helper: on Windows by the number of the process it started (named pipe), on macOS by the user, who must be root (socket
//! in a private folder), on Linux because the line is the helper's own standard input and has no name (`wire_*.rs`). The helper opens
//! the drive only for the right word. So whoever takes the place of a window that was ended has no word and gets nothing, and whoever
//! comes to the window first is not taken for the helper and gets no word either.
//!
//! **What this cannot do.** A program that already runs as the same user can show its own permission question, change this program before
//! it is started, or reach into the memory of the window. Against the last one the fixed order still holds: it gets this one stick, for this one purpose.
//!
//! The line: the helper greets, the window sends the word, the helper opens the stick and says so. Then come requests, see `serve`.
//! Every message has a longest length. When one side is gone, the line ends, and with it the helper.
use crate::target::{Target, check};
use crate::{Res, disks, hex, random, text};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::path::PathBuf;
#[cfg(target_os = "linux")] use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(windows)] #[path = "wire_windows.rs"] mod wire;
#[cfg(target_os = "linux")] #[path = "wire_linux.rs"] mod wire;
#[cfg(target_os = "macos")] #[path = "wire_macos.rs"] mod wire;
#[cfg(all(test, target_os = "linux"))] #[path = "wire_macos.rs"] mod wire_macos;
use wire::{Door, Wire};

const MOST: usize = 8 << 20;
const LINE: usize = 4096;
/// The helper brings what was written onto the stick after so many bytes. Otherwise gigabytes gather in memory and one flush takes minutes.
const PORTION: usize = 32 << 20;

/// What the helper may do, in the words the person sees.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part { Whole, Boot, Look }
const PARTS: [(Part, &str); 3] = [(Part::Whole, "erase-whole-stick"), (Part::Boot, "boot-partition-only"), (Part::Look, "read-boot-partition")];
#[derive(Clone, Debug, PartialEq)]
struct Order { part: Part, id: String, serial: String, size: u64 }
impl Order {
    fn new(part: Part, s: &disks::Stick) -> Order { Order { part, id: s.id.clone(), serial: s.serial.clone(), size: s.size } }
    /// For the command line. The serial number comes from the stick and may hold anything: all but plain characters are written as =XX,
    /// so there is nothing to quote for any system, and nothing in it can look like another argument.
    fn args(&self) -> Res<[String; 4]> {
        if !disks::good_id(&self.id) || self.serial.is_empty() || self.serial.len() > 200 || self.size == 0 { return Err("The stick has an odd name or serial number. Nothing was written.".into()) }
        let serial: String = self.serial.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("={b:02X}") }).collect();
        Ok([PARTS.iter().find(|p| p.0 == self.part).map(|p| p.1.to_string()).unwrap_or_default(), self.id.clone(), format!("serial={serial}"), format!("bytes={}", self.size)])
    }
    /// Only what `args` writes, letter for letter.
    fn read(a: &[String]) -> Option<Order> {
        let [part, id, serial, size] = a else { return None };
        let (mut b, mut t) = (vec![], serial.strip_prefix("serial=")?.bytes());
        while let Some(c) = t.next() { b.push(if c == b'=' { let x = [t.next()?, t.next()?]; u8::from_str_radix(std::str::from_utf8(&x).ok()?, 16).ok()? } else { c }); }
        let o = Order { part: PARTS.iter().find(|p| p.1 == part)?.0, id: id.clone(), serial: String::from_utf8(b).ok()?, size: size.strip_prefix("bytes=")?.parse().ok()? };
        o.args().is_ok_and(|x| x == a).then_some(o)
    }
}
fn proof(word: &str) -> String { hex(&Sha256::digest(word)) }

fn send_line(s: &mut Wire, v: &Value) -> io::Result<()> { s.write_all(format!("{v}\n").as_bytes()) }
fn read_line(s: &mut Wire) -> io::Result<Value> {
    let (mut l, mut b) = (vec![], [0u8; 1]);
    loop { s.read_exact(&mut b)?; if b[0] == b'\n' { break } l.push(b[0]); if l.len() >= LINE { return Err(io::ErrorKind::InvalidData.into()) } }
    serde_json::from_slice(&l).map_err(|_| io::ErrorKind::InvalidData.into())
}
/// A sentence that fits into one message.
fn short(s: &str) -> &str { let mut n = s.len().min(LINE / 2); while !s.is_char_boundary(n) { n -= 1; } &s[..n] }

/// The helper's side. `args`: the order, the way to the window, the checksum of its word.
pub fn run(args: &[String]) -> i32 {
    wire::harden();
    let (Some((order, [way, sum])), true) = (args.split_first_chunk::<4>().and_then(|(o, r)| Some((Order::read(o)?, <&[String; 2]>::try_from(r).ok()?))), args.len() == 6) else { return 2 };
    let Ok(s) = wire::reach(way) else { return 3 };
    answer(s, &order, sum, &|o| match o.part { Part::Whole => disks::open(&o.id, &o.serial, o.size).map(|t| (t, String::new())), p => disks::open_boot(&o.id, &o.serial, o.size, p == Part::Boot) })
}
type Open<'a> = &'a dyn Fn(&Order) -> Res<(Box<dyn Target>, String)>;
fn answer(mut s: Wire, order: &Order, sum: &str, open: Open) -> i32 {
    s.patience(Some(Duration::from_secs(30)));
    if send_line(&mut s, &json!({"helper": 2})).is_err() { return 3 }
    if !read_line(&mut s).is_ok_and(|v| v["word"].as_str().is_some_and(|w| proof(w) == sum)) { return 5 } // not our window: it hears nothing
    let (t, limine) = match open(order) { Ok(t) => t, Err(e) => { let _ = send_line(&mut s, &json!({"error": short(&e)})); return 4 } };
    if send_line(&mut s, &json!({"ok": true, "size": t.size(), "limine": limine})).is_err() { return 3 }
    s.patience(None); // between two requests the window may download for hours; if it ends, the line ends
    let _ = serve(&mut s, &*t);
    0
}
/// Requests: one letter, place (8 bytes), length (4 bytes), data for a write. Answer: 0 and data, or 1 and a sentence.
fn serve(s: &mut Wire, t: &dyn Target) -> io::Result<()> {
    let mut buf = vec![0u8; MOST]; let mut waiting = 0;
    loop {
        let mut h = [0u8; 13];
        s.read_exact(&mut h)?;
        let (at, len) = (u64::from_le_bytes(h[1..9].try_into().unwrap()), u32::from_le_bytes(h[9..13].try_into().unwrap()) as usize);
        if len > MOST { return Err(io::ErrorKind::InvalidData.into()) }
        let r = match h[0] {
            b'W' => { s.read_exact(&mut buf[..len])?; t.write(at, &buf[..len]).and_then(|()| { waiting += len; if waiting >= PORTION { waiting = 0; t.flush()?; } Ok(0) }) }
            b'R' => t.read(at, &mut buf[..len]).map(|_| len),
            b'F' => { waiting = 0; t.flush().map(|_| 0) }
            b'E' => t.finish().map(|_| 0),
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        match r { Ok(n) => { s.write_all(&[0])?; s.write_all(&buf[..n])? } Err(e) => { let m = e.to_string(); let m = short(&m); s.write_all(&[1])?; s.write_all(&(m.len() as u32).to_le_bytes())?; s.write_all(m.as_bytes())? } }
    }
}

/// So long the window waits for one answer. A helper that ended is noticed at once; this is only for one that hangs. `PORTION` keeps a flush far below it.
const PATIENCE: Duration = Duration::from_secs(300);
/// The window's side: a stick reached through the helper. After any error of the line it is closed for good: a late answer would be
/// taken for the answer to the next request.
pub struct Remote { s: Mutex<Option<Wire>>, size: u64 }
impl Remote {
    fn new(s: Wire, size: u64) -> Remote { s.patience(Some(PATIENCE)); Remote { s: Mutex::new(Some(s)), size } }
    #[cfg(test)] fn patience(&self, t: Duration) { self.s.lock().unwrap().as_ref().unwrap().patience(Some(t)) }
    fn call(&self, op: u8, at: u64, len: usize, data: &[u8], into: &mut [u8]) -> io::Result<()> {
        let mut g = self.s.lock().unwrap();
        let gone = || io::Error::other("the helper program ended. Was the stick pulled out?");
        let r = Self::ask(g.as_mut().ok_or_else(gone)?, op, at, len, data, into);
        match r { Ok(None) => Ok(()), Ok(Some(m)) => Err(io::Error::other(m)), Err(e) => { *g = None; Err(if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) { io::Error::other("the stick did not answer for a long time. Pull it out, plug it in again and start again") } else { gone() }) } }
    }
    /// One request and its answer: nothing, or the sentence of a refusal. An error: nobody knows any more what comes next on the line.
    fn ask(s: &mut Wire, op: u8, at: u64, len: usize, data: &[u8], into: &mut [u8]) -> io::Result<Option<String>> {
        let mut h = [0u8; 13]; h[0] = op; h[1..9].copy_from_slice(&at.to_le_bytes()); h[9..].copy_from_slice(&(len as u32).to_le_bytes());
        s.write_all(&h)?; s.write_all(data)?;
        let mut c = [0u8; 1]; s.read_exact(&mut c)?;
        match c[0] { 0 => { s.read_exact(into)?; return Ok(None) } 1 => {} _ => return Err(io::ErrorKind::InvalidData.into()) }
        let mut n = [0u8; 4]; s.read_exact(&mut n)?; let n = u32::from_le_bytes(n) as usize; if n > LINE { return Err(io::ErrorKind::InvalidData.into()) }
        let mut m = vec![0u8; n]; s.read_exact(&mut m)?;
        Ok(Some(String::from_utf8_lossy(&m).into_owned()))
    }
}
impl Target for Remote {
    fn size(&self) -> u64 { self.size }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { check(at, b.len(), self.size)?; for (i, c) in b.chunks_mut(MOST).enumerate() { self.call(b'R', at + (i * MOST) as u64, c.len(), &[], c)?; } Ok(()) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { check(at, b.len(), self.size)?; for (i, c) in b.chunks(MOST).enumerate() { self.call(b'W', at + (i * MOST) as u64, c.len(), c, &mut [])?; } Ok(()) }
    fn flush(&self) -> io::Result<()> { self.call(b'F', 0, 0, &[], &mut []) }
    fn finish(&self) -> io::Result<()> { self.call(b'E', 0, 0, &[], &mut []) }
}

/// Start the helper with administrator rights and let it open the stick. The system asks the person for permission.
pub fn open(stick: &disks::Stick) -> Res<Remote> { start_with(stick, Part::Whole, &wire::elevate).map(|r| r.0) }
/// The same, but only the boot partition of a finished stick: place 0 is its start. Also what Limine left at the start of the stick, see `gpt::limine_mark`.
/// `write`: false opens it only for reading.
pub fn open_boot(stick: &disks::Stick, write: bool) -> Res<(Remote, String)> { start_with(stick, if write { Part::Boot } else { Part::Look }, &wire::elevate) }

/// The helper as it was started. `alive`: is it still running? `pid`: its number, where the system gives one for this.
struct Running { alive: Box<dyn FnMut() -> bool>, #[allow(dead_code)] pid: u32 }
/// Starts this program again with these arguments.
type Start<'a> = &'a dyn Fn(&mut Door, &[String]) -> Res<Running>;
fn start_with(stick: &disks::Stick, part: Part, start: Start) -> Res<(Remote, String)> {
    const NO: &str = "Permission was not given, or the system could not start the helper. Nothing was written.";
    let word = hex(&random::<32>());
    let mut door = Door::new().map_err(text("No connection to the helper"))?;
    let mut args = vec!["--helper".to_string()]; args.extend(Order::new(part, stick).args()?); args.extend([door.way(), proof(&word)]);
    let mut run = start(&mut door, &args)?;
    let end = Instant::now() + Duration::from_secs(300);
    let mut s = loop {
        if let Some(s) = door.look(&run).map_err(text("No connection to the helper"))? { break s }
        if !(run.alive)() { return Err(NO.into()) }
        if Instant::now() > end { return Err("The helper did not start. Nothing was written.".into()) }
    };
    s.patience(Some(Duration::from_secs(30)));
    match read_line(&mut s) { Ok(v) if v["helper"] == json!(2) => {} Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Err(NO.into()), _ => return Err("The helper gave an odd answer. Nothing was written.".into()) }
    s.patience(Some(PATIENCE));
    send_line(&mut s, &json!({"word": word})).map_err(text("The helper ended"))?;
    let a = read_line(&mut s).map_err(text("The helper ended"))?;
    if let Some(e) = a["error"].as_str() { return Err(e.into()) }
    let size = a["size"].as_u64().filter(|n| a["ok"] == json!(true) && if part == Part::Whole { *n == stick.size } else { (512..=stick.size).contains(n) }).ok_or("The helper gave an odd answer.")?;
    Ok((Remote::new(s, size), a["limine"].as_str().unwrap_or("").into()))
}

#[cfg(not(target_os = "linux"))]
fn me() -> Res<PathBuf> { std::env::current_exe().map_err(|e| e.to_string()) }
/// This program, as root can start it. In an AppImage it lies in a mount that only the user can read, not even root; then it is the AppImage file.
/// The variables are inherited from whatever started us, so they count only if this program really lies in the mount they name.
#[cfg(target_os = "linux")]
fn me() -> Res<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let mounted = |d: &Path| matches!((std::fs::metadata(d), d.parent().map(std::fs::metadata)), (Ok(a), Some(Ok(b))) if a.dev() != b.dev());
    let v = |k: &str| std::env::var_os(k).map(PathBuf::from);
    Ok(program(std::env::current_exe().map_err(|e| e.to_string())?, v("APPIMAGE"), v("APPDIR").map(|d| d.canonicalize().unwrap_or(d)), &mounted))
}
#[cfg(target_os = "linux")]
fn program(exe: PathBuf, image: Option<PathBuf>, dir: Option<PathBuf>, mounted: &dyn Fn(&Path) -> bool) -> PathBuf {
    match (image, dir) { (Some(i), Some(d)) if i.is_absolute() && d.parent().is_some() && exe.starts_with(&d) && mounted(&d) => i, _ => exe }
}

#[cfg(test)]
#[path = "helper_tests.rs"]
mod tests;
