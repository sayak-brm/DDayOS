//! Windows: a program started with administrator rights gets nothing but its command line, so the helper comes to a named pipe.
//! Windows says which process is at the other end. The window believes only the process it has started itself: it holds a handle to
//! it, so that this number cannot be given to another. Only administrators may open the pipe at all, there is only one, and nobody from the network.
use super::Running;
use crate::Res;
use std::io;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

struct Handle(HANDLE);
unsafe impl Send for Handle {}
impl Drop for Handle { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn path(way: &str) -> Vec<u16> { wide(&format!("\\\\.\\pipe\\ddayos-{way}")) }
fn event() -> io::Result<Handle> { let h = unsafe { CreateEventW(null(), 1, 0, null()) }; if h.is_null() { Err(io::Error::last_os_error()) } else { Ok(Handle(h)) } }

pub struct Wire { h: Handle, ready: Handle, wait: std::cell::Cell<u32> }
impl Wire {
    fn new(h: Handle) -> io::Result<Wire> { Ok(Wire { h, ready: event()?, wait: std::cell::Cell::new(INFINITE) }) }
    pub fn patience(&self, t: Option<Duration>) { self.wait.set(t.map_or(INFINITE, |t| t.as_millis() as u32)) }
    fn go(&self, f: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32) -> io::Result<usize> {
        let mut o: OVERLAPPED = unsafe { std::mem::zeroed() }; o.hEvent = self.ready.0; let mut n = 0u32;
        unsafe {
            if f(self.h.0, &mut o) == 0 && GetLastError() != ERROR_IO_PENDING { return Err(io::Error::last_os_error()) }
            if WaitForSingleObject(self.ready.0, self.wait.get()) != WAIT_OBJECT_0 { CancelIoEx(self.h.0, &o); GetOverlappedResult(self.h.0, &o, &mut n, 1); return Err(io::ErrorKind::TimedOut.into()) }
            if GetOverlappedResult(self.h.0, &o, &mut n, 1) == 0 { return Err(io::Error::last_os_error()) }
        }
        Ok(n as usize)
    }
}
impl io::Read for Wire { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { let n = b.len().min(1 << 20) as u32; match self.go(|h, o| unsafe { ReadFile(h, b.as_mut_ptr(), n, null_mut(), o) }) { Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => Ok(0), r => r } } }
impl io::Write for Wire { fn write(&mut self, b: &[u8]) -> io::Result<usize> { let n = b.len().min(1 << 20) as u32; self.go(|h, o| unsafe { WriteFile(h, b.as_ptr(), n, null_mut(), o) }) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }

/// Administrators and the system may do everything. The owner, that is any program of this user, may not even change this.
pub const ADMINS: &str = "D:P(A;;GA;;;BA)(A;;GA;;;SY)(A;;RC;;;OW)";
pub struct Door { h: Option<Handle>, way: String, came: Handle, o: Box<OVERLAPPED>, asked: bool }
impl Door {
    pub fn new() -> io::Result<Door> { Door::for_whom(if cfg!(test) { "D:P(A;;GA;;;OW)" } else { ADMINS }) } // tests have no administrator rights
    pub fn for_whom(who: &str) -> io::Result<Door> {
        let way = crate::hex(&crate::random::<16>()); let came = event()?; let mut o: Box<OVERLAPPED> = Box::new(unsafe { std::mem::zeroed() }); o.hEvent = came.0;
        let mut s = null_mut(); if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(who).as_ptr(), 1, &mut s, null_mut()) } == 0 { return Err(io::Error::last_os_error()) }
        let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: s, bInheritHandle: 0 };
        let h = unsafe { CreateNamedPipeW(path(&way).as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 1 << 16, 1 << 16, 0, &a) };
        let e = io::Error::last_os_error(); unsafe { LocalFree(s) };
        if h == INVALID_HANDLE_VALUE { Err(e) } else { Ok(Door { h: Some(Handle(h)), way, came, o, asked: false }) }
    }
    pub fn way(&self) -> String { self.way.clone() }
    pub fn look(&mut self, run: &Running) -> io::Result<Option<Wire>> {
        let Some(h) = self.h.as_ref().map(|h| h.0) else { return Err(io::ErrorKind::NotConnected.into()) };
        unsafe {
            if !self.asked {
                if ConnectNamedPipe(h, &mut *self.o) != 0 { return Err(io::ErrorKind::Other.into()) } // never happens with this kind of pipe
                match GetLastError() { ERROR_IO_PENDING => self.asked = true, ERROR_PIPE_CONNECTED => {} ERROR_NO_DATA => { DisconnectNamedPipe(h); return Ok(None) } e => return Err(io::Error::from_raw_os_error(e as i32)) }
            }
            if self.asked { if WaitForSingleObject(self.came.0, 100) != WAIT_OBJECT_0 { return Ok(None) } self.asked = false; }
            let mut pid = 0; if run.pid == 0 || GetNamedPipeClientProcessId(h, &mut pid) == 0 || pid != run.pid { DisconnectNamedPipe(h); return Ok(None) } // someone else knocked
        }
        self.h.take().map(Wire::new).transpose()
    }
}
impl Drop for Door { fn drop(&mut self) { if let Some(h) = &self.h && self.asked { let mut n = 0; unsafe { CancelIoEx(h.0, &*self.o); GetOverlappedResult(h.0, &*self.o, &mut n, 1); } } } } // Windows still knows the place of `o`

pub fn reach(way: &str) -> io::Result<Wire> {
    if way.len() != 32 || !way.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(io::ErrorKind::InvalidInput.into()) }
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        // SECURITY_ANONYMOUS: whoever listens there cannot act with the rights of the helper
        let h = unsafe { CreateFileW(path(way).as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, null(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS, null_mut()) };
        if h != INVALID_HANDLE_VALUE { return Wire::new(Handle(h)) }
        let e = io::Error::last_os_error(); if e.raw_os_error() != Some(ERROR_PIPE_BUSY as i32) || Instant::now() > end { return Err(e) }
        std::thread::sleep(Duration::from_millis(50));
    }
}
/// The program may lie in a folder where others put files, like Downloads: from here on libraries come only from Windows itself.
/// For those Windows loads before the first line runs, see .cargo/config.toml.
pub fn harden() { use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories}; unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32); } }

/// One line for ShellExecuteEx. Nothing is quoted, because nothing that would need it is let through.
pub fn command_line(args: &[String]) -> Res<String> {
    if args.iter().any(|a| a.is_empty() || !a.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._=\\".contains(&b))) { return Err("The stick has an odd name. Nothing was written.".into()) }
    Ok(args.join(" "))
}
pub fn elevate(_: &mut Door, args: &[String]) -> Res<Running> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Threading::GetProcessId;
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    let (verb, file, par) = (wide("runas"), super::me()?.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>(), wide(&command_line(args)?));
    let mut i: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS; i.lpVerb = verb.as_ptr(); i.lpFile = file.as_ptr(); i.lpParameters = par.as_ptr();
    if unsafe { ShellExecuteExW(&mut i) } == 0 { return Err(if unsafe { GetLastError() } == ERROR_CANCELLED { "Permission was not given. Nothing was written.".into() } else { "Windows did not start the helper. Nothing was written.".into() }) }
    if i.hProcess.is_null() { return Err("Windows did not say which program it started. Nothing was written.".into()) }
    let h = Handle(i.hProcess); let pid = unsafe { GetProcessId(h.0) };
    if pid == 0 { return Err("Windows did not say which program it started. Nothing was written.".into()) }
    Ok(Running { alive: Box::new(move || { let h = &h; unsafe { WaitForSingleObject(h.0, 0) == WAIT_TIMEOUT } }), pid })
}
