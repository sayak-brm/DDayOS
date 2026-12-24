//! Downloads in pieces, so that every broken connection costs one piece at most.
use crate::Res;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

pub const PIECE: u64 = 8 << 20;
pub const STOPPED: &str = "Stopped.";

#[derive(Clone)]
pub struct Net { agent: ureq::Agent }
/// Where the release files are: an address, or a folder for tests and for making sticks without a network.
#[derive(Clone, Debug)]
pub enum Base { Url(String), Dir(PathBuf) }

/// The build a map comes from may be replaced while we read it. The tag of the first answer must stay the same.
#[derive(Default)]
pub struct Tag(Mutex<Option<String>>);

/// Addresses with their last measured speed. None: not tried yet. 0: did not work.
pub struct Mirrors { first: String, all: Mutex<Vec<(String, Option<f64>)>> }
impl Mirrors {
    fn pick(&self) -> Option<String> {
        let mut all = self.all.lock().unwrap();
        if let Some(m) = all.iter_mut().find(|m| m.1.is_none()) { m.1 = Some(1.0); return Some(m.0.clone()) } // counts as slow until it has answered
        all.iter().filter(|m| m.1 > Some(0.0)).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)).map(|m| m.0.clone())
    }
    fn note(&self, url: &str, speed: f64) { if let Some(m) = self.all.lock().unwrap().iter_mut().find(|m| m.0 == url) { m.1 = Some(speed); } }
}

impl Default for Net { fn default() -> Self { Self::new() } }
impl Net {
    pub fn new() -> Net {
        #[allow(deprecated)] // ring builds everywhere without extra tools
        let _ = rustls::crypto::ring::default_provider().install_default();
        let c = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(8).user_agent("DDayOS-wizard").timeout_connect(Some(Duration::from_secs(20))).timeout_global(Some(Duration::from_secs(300))).build();
        Net { agent: c.into() }
    }

    /// Bytes `at..at+len` of a file. Tries again for a few minutes, then gives up with a plain sentence.
    pub fn range(&self, url: &str, at: u64, len: u64, tag: Option<&Tag>, stop: &AtomicBool) -> Res<Vec<u8>> { self.tries(9, url, at, len, tag, stop) }
    fn tries(&self, turns: u32, url: &str, at: u64, len: u64, tag: Option<&Tag>, stop: &AtomicBool) -> Res<Vec<u8>> {
        let host = url.split('/').nth(2).unwrap_or(url);
        let mut why = String::new();
        for turn in 0..turns {
            if turn > 0 { for _ in 0..(10 << turn.min(5)) { if stop.load(SeqCst) { return Err(STOPPED.into()) } std::thread::sleep(Duration::from_millis(100)); } }
            if stop.load(SeqCst) { return Err(STOPPED.into()) }
            let r = self.agent.get(url).header("Range", format!("bytes={at}-{}", at + len - 1)).call();
            let r = match r { Ok(r) => r, Err(e) => { why = e.to_string(); continue } };
            let code = r.status().as_u16();
            if [401, 403, 404, 410, 451].contains(&code) { return Err(format!("{host} refuses this download (error {code}): {url}")) }
            let whole = code == 200; // no ranges here: only sensible for small files
            if !(code == 206 || whole && at + len <= 64 << 20) { why = format!("answer {code}"); continue }
            if let Some(t) = tag {
                let new = r.headers().get("etag").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                let mut t = t.0.lock().unwrap();
                match &*t { None => *t = Some(new), Some(old) if *old != new => return Err("The map source was replaced while it was read. Start again.".into()), _ => {} }
            }
            let mut b = Vec::with_capacity(len as usize);
            let want = if whole { at + len } else { len };
            match r.into_body().into_with_config().limit(want + 1).reader().take(want).read_to_end(&mut b) {
                Ok(_) if b.len() as u64 == want => { if whole { b.drain(..at as usize); } return Ok(b) }
                Ok(_) => why = "the answer was too short".into(),
                Err(e) => why = e.to_string(),
            }
        }
        Err(format!("{host} does not answer ({why}). Check the internet connection and start again: it goes on from here."))
    }

    /// Where else a file lies. Kiwix publishes a list of mirrors for each file; other publishers have one address.
    pub fn mirrors(&self, url: &str, stop: &AtomicBool) -> Mirrors {
        let mut all = vec![];
        if url.starts_with("https://download.kiwix.org/") && let Ok(b) = self.small(&format!("{url}.meta4"), stop) {
            let name = url.rsplit('/').next().unwrap_or("");
            all = String::from_utf8_lossy(&b).split("<url").skip(1).filter_map(|p| Some(p.split_once('>')?.1.split_once("</url>")?.0.trim().to_string())).filter(|u| u.starts_with("https://") && u.ends_with(name)).take(12).collect();
        }
        Mirrors { first: url.into(), all: Mutex::new(all.into_iter().map(|u| (u, None)).collect()) }
    }
    /// A piece from the fastest mirror known so far. Every mirror is tried once, slow and broken ones are then left alone.
    /// Whatever they send, the checksum of the whole file decides.
    pub fn piece(&self, m: &Mirrors, at: u64, len: u64, stop: &AtomicBool) -> Res<Vec<u8>> {
        for _ in 0..6 {
            let Some(u) = m.pick() else { break };
            let t = std::time::Instant::now();
            match self.tries(1, &u, at, len, None, stop) { Ok(b) => { m.note(&u, len as f64 / t.elapsed().as_secs_f64().max(0.001)); return Ok(b) } Err(e) if e == STOPPED => return Err(e), Err(_) => m.note(&u, 0.0) }
        }
        self.range(&m.first, at, len, None, stop)
    }

    /// Is this file there for us?
    pub fn refused(&self, url: &str, stop: &AtomicBool) -> bool { self.range(url, 0, 1, None, stop).is_err() }

    /// A whole small file.
    pub fn small(&self, url: &str, stop: &AtomicBool) -> Res<Vec<u8>> {
        for turn in 0..4 {
            if stop.load(SeqCst) { return Err(STOPPED.into()) }
            if let Ok(r) = self.agent.get(url).call() {
                if r.status() == 404 { return Err(format!("Not found: {url}")) }
                if r.status() == 200 { let mut b = vec![]; if r.into_body().into_with_config().limit(64 << 20).reader().read_to_end(&mut b).is_ok() { return Ok(b) } }
            }
            std::thread::sleep(Duration::from_secs(1 << turn));
        }
        Err(format!("Could not load {url}. Check the internet connection."))
    }

    pub fn release_file(&self, base: &Base, name: &str, stop: &AtomicBool) -> Res<Vec<u8>> {
        match base { Base::Url(u) => self.small(&format!("{}/{name}", u.trim_end_matches('/')), stop), Base::Dir(d) => std::fs::read(d.join(name)).map_err(|e| format!("{}: {e}", d.join(name).display())) }
    }
    /// None only if it is surely not there. No answer, a refusal or a disk error is an error.
    pub fn release_file_if_there(&self, base: &Base, name: &str, stop: &AtomicBool) -> Res<Option<Vec<u8>>> {
        if let Base::Dir(d) = base && std::fs::symlink_metadata(d.join(name)).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) { return Ok(None) }
        match self.release_file(base, name, stop) { Err(e) if matches!(base, Base::Url(_)) && e.starts_with("Not found") => Ok(None), r => r.map(Some) }
    }

    /// One part of the base pack in the cache folder, checked. Goes on with a part that was begun.
    pub fn part(&self, base: &Base, p: &crate::release::Part, cache: &Path, stop: &AtomicBool, more: &mut dyn FnMut(u64)) -> Res<PathBuf> {
        let full = cache.join(&p.sha256[..16.min(p.sha256.len())]);
        let source = match base { Base::Dir(d) => Some(d.join(&p.name)), Base::Url(_) => None };
        let good = |f: &Path| -> bool { std::fs::metadata(f).is_ok_and(|m| m.len() == p.size) && sha_file(f, stop).is_ok_and(|h| h == p.sha256) };
        if let Some(f) = source { return if good(&f) { more(p.size); Ok(f) } else if stop.load(SeqCst) { Err(STOPPED.into()) } else { Err(format!("{} is missing or damaged.", f.display())) } }
        if good(&full) { more(p.size); return Ok(full) }
        let Base::Url(u) = base else { unreachable!() };
        let half = full.with_extension("half");
        std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new().append(true).create(true).open(&half).map_err(|e| format!("{}: {e}", half.display()))?;
        let mut at = f.metadata().map_err(|e| e.to_string())?.len();
        if at > p.size { f.set_len(0).map_err(|e| e.to_string())?; at = 0; }
        more(at);
        while at < p.size {
            let b = self.range(&format!("{}/{}", u.trim_end_matches('/'), p.name), at, PIECE.min(p.size - at), None, stop)?;
            f.write_all(&b).map_err(|e| format!("No room on this PC for the download: {e}"))?;
            at += b.len() as u64; more(b.len() as u64);
        }
        drop(f);
        if !good(&half) { if stop.load(SeqCst) { return Err(STOPPED.into()) } let _ = std::fs::remove_file(&half); return Err(format!("{} arrived damaged and was thrown away. Start again.", p.name)) }
        std::fs::rename(&half, &full).map_err(|e| e.to_string())?;
        Ok(full)
    }
}

pub fn sha_file(p: &Path, stop: &AtomicBool) -> Res<String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let (mut h, mut b) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop { if stop.load(SeqCst) { return Err(STOPPED.into()) } let n = f.read(&mut b).map_err(|e| e.to_string())?; if n == 0 { return Ok(crate::hex(&h.finalize())) } h.update(&b[..n]); }
}

/// The parts of a blob as one unpacked stream.
pub fn unpack(files: Vec<PathBuf>) -> Res<impl Read> {
    struct Chain(std::vec::IntoIter<PathBuf>, Option<std::fs::File>);
    impl Read for Chain {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            loop {
                if let Some(f) = &mut self.1 { let n = f.read(b)?; if n > 0 || b.is_empty() { return Ok(n) } }
                match self.0.next() { Some(p) => self.1 = Some(std::fs::File::open(p)?), None => return Ok(0) }
            }
        }
    }
    zstd::stream::read::Decoder::new(Chain(files.into_iter(), None)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    /// A server that behaves badly: each answer is chosen by a number of the request.
    fn server(act: impl Fn(usize, u64, u64) -> Vec<u8> + Send + 'static) -> (String, Arc<AtomicUsize>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let url = format!("http://{}/f", l.local_addr().unwrap()); let n = Arc::new(AtomicUsize::new(0)); let m = n.clone();
        std::thread::spawn(move || for s in l.incoming().flatten() { let mut s = s; let mut b = [0u8; 4096]; let k = s.read(&mut b).unwrap_or(0); let t = String::from_utf8_lossy(&b[..k]).to_lowercase();
            let (a, z) = t.split("range: bytes=").nth(1).and_then(|r| r.split(['\r', '\n']).next()?.split_once('-')).map_or((0, 0), |(a, z)| (a.parse().unwrap_or(0), z.parse().unwrap_or(0)));
            let _ = s.write_all(&act(m.fetch_add(1, SeqCst), a, z)); });
        (url, n)
    }
    fn data(a: u64, z: u64) -> Vec<u8> { (a..=z).map(|i| (i % 251) as u8).collect() }
    fn part(a: u64, z: u64, tag: &str) -> Vec<u8> { let d = data(a, z); [format!("HTTP/1.1 206 x\r\nContent-Length: {}\r\nETag: {tag}\r\nConnection: close\r\n\r\n", d.len()).into_bytes(), d].concat() }
    #[test]
    fn gets_through_bad_answers() {
        let (u, n) = server(|k, a, z| match k { 0 => b"HTTP/1.1 503 x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(), 1 => { let mut p = part(a, z, "1"); p.truncate(p.len() - 20); p } _ => part(a, z, "1") });
        let never = AtomicBool::new(false);
        assert_eq!(Net::new().range(&u, 1000, 500, None, &never).unwrap(), data(1000, 1499)); assert_eq!(n.load(SeqCst), 3);
    }
    #[test]
    fn a_server_without_ranges_still_works_for_small_files() { let (u, _) = server(|_, _, _| [b"HTTP/1.1 200 x\r\nContent-Length: 3000\r\nConnection: close\r\n\r\n".to_vec(), data(0, 2999)].concat()); assert_eq!(Net::new().range(&u, 2000, 1000, None, &AtomicBool::new(false)).unwrap(), data(2000, 2999)); }
    #[test]
    fn refusals_and_changes_end_at_once() {
        let (u, n) = server(|_, _, _| b"HTTP/1.1 403 x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()); assert!(Net::new().range(&u, 0, 10, None, &AtomicBool::new(false)).unwrap_err().contains("403")); assert_eq!(n.load(SeqCst), 1);
        let (u, _) = server(|k, a, z| part(a, z, if k == 0 { "old" } else { "new" })); let (net, t, no) = (Net::new(), Tag::default(), AtomicBool::new(false)); net.range(&u, 0, 10, Some(&t), &no).unwrap(); assert!(net.range(&u, 10, 10, Some(&t), &no).unwrap_err().contains("replaced"));
    }
    #[test]
    fn the_fastest_mirror_wins() {
        let (slow, _) = server(|_, a, z| { std::thread::sleep(Duration::from_millis(300)); part(a, z, "1") }); let (fast, n) = server(|_, a, z| part(a, z, "1")); let (broken, k) = server(|_, _, _| b"HTTP/1.1 404 x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec());
        let m = Mirrors { first: slow.clone(), all: Mutex::new([slow, broken, fast].into_iter().map(|u| (u, None)).collect()) }; let (net, no) = (Net::new(), AtomicBool::new(false));
        for i in 0..8 { assert_eq!(net.piece(&m, i * 100, 100, &no).unwrap(), data(i * 100, i * 100 + 99)); }
        assert_eq!((n.load(SeqCst), k.load(SeqCst)), (7, 1));
    }
    #[test]
    fn stopping_is_quick() { let (u, _) = server(|_, _, _| b"HTTP/1.1 500 x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()); let stop = Arc::new(AtomicBool::new(false)); let s = stop.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); s.store(true, SeqCst); }); let t = std::time::Instant::now(); assert_eq!(Net::new().range(&u, 0, 10, None, &stop).unwrap_err(), STOPPED); assert!(t.elapsed().as_secs() < 5); }
    #[test]
    fn a_damaged_part_is_thrown_away() {
        let d = std::env::temp_dir().join(format!("ddwiz-{}", crate::hex(&crate::random::<4>()))); let (u, _) = server(|_, a, z| part(a, z, "1")); let base = Base::Url(u.trim_end_matches("/f").into());
        let p = |sha: String| crate::release::Part { name: "f".into(), size: 5000, sha256: sha }; let good = crate::hex(&Sha256::digest(data(0, 4999))); let no = AtomicBool::new(false);
        assert!(Net::new().part(&base, &p("0".repeat(64)), &d, &no, &mut |_| {}).unwrap_err().contains("damaged"));
        // a part begun earlier goes on
        std::fs::write(d.join(&good[..16]).with_extension("half"), data(0, 1999)).unwrap();
        assert!(Net::new().part(&base, &p(good), &d, &no, &mut |_| {}).is_ok()); let _ = std::fs::remove_dir_all(d);
    }
}
