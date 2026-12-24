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
    /// A new file, or one that this program made, so that a broken-off run can go on. Any other file is refused: it would be lost.
    pub fn open(path: &Path, size: u64) -> io::Result<FileTarget> { FileTarget::make(path, size, false) }
    /// `overwrite`: also take a file that is something else, and empty it.
    pub fn make(path: &Path, size: u64, overwrite: bool) -> io::Result<FileTarget> {
        if std::fs::metadata(path).is_ok_and(|m| !m.is_file()) { return Err(io::Error::other(format!("{} is not an ordinary file", path.display()))) } // a drive, for example
        let file = File::options().read(true).write(true).create(true).truncate(false).open(path)?;
        let had = file.metadata()?.len(); let mut t = FileTarget { file: Mutex::new(file), size: had };
        if had > 0 && !overwrite && !(had == size && t.ours()) { return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} is there already and is not an image of this size from this program. Nothing was changed. Choose another name, or add --overwrite to replace it", path.display()))) }
        if had == size && t.ours() { return Ok(t) }
        let file = t.file.get_mut().unwrap(); file.set_len(0)?;
        #[cfg(windows)] unsafe { // a sparse file, or Windows would first fill it with zeros
            use std::os::windows::io::AsRawHandle; let mut n = 0u32;
            windows_sys::Win32::System::IO::DeviceIoControl(file.as_raw_handle() as _, 0x0009_00C4, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut n, std::ptr::null_mut());
        }
        file.set_len(size)?; t.size = size; Ok(t)
    }
    /// A file that is there, as it is.
    pub fn existing(path: &Path) -> io::Result<FileTarget> { let file = File::options().read(true).write(true).open(path)?; let size = file.metadata()?.len(); Ok(FileTarget { file: Mutex::new(file), size }) }
    /// A finished stick, one in progress, or a file in which nothing was written yet.
    fn ours(&self) -> bool {
        let mut b = vec![0u8; self.size.min(crate::gpt::MIB) as usize / 512 * 512];
        self.read(0, &mut b).is_ok() && (b.iter().all(|x| *x == 0) || b.get(crate::make::MARK_AT as usize..).is_some_and(|m| m.starts_with(crate::make::MARK.as_bytes()))) || crate::gpt::boot_part(self).is_ok()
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

/// macOS: forget what is in memory of a file, so that the next read comes from the stick. F_NOCACHE alone still uses what is there already.
#[cfg(unix)]
pub fn forget(f: &File) {
    use std::os::fd::AsRawFd; let n = f.metadata().map_or(0, |m| m.len()) as usize; if n == 0 { return }
    unsafe { let p = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_SHARED, f.as_raw_fd(), 0); if p != libc::MAP_FAILED { libc::msync(p, n, libc::MS_INVALIDATE); libc::munmap(p, n); } }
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
        w.read(7680, &mut b).unwrap(); assert_eq!(b, [7; 512]); w.finish().unwrap(); drop(w); let f = |n| FileTarget::make(&p, n, true).unwrap();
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
    #[test]
    fn a_file_of_the_user_is_not_emptied() {
        let p = std::env::temp_dir().join(format!("ddwiz-{}", crate::hex(&crate::random::<4>()))); let size = 80 << 20; let open = |n| FileTarget::open(&p, n);
        for (n, text) in [(5000usize, "thesis"), (size as usize, "photos")] { let mut b = vec![b'x'; n]; b[..6].copy_from_slice(text.as_bytes()); std::fs::write(&p, &b).unwrap(); let e = open(size).err().map(|e| e.to_string()).unwrap_or_default(); assert!(std::fs::read(&p).unwrap() == b, "{text} is gone"); assert!(e.contains("--overwrite"), "{e}"); }
        drop(FileTarget::make(&p, size, true).unwrap()); drop(open(size).unwrap()); assert!(open(size + 512).is_err()); // replaced on purpose: now it is ours, but only with the same size
        let t = open(size).unwrap(); t.write(0, &[1; 512]).unwrap(); drop(t); assert!(open(size).is_err());
        let t = FileTarget::make(&p, size, true).unwrap(); let mut m = [0u8; 512]; m[..crate::make::MARK.len()].copy_from_slice(crate::make::MARK.as_bytes()); t.write(crate::make::MARK_AT, &m).unwrap(); t.write(0, &[1; 512]).unwrap(); drop(t); assert!(open(size).is_ok()); // begun
        let t = FileTarget::make(&p, size, true).unwrap(); let (a, _) = crate::gpt::build(size, &crate::gpt::divide(size, 4 << 20, 4 << 20).unwrap(), [[7; 16]; 5], &[]); t.write(crate::make::MARK_AT, &[0; 512]).unwrap(); t.write(0, &a).unwrap(); drop(t); assert!(open(size).is_ok()); // finished
        assert!(open(1 << 20).is_err()); assert!(FileTarget::make(&std::env::temp_dir(), size, true).is_err()); let _ = std::fs::remove_file(&p); std::fs::write(&p, "").unwrap(); assert!(open(size).is_ok()); let _ = std::fs::remove_file(p);
    }
    #[cfg(unix)]
    #[test]
    fn forgetting_does_not_change_a_file() {
        let p = std::env::temp_dir().join(format!("ddwiz-{}", crate::hex(&crate::random::<4>())));
        for n in [0usize, 5, 4096, 100_000] { std::fs::write(&p, vec![7; n]).unwrap(); let mut f = File::open(&p).unwrap(); forget(&f); let mut b = vec![]; f.read_to_end(&mut b).unwrap(); assert_eq!(b, vec![7; n]); } let _ = std::fs::remove_file(p);
    }
}
