//! Linux: the helper gets its line as standard input, which pkexec passes on. It is one end of a socket pair: it has no name and no
//! number, so there is nothing a stranger could take or connect to.
use super::Running;
use crate::Res;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::Duration;

pub struct Wire(pub UnixStream);
impl Wire { pub fn patience(&self, t: Option<Duration>) { let _ = self.0.set_read_timeout(t); let _ = self.0.set_write_timeout(t); } }
impl io::Read for Wire { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { self.0.read(b) } }
impl io::Write for Wire { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.0.write(b) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }

pub struct Door { mine: Option<UnixStream>, pub theirs: Option<UnixStream> }
impl Door {
    pub fn new() -> io::Result<Door> { let (a, b) = UnixStream::pair()?; Ok(Door { mine: Some(a), theirs: Some(b) }) }
    pub fn way(&self) -> String { "stdin".into() }
    /// The helper once it has said something. None: not yet, look again. Nobody else can be at the other end.
    pub fn look(&mut self, _: &Running) -> io::Result<Option<Wire>> {
        let Some(s) = &self.mine else { return Err(io::ErrorKind::NotConnected.into()) };
        let mut p = libc::pollfd { fd: s.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut p, 1, 100) } <= 0 { return Ok(None) }
        Ok(self.mine.take().map(Wire))
    }
}
/// The helper's end.
pub fn reach(way: &str) -> io::Result<Wire> {
    let mut v = [0i32; 2];
    for (v, k) in v.iter_mut().zip([libc::SO_DOMAIN, libc::SO_TYPE]) { let mut n = 4u32; if unsafe { libc::getsockopt(0, libc::SOL_SOCKET, k, (v as *mut i32).cast(), &mut n) } != 0 { return Err(io::Error::last_os_error()) } }
    if way != "stdin" || v != [libc::AF_UNIX, libc::SOCK_STREAM] { return Err(io::ErrorKind::InvalidInput.into()) }
    let fd = unsafe { libc::fcntl(0, libc::F_DUPFD_CLOEXEC, 3) }; if fd < 0 { return Err(io::Error::last_os_error()) }
    let s = unsafe { OwnedFd::from_raw_fd(fd) };
    // programs the helper starts, like umount, must not hold the line
    let null = std::fs::File::open("/dev/null")?; if unsafe { libc::dup2(null.as_raw_fd(), 0) } < 0 { return Err(io::Error::last_os_error()) }
    Ok(Wire(s.into()))
}
pub fn harden() {}

pub fn elevate(door: &mut Door, args: &[String]) -> Res<Running> {
    let me = super::me()?; let line = door.theirs.take().ok_or("No connection to the helper")?;
    let mut c = if unsafe { libc::geteuid() } == 0 { Command::new(me) } else { let mut c = Command::new("pkexec"); c.arg(me); c };
    let mut p = c.args(args).stdin(Stdio::from(OwnedFd::from(line))).spawn().map_err(|_| "This system has no pkexec to ask for permission. Install polkit, or start the wizard with sudo.")?;
    Ok(Running { alive: Box::new(move || !matches!(p.try_wait(), Ok(Some(_)))), pid: 0 }) // our copy of the helper's end closes with `c`, so its end is noticed
}
