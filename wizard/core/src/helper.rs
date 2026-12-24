//! The part with administrator rights. It is the same program started a second time, and it knows only this:
//! open one checked USB stick, read and write blocks on it, close it. It downloads nothing and reads no files.
//! For an update it opens only the boot partition of a finished stick. It finds that partition by itself, and nothing outside can be reached.
//! The window listens on 127.0.0.1 and hands over the port and a random word; the helper connects to it.
use crate::target::{Target, check};
use crate::{Res, disks, hex, random, text};
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MOST: usize = 8 << 20;

fn send_line(s: &mut TcpStream, v: &Value) -> io::Result<()> { s.write_all(format!("{v}\n").as_bytes()) }
fn read_line(s: &mut TcpStream) -> io::Result<Value> {
    let (mut l, mut b) = (vec![], [0u8; 1]);
    loop { s.read_exact(&mut b)?; if b[0] == b'\n' { break } l.push(b[0]); if l.len() > 4096 { return Err(io::ErrorKind::InvalidData.into()) } }
    serde_json::from_slice(&l).map_err(|_| io::ErrorKind::InvalidData.into())
}

/// The helper's side. `args`: port and word.
pub fn run(args: &[String]) -> i32 {
    let (Some(port), Some(word)) = (args.first().and_then(|p| p.parse::<u16>().ok()), args.get(1)) else { return 2 };
    let Ok(mut s) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) else { return 3 };
    let _ = s.set_nodelay(true);
    if send_line(&mut s, &json!({"word": word})).is_err() { return 3 }
    let Ok(ask) = read_line(&mut s) else { return 3 };
    let (id, serial, size) = (ask["id"].as_str().unwrap_or(""), ask["serial"].as_str().unwrap_or(""), ask["size"].as_u64().unwrap_or(0));
    let t = match &ask["part"] { Value::Null => disks::open(id, serial, size).map(|t| (t, String::new())), v if v == "boot" || v == "read" => disks::open_boot(id, serial, size, v == "boot"), _ => Err("The helper does not know this part of a stick.".into()) };
    let (t, limine) = match t {
        Ok(t) => t, Err(e) => { let _ = send_line(&mut s, &json!({"error": e})); return 4 }
    };
    if send_line(&mut s, &json!({"ok": true, "size": t.size(), "limine": limine})).is_err() { return 3 }
    let _ = serve(&mut s, &*t);
    0
}
/// Requests: one letter, place (8 bytes), length (4 bytes), data for a write. Answer: 0 and data, or 1 and a sentence.
fn serve(s: &mut TcpStream, t: &dyn Target) -> io::Result<()> {
    let mut buf = vec![0u8; MOST];
    loop {
        let mut h = [0u8; 13];
        s.read_exact(&mut h)?;
        let (at, len) = (u64::from_le_bytes(h[1..9].try_into().unwrap()), u32::from_le_bytes(h[9..13].try_into().unwrap()) as usize);
        if len > MOST { return Err(io::ErrorKind::InvalidData.into()) }
        let r = match h[0] {
            b'W' => { s.read_exact(&mut buf[..len])?; t.write(at, &buf[..len]).map(|_| 0) }
            b'R' => t.read(at, &mut buf[..len]).map(|_| len),
            b'F' => t.flush().map(|_| 0),
            b'E' => t.finish().map(|_| 0),
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        match r { Ok(n) => { s.write_all(&[0])?; s.write_all(&buf[..n])? } Err(e) => { let m = e.to_string(); s.write_all(&[1])?; s.write_all(&(m.len() as u32).to_le_bytes())?; s.write_all(m.as_bytes())? } }
    }
}

/// The window's side: a stick reached through the helper.
pub struct Remote { s: Mutex<TcpStream>, size: u64 }
impl Remote {
    fn call(&self, op: u8, at: u64, len: usize, data: &[u8], into: &mut [u8]) -> io::Result<()> {
        let mut s = self.s.lock().unwrap();
        let gone = |_| io::Error::other("the helper program ended. Was the stick pulled out?");
        let mut h = [0u8; 13]; h[0] = op; h[1..9].copy_from_slice(&at.to_le_bytes()); h[9..].copy_from_slice(&(len as u32).to_le_bytes());
        s.write_all(&h).map_err(gone)?; s.write_all(data).map_err(gone)?;
        let mut c = [0u8; 1]; s.read_exact(&mut c).map_err(gone)?;
        if c[0] == 0 { return s.read_exact(into).map_err(gone) }
        let mut n = [0u8; 4]; s.read_exact(&mut n).map_err(gone)?;
        let mut m = vec![0u8; (u32::from_le_bytes(n) as usize).min(4096)]; s.read_exact(&mut m).map_err(gone)?;
        Err(io::Error::other(String::from_utf8_lossy(&m).into_owned()))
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
pub fn open(stick: &disks::Stick) -> Res<Remote> { open_with(stick, &elevate) }
/// The same, but only the boot partition of a finished stick: place 0 is its start. Also what Limine left at the start of the stick, see `gpt::limine_mark`.
/// `write`: false opens it only for reading.
pub fn open_boot(stick: &disks::Stick, write: bool) -> Res<(Remote, String)> { start_with(stick, json!(if write { "boot" } else { "read" }), &elevate).map(|(r, a)| (r, a["limine"].as_str().unwrap_or("").into())) }
/// `start` runs this program again with "--helper", the port and the word. It returns a check for "still running or not known".
pub fn open_with(stick: &disks::Stick, start: Start) -> Res<Remote> { start_with(stick, Value::Null, start).map(|r| r.0) }
type Start<'a> = &'a dyn Fn(&[String]) -> Res<Box<dyn FnMut() -> bool>>;
fn start_with(stick: &disks::Stick, part: Value, start: Start) -> Res<(Remote, Value)> {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(text("No connection to the helper"))?;
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let word = hex(&random::<16>());
    let mut alive = start(&["--helper".into(), l.local_addr().map_err(|e| e.to_string())?.port().to_string(), word.clone()])?;
    let end = Instant::now() + Duration::from_secs(300);
    loop {
        match l.accept() {
            Ok((mut s, _)) => {
                let _ = s.set_nonblocking(false); let _ = s.set_nodelay(true); let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
                if !read_line(&mut s).is_ok_and(|v| v["word"] == json!(word)) { continue } // someone else knocked
                let _ = s.set_read_timeout(Some(Duration::from_secs(120)));
                send_line(&mut s, &json!({"id": stick.id, "serial": stick.serial, "size": stick.size, "part": part})).map_err(text("The helper ended"))?;
                let a = read_line(&mut s).map_err(text("The helper ended"))?;
                if let Some(e) = a["error"].as_str() { return Err(e.into()) }
                let size = if part.is_null() { stick.size } else { a["size"].as_u64().filter(|n| *n <= stick.size).ok_or("The helper gave an odd answer.")? };
                return Ok((Remote { s: Mutex::new(s), size }, a))
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if !alive() { return Err("Permission was not given. Nothing was written.".into()) }
                if Instant::now() > end { return Err("The helper did not start. Nothing was written.".into()) }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn me() -> Res<std::path::PathBuf> { std::env::var_os("APPIMAGE").map(Into::into).map_or_else(|| std::env::current_exe().map_err(|e| e.to_string()), Ok) }

#[cfg(windows)]
fn elevate(args: &[String]) -> Res<Box<dyn FnMut() -> bool>> {
    use windows_sys::Win32::Foundation::{GetLastError, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use std::os::windows::ffi::OsStrExt;
    let w = |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain([0]).collect() };
    let (verb, file, par) = (w("runas".as_ref()), w(me()?.as_os_str()), w(args.join(" ").as_ref())); // the arguments hold no spaces
    let mut i: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS; i.lpVerb = verb.as_ptr(); i.lpFile = file.as_ptr(); i.lpParameters = par.as_ptr();
    if unsafe { ShellExecuteExW(&mut i) } == 0 { return Err(if unsafe { GetLastError() } == 1223 { "Permission was not given. Nothing was written.".into() } else { "Windows did not start the helper. Nothing was written.".into() }) }
    let h = i.hProcess as usize;
    Ok(Box::new(move || h == 0 || unsafe { WaitForSingleObject(h as _, 0) } == WAIT_TIMEOUT))
}
#[cfg(target_os = "linux")]
fn elevate(args: &[String]) -> Res<Box<dyn FnMut() -> bool>> {
    let mut c = if unsafe { libc::geteuid() } == 0 { std::process::Command::new(me()?) } else { let mut c = std::process::Command::new("pkexec"); c.arg(me()?); c };
    let mut p = c.args(args).spawn().map_err(|_| "This system has no pkexec to ask for permission. Install polkit, or start the wizard with sudo.")?;
    Ok(Box::new(move || !matches!(p.try_wait(), Ok(Some(_)))))
}
#[cfg(target_os = "macos")]
fn elevate(args: &[String]) -> Res<Box<dyn FnMut() -> bool>> {
    let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let line = std::iter::once(q(&me()?.to_string_lossy())).chain(args.iter().map(|a| q(a))).collect::<Vec<_>>().join(" ");
    let mut p = std::process::Command::new("/usr/bin/osascript").arg("-e").arg(format!("do shell script \"{}\" with prompt \"DDayOS needs permission to write to the stick.\" with administrator privileges", line.replace('\\', "\\\\").replace('"', "\\\""))).spawn().map_err(|e| e.to_string())?;
    Ok(Box::new(move || !matches!(p.try_wait(), Ok(Some(_)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target::FileTarget;
    #[test]
    fn blocks_go_there_and_back() {
        let p = std::env::temp_dir().join(format!("ddwiz-{}", hex(&random::<4>())));
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap(); let port = l.local_addr().unwrap().port(); let q = p.clone();
        let h = std::thread::spawn(move || { let t = FileTarget::open(&q, 20 << 20).unwrap(); let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap(); let _ = serve(&mut s, &t); });
        let r = Remote { s: Mutex::new(l.accept().unwrap().0), size: 20 << 20 };
        let d: Vec<u8> = (0..(9 << 20)).map(|i: u32| (i / 511) as u8).collect();
        r.write(1 << 20, &d).unwrap(); r.flush().unwrap(); let mut b = vec![0; d.len()]; r.read(1 << 20, &mut b).unwrap(); assert!(b == d);
        assert!(r.write(19 << 20, &d).is_err()); assert!(r.write(7, &d[..512]).is_err()); r.finish().unwrap();
        drop(r); h.join().unwrap(); let _ = std::fs::remove_file(p);
    }
    #[test]
    fn strangers_and_refusals() {
        let s = disks::Stick { id: "x".into(), ..Default::default() };
        let r = open_with(&s, &|a| { let (p, w) = (a[1].parse::<u16>().unwrap(), a[2].clone()); std::thread::spawn(move || {
            let mut bad = TcpStream::connect((Ipv4Addr::LOCALHOST, p)).unwrap(); let _ = send_line(&mut bad, &json!({"word": "guess"}));
            let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, p)).unwrap(); send_line(&mut c, &json!({"word": w})).unwrap(); let _ = read_line(&mut c); let _ = send_line(&mut c, &json!({"error": "no"})); }); Ok(Box::new(|| true)) });
        assert_eq!(r.err().unwrap(), "no");
        // the size of the boot partition is what counts then, and an unbelievable one is refused
        for (n, good) in [(4096u64, true), (1 << 40, false)] {
            let s = disks::Stick { id: "x".into(), size: 1 << 30, ..Default::default() };
            let r = start_with(&s, json!("boot"), &|a| { let (p, w) = (a[1].parse::<u16>().unwrap(), a[2].clone()); std::thread::spawn(move || { let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, p)).unwrap(); send_line(&mut c, &json!({"word": w})).unwrap(); assert_eq!(read_line(&mut c).unwrap()["part"], "boot"); let _ = send_line(&mut c, &json!({"ok": true, "size": n})); }); Ok(Box::new(|| true)) });
            assert_eq!(r.is_ok_and(|r| r.0.size() == n && r.0.write(4096, &[0; 512]).is_err()), good);
        }
        assert!(open_with(&s, &|_| Ok(Box::new(|| false))).err().unwrap().contains("Permission"));
    }
}
