//! Small HTTP/1.1 server for this PC only. One request per connection.
//! Every address sits under a random path, and Host and Origin are checked, so other web pages cannot use it.
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use zeroize::Zeroize;

const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 64;
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; font-src 'self'; worker-src 'self' blob:; img-src 'self' data: blob:; form-action 'none'; base-uri 'none'; frame-ancestors 'none'";

/// The one address the chat may show in a frame: where widgets run.
static FRAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
pub fn allow_frame(port: Option<u16>) { let _ = FRAME.set(port.map(|p| format!("; frame-src http://*.localhost:{p}/ http://localhost:{p}/ http://127.0.0.1:{p}/")).unwrap_or_default()); }

pub struct Request {
    pub method: String,
    /// Path after the secret prefix, for example "/api/status".
    pub path: String,
    pub body: Vec<u8>,
    /// The Range header, as sent.
    pub range: Option<String>,
    pub stream: TcpStream,
}

impl Drop for Request {
    fn drop(&mut self) {
        self.body.zeroize(); // may hold a key or passphrase
    }
}

impl Request {
    pub fn reply(&mut self, code: u16, kind: &str, body: &[u8]) {
        let _ = write!(self.stream, "{}Content-Length: {}\r\n\r\n", head(code, kind), body.len());
        let _ = self.stream.write_all(body);
    }
    pub fn json(&mut self, code: u16, v: &serde_json::Value) {
        self.reply(code, "application/json", v.to_string().as_bytes());
    }
    /// Send a file from the stick, or the one part of it that was asked for. Maps are read in small parts.
    pub fn file(&mut self, path: &std::path::Path, kind: &str) {
        let open = std::fs::File::open(path).and_then(|f| { let m = f.metadata()?; Ok((f, m)) });
        let Ok((mut f, m)) = open else { return self.reply(404, "text/plain", b"Not found") };
        if !m.is_file() { return self.reply(404, "text/plain", b"Not found") }
        let size = m.len();
        let (code, from, len, extra) = match self.range.as_deref().map(|r| part(r, size)) {
            None | Some(Part::All) => (200, 0, size, String::new()),
            Some(Part::Some(a, b)) => (206, a, b - a + 1, format!("Content-Range: bytes {a}-{b}/{size}\r\n")),
            Some(Part::Outside) => { let _ = write!(self.stream, "{}Content-Range: bytes */{size}\r\nContent-Length: 0\r\n\r\n", head(416, "text/plain")); return }
        };
        if f.seek(SeekFrom::Start(from)).is_err() { return self.reply(500, "text/plain", b"The file could not be read") }
        let _ = write!(self.stream, "{}Accept-Ranges: bytes\r\n{extra}Content-Length: {len}\r\n\r\n", head(code, kind));
        let _ = io::copy(&mut f.take(len), &mut self.stream);
    }
    /// Start a stream of events. The caller writes to the returned stream; a write error means the page went away.
    pub fn events(&mut self) -> io::Result<TcpStream> {
        self.stream.write_all(format!("{}\r\n", head(200, "text/event-stream")).as_bytes())?;
        self.stream.try_clone()
    }
}

enum Part { All, Some(u64, u64), Outside }
/// One range, "bytes=a-b", "bytes=a-" or "bytes=-n". Anything else gets the whole file, as the standard allows.
fn part(r: &str, size: u64) -> Part {
    let Some((a, b)) = r.strip_prefix("bytes=").and_then(|r| r.split_once('-')) else { return Part::All };
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), _) if a >= size => Part::Outside,
        (Ok(a), Ok(b)) if a <= b => Part::Some(a, b.min(size - 1)),
        (Ok(a), Err(_)) if b.is_empty() => Part::Some(a, size - 1),
        (Err(_), Ok(n)) if a.is_empty() && n > 0 && size > 0 => Part::Some(size.saturating_sub(n), size - 1),
        _ => Part::All,
    }
}

/// The path below a folder for an address, or nothing if it could lead outside or to a hidden file.
pub fn inside(address: &str) -> Option<std::path::PathBuf> {
    let mut raw = Vec::new();
    let mut b = address.bytes();
    while let Some(c) = b.next() {
        raw.push(if c == b'%' { let h = [b.next()?, b.next()?]; u8::from_str_radix(std::str::from_utf8(&h).ok()?, 16).ok()? } else { c });
    }
    let t = String::from_utf8(raw).ok()?;
    let ok = |p: &str| !p.is_empty() && !p.starts_with('.') && !p.ends_with(['.', ' ']) && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_. @".contains(c));
    let parts: Vec<&str> = t.split('/').collect();
    parts.iter().all(|p| ok(p)).then(|| parts.iter().collect())
}

pub fn kind_of(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8", "css" => "text/css; charset=utf-8", "js" | "mjs" => "text/javascript; charset=utf-8", "json" => "application/json",
        "txt" => "text/plain; charset=utf-8", "csv" => "text/csv; charset=utf-8", "svg" => "image/svg+xml", "png" => "image/png", "woff2" => "font/woff2", "pdf" => "application/pdf", _ => "application/octet-stream",
    }
}

fn head(code: u16, kind: &str) -> String {
    let text = match code { 200 => "OK", 206 => "Partial Content", 416 => "Range Not Satisfiable", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 413 => "Too Large", _ => "Error" };
    format!(
        "HTTP/1.1 {code} {text}\r\nContent-Type: {kind}\r\nConnection: close\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\n\
         Cross-Origin-Opener-Policy: same-origin\r\n{}",
        if kind == "application/pdf" { String::new() } else { format!("Content-Security-Policy: {CSP}{}\r\n", FRAME.get().map_or("", String::as_str)) } // the browser's own PDF viewer needs none
    )
}

pub fn send_event(s: &mut TcpStream, v: &serde_json::Value) -> io::Result<()> {
    s.write_all(format!("data: {v}\n\n").as_bytes())
}

/// Bind the wanted port, or any free one.
pub fn bind(want: u16) -> io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, want)).or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))
}

pub fn serve(listener: TcpListener, secret: String, ticket: Arc<Mutex<Option<String>>>, handler: Arc<dyn Fn(Request) + Send + Sync>) {
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming().flatten() {
        if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            open.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let (secret, ticket, handler, count) = (secret.clone(), ticket.clone(), handler.clone(), open.clone());
        std::thread::spawn(move || {
            struct Done(Arc<AtomicUsize>);
            impl Drop for Done { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); } }
            let _done = Done(count);
            if let Some(req) = read_request(stream, port, &secret, &ticket) { handler(req) }
        });
    }
}

fn read_request(mut stream: TcpStream, port: u16, secret: &str, ticket: &Mutex<Option<String>>) -> Option<Request> {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
    let deadline = Instant::now() + Duration::from_secs(30);
    let (mut buf, mut chunk) = (Vec::new(), [0u8; 8192]);
    let head_len = loop {
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break p + 4 }
        if buf.len() > MAX_HEAD || Instant::now() > deadline { return None }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 { return None }
        buf.extend_from_slice(&chunk[..n]);
    };
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut parsed = httparse::Request::new(&mut headers);
    parsed.parse(&buf[..head_len]).ok()?;
    let (method, target) = (parsed.method?.to_string(), parsed.path?.to_string());
    let get = |n: &str| {
        let mut found = parsed.headers.iter().filter(|h| h.name.eq_ignore_ascii_case(n));
        let first = found.next().and_then(|h| std::str::from_utf8(h.value).ok()).map(str::to_string);
        if found.next().is_some() { Some(String::from("\0repeated")) } else { first }
    };
    let (host, origin, kind, len) = (get("host"), get("origin"), get("content-type"), get("content-length"));
    let range = get("range");
    // Browsers say where a request comes from, also when they leave out Origin. A page of another site gets nothing, not even with the right path.
    let (site, mode, dest) = (get("sec-fetch-site"), get("sec-fetch-mode"), get("sec-fetch-dest"));
    let site_ok = site.is_none_or(|s| s == "same-origin" || s == "none") || mode.as_deref() == Some("navigate") && dest.as_deref() == Some("document");
    let chunked = get("transfer-encoding").is_some();
    let mut req = Request { method, path: String::new(), body: Vec::new(), range, stream };
    let me = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let host_ok = host.as_deref().is_some_and(|h| me.iter().any(|m| m == h));
    let origin_ok = origin.as_deref().is_none_or(|o| me.iter().any(|m| o.strip_prefix("http://") == Some(m)));
    // The browser is started with a ticket that works once, because other users may see its command line.
    if host_ok && origin.is_none() && req.method == "GET" {
        let mut t = ticket.lock().unwrap();
        if t.as_deref().is_some_and(|t| target.strip_prefix('/').is_some_and(|p| same(p.as_bytes(), t.as_bytes()))) {
            *t = None;
            let _ = write!(req.stream, "HTTP/1.1 303 See Other\r\nLocation: /{secret}/\r\nContent-Length: 0\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\r\n");
            return None
        }
    }
    let rest = target.split('?').next().unwrap_or("").strip_prefix('/').and_then(|t| {
        let (first, rest) = t.split_once('/')?;
        same(first.as_bytes(), secret.as_bytes()).then(|| format!("/{rest}"))
    });
    let Some(path) = rest.filter(|_| host_ok) else { req.reply(404, "text/plain", b"Not found"); return None };
    if !origin_ok || !site_ok { req.reply(403, "text/plain", b"Not allowed"); return None }
    req.path = path;
    if req.method == "POST" {
        if !kind.is_some_and(|k| k.starts_with("application/json")) || chunked { req.reply(400, "text/plain", b"JSON only"); return None }
        let len: usize = len.and_then(|l| l.parse().ok()).unwrap_or(0);
        if len > MAX_BODY { req.reply(413, "text/plain", b"Too large"); return None }
        req.body = Vec::with_capacity(len); // no regrowth: a moved buffer would leave key copies behind
        req.body.extend_from_slice(&buf[head_len..buf.len().min(head_len + len)]);
        while req.body.len() < len {
            if Instant::now() > deadline { return None }
            let want = chunk.len().min(len - req.body.len());
            let n = req.stream.read(&mut chunk[..want]).ok()?;
            if n == 0 { return None }
            req.body.extend_from_slice(&chunk[..n]);
        }
        chunk.zeroize();
    } else if req.method != "GET" { req.reply(405, "text/plain", b"GET or POST only"); return None }
    buf.zeroize();
    Some(req)
}

/// Compare without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn talk(port: u16, text: &str) -> String {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        s.write_all(text.as_bytes()).unwrap();
        let mut o = String::new();
        let _ = s.read_to_string(&mut o);
        o
    }
    #[test]
    fn ranges_and_paths() {
        let p = |r: &str| match part(r, 100) { Part::All => (1, 0), Part::Some(a, b) => (a, b), Part::Outside => (0, 0) };
        for (r, w) in [("bytes=0-9", (0, 9)), ("bytes=90-500", (90, 99)), ("bytes=95-", (95, 99)), ("bytes=-5", (95, 99)), ("bytes=-500", (0, 99)), ("bytes=100-", (0, 0)), ("bytes=9-3", (1, 0)), ("lines=1-2", (1, 0)), ("bytes=0-1,5-6", (1, 0))] { assert_eq!(p(r), w, "{r}"); }
        assert!(matches!(part("bytes=0-", 0), Part::Outside));
        assert_eq!(inside("fonts/Noto%20Sans%20Regular/0-255.pbf").unwrap(), ["fonts", "Noto Sans Regular", "0-255.pbf"].iter().collect::<std::path::PathBuf>());
        for bad in ["", "a//b", "../x", "a/../b", "a/%2e%2e/b", "a%2Fb/%2E%2E%2Fc", "C:/x", "a\\b", "a%5Cb", ".git/x", "a%00", "%", "x.", "/etc/passwd"] { assert!(inside(bad).is_none(), "{bad}"); }
    }
    #[test]
    fn only_the_right_path_host_and_origin_pass() {
        let l = bind(0).unwrap();
        let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || serve(l, "abc".into(), Arc::new(Mutex::new(Some("once".into()))), Arc::new(|mut r: Request| { let b = r.path.clone() + "|" + &String::from_utf8_lossy(&r.body); r.reply(200, "text/plain", b.as_bytes()) })));
        let ok = format!("Host: 127.0.0.1:{p}\r\n");
        assert!(talk(p, &format!("GET /abc/x?q=1 HTTP/1.1\r\n{ok}\r\n")).ends_with("/x|"));
        assert!(talk(p, &format!("GET /once HTTP/1.1\r\n{ok}\r\n")).contains("Location: /abc/\r\n"));
        assert!(talk(p, &format!("GET /once HTTP/1.1\r\n{ok}\r\n")).starts_with("HTTP/1.1 404"));
        assert!(talk(p, &format!("GET /abd/x HTTP/1.1\r\n{ok}\r\n")).starts_with("HTTP/1.1 404"));
        assert!(talk(p, "GET /abc/x HTTP/1.1\r\nHost: evil.example\r\n\r\n").starts_with("HTTP/1.1 404"));
        assert!(talk(p, &format!("GET /abc/x HTTP/1.1\r\n{ok}Origin: http://evil.example\r\n\r\n")).starts_with("HTTP/1.1 403"));
        assert!(talk(p, &format!("GET /abc/x HTTP/1.1\r\n{ok}Origin: null\r\n\r\n")).starts_with("HTTP/1.1 403")); // a sandboxed frame
        for (site, mode, dest, code) in [("cross-site", "no-cors", "image", 403), ("same-site", "no-cors", "empty", 403), ("cross-site", "navigate", "iframe", 403), ("same-origin", "cors", "empty", 200), ("none", "navigate", "document", 200)] {
            assert!(talk(p, &format!("GET /abc/x HTTP/1.1\r\n{ok}Sec-Fetch-Site: {site}\r\nSec-Fetch-Mode: {mode}\r\nSec-Fetch-Dest: {dest}\r\n\r\n")).starts_with(&format!("HTTP/1.1 {code}")), "{site} {dest}");
        }
        assert!(talk(p, &format!("POST /abc/x HTTP/1.1\r\n{ok}Content-Type: text/plain\r\nContent-Length: 2\r\n\r\n{{}}")).starts_with("HTTP/1.1 400"));
        assert!(talk(p, &format!("POST /abc/x HTTP/1.1\r\n{ok}Content-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}")).ends_with("/x|{}"));
        assert!(talk(p, &format!("POST /abc/x HTTP/1.1\r\n{ok}Content-Type: application/json\r\nContent-Length: 99999999\r\n\r\n")).starts_with("HTTP/1.1 413"));
    }
}
