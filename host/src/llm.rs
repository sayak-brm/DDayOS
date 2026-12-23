//! Chat requests: the same OpenAI-style call for the local engine and for remote services.
use crate::vault::Service;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

pub enum Piece { Text(String), Thinking(String), Speed(f64) }

/// Rules for where a key may go. Returns the cleaned base address, and whether it leaves this PC in clear text.
pub fn check_base(base: &str, lan_http_ok: bool) -> Result<String, String> {
    let b = base.trim().trim_end_matches('/');
    let uri: ureq::http::Uri = b.parse().map_err(|_| "This is not a valid address.")?;
    let auth = uri.authority().ok_or("The address needs a server name.")?;
    if auth.as_str().contains('@') { return Err("Put the key in the key field, not in the address.".into()) }
    if uri.query().is_some() || b.contains('#') { return Err("The address must not contain ? or #.".into()) }
    let host = auth.host().trim_matches(['[', ']']);
    match uri.scheme_str() {
        Some("https") => Ok(b.to_string()),
        Some("http") => {
            let ip: Option<IpAddr> = if host.eq_ignore_ascii_case("localhost") { Some(Ipv4Addr::LOCALHOST.into()) } else { host.parse().ok() };
            match ip {
                Some(i) if i.is_loopback() => Ok(b.to_string()),
                Some(IpAddr::V4(i)) if i.is_private() || i.is_link_local() => {
                    if lan_http_ok { Ok(b.to_string()) } else { Err("LAN_HTTP: Plain http sends the key and your text unprotected over the local network.".into()) }
                }
                _ => Err("Use https. Plain http is only allowed for this PC, or for a local network address given as numbers.".into()),
            }
        }
        _ => Err("The address must start with https://".into()),
    }
}

fn agent(remote: bool) -> ureq::Agent {
    static ONCE: std::sync::Once = std::sync::Once::new();
    #[allow(deprecated)] // ring builds on every system we need
    ONCE.call_once(|| { let _ = rustls::crypto::ring::default_provider().install_default(); });
    ureq::Agent::config_builder()
        .max_redirects(0) // a redirect could carry the key to another server
        .proxy(None)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(if remote { 15 } else { 5 })))
        .timeout_recv_response(Some(Duration::from_secs(if remote { 120 } else { 1800 })))
                // no answer at all for this long means the service is gone
        .timeout_per_read(Some(Duration::from_secs(if remote { 180 } else { 1800 })))
        .user_agent("DDayOS")
        .build()
        .into()
}

/// Stream one answer. `each` returns false to stop early.
pub fn chat(base: &str, service: Option<&Service>, mut body: Value, each: &mut dyn FnMut(Piece) -> bool) -> Result<(), String> {
    body["stream"] = json!(true);
    let mut r = agent(service.is_some()).post(format!("{base}/chat/completions")).header("Content-Type", "application/json");
    if let Some(s) = service.filter(|s| !s.key.is_empty()) { r = r.header("Authorization", format!("Bearer {}", s.key)); }
    let hide = |t: String| match service { Some(s) if s.key.len() > 3 => t.replace(&s.key, "[key hidden]"), _ => t };
    let resp = r.send(body.to_string()).map_err(|e| hide(format!("No answer from the service: {e}")))?;
    let code = resp.status().as_u16();
    let mut reader = BufReader::new(resp.into_body().into_reader());
    if code != 200 {
        let mut t = Vec::new();
        let _ = reader.take(2000).read_to_end(&mut t);
        let t = String::from_utf8_lossy(&t).into_owned();
        let msg = serde_json::from_str::<Value>(&t).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_string)).unwrap_or(t);
        let hint = match code { 301..=399 => " The service tried to send us to another address, which is refused.", 401 | 403 => " Check the key.", _ => "" };
        let msg = hide(msg);
        return Err(hide(format!("The service answered with error {code}.{hint} {}", msg.chars().take(400).collect::<String>())));
    }
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = (&mut reader).take(1 << 20).read_until(b'\n', &mut line).map_err(|e| hide(format!("The answer broke off: {e}")))?;
        if n == 0 { return Ok(()) }
        let Some(data) = line.strip_prefix(b"data:") else { continue };
        let data = data.trim_ascii();
        if data == b"[DONE]" { return Ok(()) }
        let Ok(v) = serde_json::from_slice::<Value>(data) else { continue };
        if let Some(m) = v["error"]["message"].as_str() { return Err(hide(m.to_string())) }
        let d = &v["choices"][0]["delta"];
        for (k, think) in [("reasoning_content", true), ("reasoning", true), ("content", false)] {
            if let Some(t) = d[k].as_str().filter(|t| !t.is_empty()) {
                if !each(if think { Piece::Thinking(t.into()) } else { Piece::Text(t.into()) }) { return Ok(()) }
            }
        }
        if let Some(s) = v["timings"]["predicted_per_second"].as_f64() { each(Piece::Speed(s)); }
    }
}

#[cfg(test)]
mod net_tests {
    /// Real certificates checked against the built-in list. Needs internet; no key is sent.
    #[test]
    #[ignore]
    fn tls_works_and_bad_certificates_fail() {
        super::agent(true).get("https://www.kiwix.org/").call().unwrap();
        for bad in ["https://expired.badssl.com/", "https://wrong.host.badssl.com/", "https://self-signed.badssl.com/"] { assert!(super::agent(true).get(bad).call().is_err(), "{bad}") }
    }
}

/// Small helper for our own local programs.
pub fn local_get(url: &str, limit: u64, timeout: Duration) -> Result<Vec<u8>, String> {
    let r = agent(false).get(url).config().timeout_global(Some(timeout)).build().call().map_err(|e| e.to_string())?;
    if r.status() != 200 { return Err(format!("status {}", r.status())) }
    let mut v = Vec::new();
    r.into_body().into_reader().take(limit).read_to_end(&mut v).map_err(|e| e.to_string())?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::check_base;
    #[test]
    fn where_keys_may_go() {
        for ok in ["https://api.example.com/v1", "https://api.example.com/v1/", "http://127.0.0.1:1234/v1", "http://localhost:1234", "http://[::1]:80/v1"] { check_base(ok, false).unwrap(); }
        for bad in ["http://api.example.com/v1", "ftp://x", "api.example.com", "https://me:key@x.example", "http://192.168.1.5:80", "http://127.0.0.1.evil.example", "https://x.example/v1?key=1", "http://8.8.8.8", ""] {
            assert!(check_base(bad, false).is_err(), "{bad}")
        }
        check_base("http://192.168.1.5:8080/v1", true).unwrap();
        assert!(check_base("http://8.8.8.8", true).is_err());
    }
}
