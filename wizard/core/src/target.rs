//! Where a stick is written: a real stick through the helper, or an ordinary file for tests.
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Mutex;

/// Offsets and lengths are always multiples of 512.
pub trait Target: Send + Sync {
    fn size(&self) -> u64;
    fn read(&self, at: u64, buf: &mut [u8]) -> io::Result<()>;
    fn write(&self, at: u64, data: &[u8]) -> io::Result<()>;
    /// Everything written so far is really on the stick, and later reads come from it, not from memory.
    fn flush(&self) -> io::Result<()>;
    /// Done: let the system look at the new partitions.
    fn finish(&self) -> io::Result<()>;
}

pub struct FileTarget { file: Mutex<File>, size: u64 }
impl FileTarget {
    /// An existing file of the same size is kept, so that a broken-off run can go on.
    pub fn open(path: &Path, size: u64) -> io::Result<FileTarget> {
        let file = File::options().read(true).write(true).create(true).truncate(false).open(path)?;
        if file.metadata()?.len() != size { file.set_len(0)?;
            #[cfg(windows)] unsafe { // a sparse file, or Windows would first fill it with zeros
                use std::os::windows::io::AsRawHandle; let mut n = 0u32;
                windows_sys::Win32::System::IO::DeviceIoControl(file.as_raw_handle() as _, 0x0009_00C4, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut n, std::ptr::null_mut());
            }
            file.set_len(size)?; }
        Ok(FileTarget { file: Mutex::new(file), size })
    }
}
impl Target for FileTarget {
    fn size(&self) -> u64 { self.size }
    fn read(&self, at: u64, buf: &mut [u8]) -> io::Result<()> { check(at, buf.len(), self.size)?; let mut f = self.file.lock().unwrap(); f.seek(SeekFrom::Start(at))?; f.read_exact(buf) }
    fn write(&self, at: u64, data: &[u8]) -> io::Result<()> { check(at, data.len(), self.size)?; let mut f = self.file.lock().unwrap(); f.seek(SeekFrom::Start(at))?; f.write_all(data) }
    fn flush(&self) -> io::Result<()> { crate::folder::sync(&self.file.lock().unwrap()) }
    fn finish(&self) -> io::Result<()> { self.file.lock().unwrap().sync_all() }
}

impl<T: Target + ?Sized> Target for Box<T> {
    fn size(&self) -> u64 { (**self).size() }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { (**self).read(at, b) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { (**self).write(at, b) }
    fn flush(&self) -> io::Result<()> { (**self).flush() }
    fn finish(&self) -> io::Result<()> { (**self).finish() }
}
/// One stretch of a target and nothing else: places count from its start, and what lies outside cannot be named.
pub struct Window<T: Target> { inner: T, start: u64, len: u64 }
impl<T: Target> Window<T> {
    pub fn new(inner: T, start: u64, len: u64) -> io::Result<Window<T>> { check(start, 0, inner.size())?; check(start.saturating_add(len), 0, inner.size())?; if len == 0 { return Err(io::ErrorKind::InvalidInput.into()) } Ok(Window { inner, start, len }) }
}
impl<T: Target> Target for Window<T> {
    fn size(&self) -> u64 { self.len }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { check(at, b.len(), self.len)?; self.inner.read(self.start + at, b) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { check(at, b.len(), self.len)?; self.inner.write(self.start + at, b) }
    fn flush(&self) -> io::Result<()> { self.inner.flush() }
    fn finish(&self) -> io::Result<()> { self.inner.flush() } // the partitions did not change
}

/// Something that has to happen right before the first write and not earlier: until then the stick stays as it was.
pub struct First<T: Target, F: Fn(&T) + Send + Sync> { inner: T, todo: F, once: std::sync::Once }
impl<T: Target, F: Fn(&T) + Send + Sync> First<T, F> { pub fn new(inner: T, todo: F) -> First<T, F> { First { inner, todo, once: std::sync::Once::new() } } }
impl<T: Target, F: Fn(&T) + Send + Sync> Target for First<T, F> {
    fn size(&self) -> u64 { self.inner.size() }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { self.inner.read(at, b) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { check(at, b.len(), self.size())?; self.once.call_once(|| (self.todo)(&self.inner)); self.inner.write(at, b) }
    fn flush(&self) -> io::Result<()> { self.inner.flush() }
    fn finish(&self) -> io::Result<()> { self.inner.finish() }
}

pub fn check(at: u64, len: usize, size: u64) -> io::Result<()> {
    let end = at.checked_add(len as u64);
    if at % 512 == 0 && len % 512 == 0 && end.is_some_and(|e| e <= size) { Ok(()) } else { Err(io::Error::new(io::ErrorKind::InvalidInput, format!("bad place on the stick: {at} + {len}"))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_has_no_outside() {
        let p = std::env::temp_dir().join(format!("ddwiz-{}", crate::hex(&crate::random::<4>()))); let f = |n| FileTarget::open(&p, n).unwrap();
        let w = Window::new(f(1 << 20), 4096, 8192).unwrap(); w.write(0, &[7; 8192]).unwrap(); let mut b = [0; 512];
        for (at, n) in [(8192u64, 512usize), (7680, 1024), (0, 8704), (u64::MAX - 511, 512), (1, 512), (0, 5)] { assert!(w.write(at, &vec![9; n]).is_err(), "{at} {n}"); assert!(w.read(at, &mut vec![0; n]).is_err()); }
        w.read(7680, &mut b).unwrap(); assert_eq!(b, [7; 512]); w.finish().unwrap(); drop(w);
        let all = std::fs::read(&p).unwrap(); assert!(all.iter().enumerate().all(|(i, b)| *b == if (4096..12288).contains(&i) { 7 } else { 0 }));
        assert!(Window::new(f(1 << 20), 1 << 20, 512).is_err()); assert!(Window::new(f(1 << 20), 512, 1 << 20).is_err()); let _ = std::fs::remove_file(p);
    }
    #[test]
    fn the_old_stick_stays_until_the_first_write() {
        let p = std::env::temp_dir().join(format!("ddwiz-{}", crate::hex(&crate::random::<4>()))); let n = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)); let m = n.clone(); let count = || n.load(std::sync::atomic::Ordering::SeqCst);
        let t = First::new(FileTarget::open(&p, 1 << 20).unwrap(), move |t: &FileTarget| { t.write(0, &[9; 512]).unwrap(); m.fetch_add(1, std::sync::atomic::Ordering::SeqCst); });
        t.read(0, &mut [0; 512]).unwrap(); t.flush().unwrap(); assert!(t.write(1 << 20, &[1; 512]).is_err()); assert_eq!((t.size(), count()), (1 << 20, 0));
        t.write(512, &[1; 512]).unwrap(); t.write(1024, &[1; 512]).unwrap(); let mut b = [0; 1024]; t.read(0, &mut b).unwrap(); assert_eq!((count(), b[0], b[512]), (1, 9, 1)); t.finish().unwrap(); drop(t); let _ = std::fs::remove_file(p);
    }
}
