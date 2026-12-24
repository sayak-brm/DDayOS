//! macOS: osascript passes no line on, so the helper comes to a socket in a folder that only this user can enter. The window believes only a
//! program that runs as root (the system says who is at the other end), and the helper believes only the word.
//! Tested on Linux as well, except for `elevate`. Never run on a real Mac.
use super::Running;
use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[cfg(target_os = "linux")] pub use super::wire::Wire; // for the tests
#[cfg(target_os = "macos")]
pub struct Wire(pub UnixStream);
#[cfg(target_os = "macos")]
impl Wire { pub fn patience(&self, t: Option<Duration>) { let _ = self.0.set_read_timeout(t); let _ = self.0.set_write_timeout(t); } }
#[cfg(target_os = "macos")]
impl io::Read for Wire { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { self.0.read(b) } }
#[cfg(target_os = "macos")]
impl io::Write for Wire { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.0.write(b) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }

pub struct Door { l: UnixListener, dir: PathBuf, /** user number the helper must have */ pub who: u32 }
impl Door {
    pub fn new() -> io::Result<Door> {
        let dir = std::env::temp_dir().join(format!("ddayos-{}", crate::hex(&crate::random::<6>())));
        std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(&dir)?; // fails if it is there already
        let l = UnixListener::bind(dir.join("s")).and_then(|l| l.set_nonblocking(true).map(|()| l)).inspect_err(|_| { let _ = std::fs::remove_dir(&dir); })?;
        Ok(Door { l, dir, who: 0 })
    }
    pub fn way(&self) -> String { self.dir.join("s").to_string_lossy().into_owned() }
    pub fn look(&mut self, _: &Running) -> io::Result<Option<Wire>> {
        match self.l.accept() {
            Ok((s, _)) if user(&s) == Some(self.who) => { s.set_nonblocking(false)?; Ok(Some(Wire(s))) }
            Ok(_) => Ok(None), // someone else knocked
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => { std::thread::sleep(Duration::from_millis(100)); Ok(None) }
            Err(e) => Err(e),
        }
    }
}
impl Drop for Door { fn drop(&mut self) { let _ = std::fs::remove_file(self.dir.join("s")); let _ = std::fs::remove_dir(&self.dir); } }
/// Who is at the other end.
#[cfg(target_os = "macos")]
fn user(s: &UnixStream) -> Option<u32> { use std::os::fd::AsRawFd; let (mut u, mut g) = (0, 0); (unsafe { libc::getpeereid(s.as_raw_fd(), &mut u, &mut g) } == 0).then_some(u) }
#[cfg(target_os = "linux")]
fn user(s: &UnixStream) -> Option<u32> { use std::os::fd::AsRawFd; let mut c = libc::ucred { pid: 0, uid: 0, gid: 0 }; let mut n = size_of::<libc::ucred>() as u32; (unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut c).cast(), &mut n) } == 0).then_some(c.uid) }

pub fn reach(way: &str) -> io::Result<Wire> { if !Path::new(way).is_absolute() { return Err(io::ErrorKind::InvalidInput.into()) } UnixStream::connect(way).map(Wire) }
#[allow(dead_code)] pub fn harden() {}

#[cfg(target_os = "macos")]
pub fn elevate(_: &mut Door, args: &[String]) -> crate::Res<Running> {
    let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let a = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let line = std::iter::once(q(&super::me()?.to_string_lossy())).chain(args.iter().map(|x| q(x))).collect::<Vec<_>>().join(" ");
    let ask = format!("DDayOS needs permission for the stick: {}.", args[1..5].join(", ")); // what, drive, serial number, size: see `Order::args`
    let mut p = std::process::Command::new("/usr/bin/osascript").arg("-e").arg(format!("do shell script \"{}\" with prompt \"{}\" with administrator privileges", a(&line), a(&ask))).spawn().map_err(|e| e.to_string())?;
    Ok(Running { alive: Box::new(move || !matches!(p.try_wait(), Ok(Some(_)))), pid: 0 })
}
