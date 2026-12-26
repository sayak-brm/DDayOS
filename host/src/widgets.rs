//! Widgets: small pages written by the model. They are untrusted. This file serves the empty frame they run in,
//! and keeps the library of the ones a person saved. The saved code is only text here; it runs nowhere but in that frame.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const JS: &str = include_str!("../ui/frame.js");
const CSS: &str = include_str!("../ui/frame.css");
pub const MAX_CODE: usize = 200_000;
const MAX_TITLE: usize = 60;
const MAX_SAVED: usize = 500;

/// Serve the frame from an address of its own. It holds no secrets and answers nothing else, so it is all a widget could ever reach.
/// The chat runs at 127.0.0.1 and every widget at a name of its own, such as x1y2z3.localhost, which browsers answer with this PC.
/// They count as different sites, and browsers give each site a process: a widget that hangs hangs neither the chat nor the next widget.
pub fn serve_frame(chat_port: u16) -> std::io::Result<u16> {
    let (v4, v6) = bind()?;
    let port = v4.local_addr()?.port();
    let script = STANDARD.encode(Sha256::digest(JS.as_bytes()));
    let body = format!("<!doctype html><html lang=\"en\"><head><title>Widget</title><style>{CSS}</style></head><body><script>{JS}</script></body></html>");
    // Connection-Allowlist: () forbids every connection, also the ones no other rule covers (WebRTC, early look-ups, prerender). Chromium only.
    let head = format!(
        "Content-Type: text/html; charset=utf-8\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-DNS-Prefetch-Control: off\r\n\
         Connection-Allowlist: ()\r\nPermissions-Policy: camera=(), microphone=(), geolocation=(), display-capture=(), fullscreen=(), clipboard-read=(), clipboard-write=(), usb=(), serial=(), hid=(), bluetooth=(), midi=()\r\n\
         Content-Security-Policy: sandbox allow-scripts; default-src 'none'; script-src 'sha256-{script}' 'unsafe-eval'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; form-action 'none'; base-uri 'none'; \
         frame-ancestors http://127.0.0.1:{chat_port} http://localhost:{chat_port}\r\n");
    let page: &'static str = Box::leak(format!("HTTP/1.1 200 OK\r\n{head}Content-Length: {}\r\n\r\n{body}", body.len()).into_boxed_str());
    static OPEN: AtomicUsize = AtomicUsize::new(0);
    for l in std::iter::once(v4).chain(v6) {
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            if OPEN.fetch_add(1, Ordering::SeqCst) >= 32 { OPEN.fetch_sub(1, Ordering::SeqCst); continue }
            std::thread::spawn(move || { answer(&mut s, port, page); OPEN.fetch_sub(1, Ordering::SeqCst); });
        });
    }
    Ok(port)
}

/// One port on both loopback addresses: "localhost" may mean either, and nobody else may answer there in our place.
fn bind() -> std::io::Result<(TcpListener, Option<TcpListener>)> {
    for _ in 0..20 {
        let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        match TcpListener::bind((Ipv6Addr::LOCALHOST, v4.local_addr()?.port())) {
            Ok(v6) => return Ok((v4, Some(v6))),
            Err(e) if no_ipv6(&e) => return Ok((v4, None)),
            Err(_) => continue, // somebody else has it. Windows may call that "access denied"
        }
    }
    Err(std::io::Error::other("no free port for widgets"))
}

/// "Address not available" or "address family not supported" (Linux 97, macOS 47, Windows 10047).
fn no_ipv6(e: &std::io::Error) -> bool { e.kind() == std::io::ErrorKind::AddrNotAvailable || matches!(e.raw_os_error(), Some(n) if n == if cfg!(windows) { 10047 } else if cfg!(target_os = "macos") { 47 } else { 97 }) }

fn answer(s: &mut TcpStream, port: u16, page: &str) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let (mut buf, mut part, end) = (Vec::new(), [0u8; 4096], Instant::now() + Duration::from_secs(10));
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        if buf.len() > 16_384 || Instant::now() > end { return }
        match s.read(&mut part) { Ok(n) if n > 0 => buf.extend_from_slice(&part[..n]), _ => return }
    }
    let text = String::from_utf8_lossy(&buf).to_lowercase();
    let name = text.lines().find_map(|l| l.strip_prefix("host:")).and_then(|h| h.trim().strip_suffix(&format!(":{port}")));
    let ours = |n: &str| ["localhost", "127.0.0.1"].contains(&n) || n.strip_suffix(".localhost").is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()));
    let ok = text.starts_with("get / http/1.") && name.is_some_and(ours);
    let _ = s.write_all(if ok { page.as_bytes() } else { b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n" });
}

// ---- the library

#[derive(Clone, Serialize, Deserialize)]
struct Widget { #[serde(default)] id: String, title: String, code: String }

/// Where saved widgets go. Without a folder they last until DDayOS stops.
pub struct Library { dir: Option<PathBuf>, here: Mutex<Vec<Widget>> }

/// A short title in plain characters. Also used for what the model and saved files call a widget.
pub fn title(t: &str) -> String {
    let t: String = t.chars().filter(|c| !c.is_control() && !"\u{200b}\u{200e}\u{200f}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\u{feff}".contains(*c)).take(MAX_TITLE).collect();
    let t = t.trim_matches(|c: char| c.is_whitespace() || "\"'`*#.:[]".contains(c)).to_string();
    let mut c = t.chars();
    c.next().map_or("Widget".into(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn is_id(s: &str) -> bool { s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }

impl Library {
    pub fn new(dir: Option<PathBuf>) -> Library { Library { dir, here: Mutex::new(vec![]) } }
    pub fn lasting(&self) -> bool { self.dir.is_some() }

    fn read(p: &Path) -> Option<Widget> {
        let id = p.file_name()?.to_str()?.strip_suffix(".json").filter(|n| is_id(n))?.to_string();
        let m = std::fs::symlink_metadata(p).ok().filter(|m| m.is_file() && m.len() <= 6 * MAX_CODE as u64 + 4096)?; // in JSON one byte can take six
        let mut t = String::new();
        std::fs::File::open(p).ok()?.take(m.len()).read_to_string(&mut t).ok()?;
        let w: Widget = serde_json::from_str(&t).ok()?;
        // Someone may have changed the file: take nothing from it but a clean title and the text of the code.
        (w.code.len() <= MAX_CODE).then(|| Widget { id, title: title(&w.title), code: w.code })
    }
    fn all(&self) -> Vec<Widget> {
        let Some(d) = &self.dir else { return self.here.lock().unwrap().clone() };
        let mut v: Vec<Widget> = std::fs::read_dir(d).into_iter().flatten().flatten().take(2 * MAX_SAVED).filter_map(|e| Self::read(&e.path())).collect();
        v.sort_by_key(|w| w.title.to_lowercase());
        v
    }
    pub fn list(&self) -> serde_json::Value {
        serde_json::json!({"lasting": self.lasting(), "widgets": self.all().iter().map(|w| serde_json::json!({"id": w.id, "title": w.title})).collect::<Vec<_>>()})
    }
    pub fn open(&self, id: &str) -> Result<serde_json::Value, String> {
        let w = self.all().into_iter().find(|w| w.id == id).ok_or("This widget is no longer in the library.")?;
        Ok(serde_json::json!({"id": w.id, "title": w.title, "code": w.code}))
    }
    /// Save a new widget, or a new title for one that is there.
    pub fn save(&self, id: Option<&str>, name: &str, code: Option<&str>) -> Result<serde_json::Value, String> {
        let mut w = match id { Some(i) => self.all().into_iter().find(|w| w.id == i).ok_or("This widget is no longer in the library.")?, None => Widget { id: crate::engine::secret()[..16].to_string(), title: String::new(), code: String::new() } };
        w.title = title(name);
        if let Some(c) = code { w.code = c.to_string(); }
        if w.code.trim().is_empty() { return Err("There is nothing to save.".into()) }
        if w.code.len() > MAX_CODE { return Err("This widget is too large to save.".into()) }
        if id.is_none() && self.all().len() >= MAX_SAVED { return Err("The library is full. Delete a widget first.".into()) }
        match &self.dir {
            None => { let mut v = self.here.lock().unwrap(); v.retain(|x| x.id != w.id); v.push(w.clone()); }
            Some(d) => {
                let (tmp, to) = (d.join(format!("{}.new", w.id)), d.join(format!("{}.json", w.id)));
                let write = || -> std::io::Result<()> {
                    std::fs::create_dir_all(d)?;
                    let mut f = std::fs::File::create(&tmp)?;
                    f.write_all(serde_json::json!({"title": w.title, "code": w.code}).to_string().as_bytes())?;
                    f.sync_all()?;
                    std::fs::rename(&tmp, &to)
                };
                write().map_err(|e| format!("Could not save the widget: {e}. You can download it instead."))?;
            }
        }
        Ok(serde_json::json!({"id": w.id, "title": w.title}))
    }
    pub fn delete(&self, id: &str) -> Result<(), String> {
        if !is_id(id) { return Err("This widget is no longer in the library.".into()) }
        self.here.lock().unwrap().retain(|w| w.id != id);
        if let Some(d) = &self.dir { std::fs::remove_file(d.join(format!("{id}.json"))).map_err(|e| format!("Could not delete it: {e}"))?; }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_keeps_renames_and_deletes() {
        let d = std::env::temp_dir().join(format!("ddayos-widgets-test-{}", std::process::id()));
        for l in [Library::new(Some(d.clone())), Library::new(None)] {
            let id = l.save(None, " \"Tip\u{202e}\ncalculator\" ", Some("<p>x")).unwrap()["id"].as_str().unwrap().to_string();
            assert_eq!(l.list()["widgets"][0]["title"], "Tipcalculator");
            l.save(Some(&id), "Tips", None).unwrap();
            assert_eq!((l.open(&id).unwrap()["title"].clone(), l.open(&id).unwrap()["code"].clone()), ("Tips".into(), "<p>x".into()));
            assert!(l.save(None, "x", Some(" ")).is_err() && l.save(None, "x", Some(&"y".repeat(MAX_CODE + 1))).is_err() && l.save(Some("../../etc/passwd"), "x", None).is_err());
            assert!(l.delete("../x").is_err());
            let full = "\"\n\u{1}".repeat(MAX_CODE / 3); // as large as allowed, and all of it longer in the file
            let big = l.save(None, "big", Some(&full)).unwrap()["id"].as_str().unwrap().to_string();
            assert_eq!(l.open(&big).unwrap()["code"], full.as_str());
            l.delete(&big).unwrap();
            l.delete(&id).unwrap();
            assert!(l.open(&id).is_err() && l.list()["widgets"].as_array().unwrap().is_empty());
        }
        // Files that somebody else put there.
        for (n, t) in [("0123456789abcdef.json", r#"{"title":"\u0007<b>ok</b>","code":"c","id":"../../x","extra":1}"#), ("0123456789abcdee.json", "not json"), ("evil.json", r#"{"title":"a","code":"b"}"#), ("0123456789abcded.json", r#"{"title":1,"code":"b"}"#)] { std::fs::write(d.join(n), t).unwrap(); }
        let l = Library::new(Some(d.clone())).list();
        assert_eq!(l["widgets"], serde_json::json!([{"id": "0123456789abcdef", "title": "<b>ok</b>"}]));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn the_frame_answers_one_address_only() {
        let p = serve_frame(1).unwrap();
        let ask = |t: String| { let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, p)).unwrap(); s.write_all(t.as_bytes()).unwrap(); let mut o = String::new(); let _ = s.read_to_string(&mut o); o };
        assert!(ask(format!("GET / HTTP/1.1\r\nHost: a1b2.localhost:{p}\r\n\r\n")).starts_with("HTTP/1.1 200"));
        let page = ask(format!("GET / HTTP/1.1\r\nHost: localhost:{p}\r\n\r\n"));
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("sandbox allow-scripts;") && page.contains("Connection-Allowlist: ()"));
        for bad in [format!("GET /api/status HTTP/1.1\r\nHost: localhost:{p}\r\n\r\n"), format!("GET / HTTP/1.1\r\nHost: evil.example:{p}\r\n\r\n"), format!("GET / HTTP/1.1\r\nHost: a.b.localhost:{p}\r\n\r\n"), format!("POST / HTTP/1.1\r\nHost: localhost:{p}\r\n\r\n")] { assert!(ask(bad).starts_with("HTTP/1.1 404")); }
    }
}
