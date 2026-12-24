//! Document library: runs kiwix-serve, searches it and pulls short passages for the chat.
use crate::{llm, proc};
use std::collections::HashSet;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

pub struct Library { _tool: std::sync::Mutex<proc::Tool>, pub port: u16 }
/// A short, hand-picked text from an official source, used before any search result.
pub struct Card { title: String, source: String, link: String, keywords: Vec<String>, text: String }

/// The cards are read at once and need no library: a small model must not answer these questions from memory.
pub fn read_cards(dir: &Path) -> Vec<Card> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "txt")).filter_map(|e| {
        let t = std::fs::read_to_string(e.path()).ok()?.replace('\r', "");
        let (head, text) = t.split_once("\n\n")?;
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
        Some(Card { title: get("title:"), source: get("source:"), link: get("link:").strip_prefix("docs/html/").map(|p| format!("pages/{p}")).unwrap_or_default(), keywords: get("keywords:").split(' ').map(|w| stem(w).to_string()).collect(), text: text.trim().to_string() })
    }).collect()
}

/// The card that fits a question: at least two of its words, and half of them. A cry of one or two words, such as "He is not breathing"
/// or "Fire!", is enough when it names what the card is about.
pub fn card_for(cards: &[Card], question: &str) -> Option<Source> {
    let base = words(question);
    let asked: Vec<&str> = base.iter().map(|w| stem(w)).collect();
    let named = |c: &Card| words(&c.title).iter().filter(|w| asked.contains(&stem(w))).count();
    let (n, t, c) = cards.iter().map(|c| (asked.iter().filter(|a| c.keywords.iter().any(|k| k == *a)).count(), named(c), c)).max_by_key(|(n, t, _)| (*n, *t))?;
    let (n, t, c) = if n < 2 { cards.iter().map(|c| (n, named(c), c)).max_by_key(|(_, t, _)| *t)? } else { (n, t, c) };
    ((n >= 2 && n * 2 >= asked.len()) || (asked.len() <= 2 && t >= 1)).then(|| c.found())
}
impl Card { fn found(&self) -> Source { Source { title: self.title.clone(), book: self.source.clone(), url: self.link.clone(), text: self.text.clone(), score: 9.0 } } }

/// The card somebody asks for by its topic. Words of its title count most, and the card whose title says little else wins:
/// "bleeding" is "Severe bleeding", not "Shock after injury, bleeding or burns".
pub fn card_named(cards: &[Card], topic: &str) -> Option<Source> {
    let asked = words(topic);
    let score = |c: &Card| {
        let t = words(&c.title);
        let named = asked.iter().filter(|a| t.iter().any(|w| stem(w) == stem(a))).count();
        let known = asked.iter().filter(|a| c.keywords.iter().any(|k| k == stem(a))).count();
        (3 * named + known) as f64 + named as f64 / t.len().max(1) as f64
    };
    let (n, c) = cards.iter().map(|c| (score(c), c)).max_by(|a, b| a.0.total_cmp(&b.0))?;
    (n >= 1.0).then(|| c.found())
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Source { pub title: String, pub book: String, pub url: String, #[serde(skip)] pub text: String, #[serde(skip)] score: f64 }

pub fn start(root: &Path, bin: &Path) -> Result<Library, String> {
    let dir = root.join("docs");
    if !std::fs::read_dir(dir.join("zim")).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.path().extension().is_some_and(|x| x == "zim")))) {
        return Err("No document library found in docs/zim.".into())
    }
    let exe = bin.join(if cfg!(windows) { "kiwix-serve.exe" } else { "kiwix-serve" });
    // Its port cannot be handed over ready-made, so find a free one first.
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 8790)).or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))
        .and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port();
    let mut c = proc::command(&exe);
    c.current_dir(&dir).args(["--address", "127.0.0.1", "--port", &port.to_string(), "--blockexternal", "--skipInvalid", "zim"]).stdout(Stdio::null()).stderr(Stdio::null());
    let mut tool = proc::Tool::start(c).map_err(|e| format!("The document library could not start: {e}"))?;
    let end = Instant::now() + Duration::from_secs(900); // slow disks need minutes to open 257 files
    while tool.running() && Instant::now() < end {
        let answered = llm::local_get(&format!("http://127.0.0.1:{port}/catalog/v2/entries?count=1"), 1 << 16, Duration::from_secs(3)).is_ok_and(|b| b.windows(5).any(|w| w == b"<feed"));
        if answered {
            // Someone else could have taken the port first; then our own server ends with an error.
            std::thread::sleep(Duration::from_millis(300));
            if !tool.running() { break }
            return Ok(Library { _tool: std::sync::Mutex::new(tool), port })
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("The document library did not start.".into())
}

const STOP: &str = " a about after all also am an and any are as at be because been before being best between but by can could did do does doing down each \
 explain few find first for from get give had has have having he her here hers him his how i if in into is it its just kind know let like list long make many me \
 mean more most much must my need new no nor not now of off often on once one only or other our out over own please right safely same she should show so some such tell than \
 that the their them then there these they thing this those through to too under until up us use used using very want was way we well were what when where which \
 while who whom whose why will with without work would write you your ";

pub fn words(q: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    q.to_lowercase().split(|c: char| !(c.is_alphanumeric() || "_+#-.".contains(c))).map(|w| w.trim_matches(['.', '-', '#', '+']).to_string())
        .filter(|w| w.chars().count() > 1 && !STOP.contains(&format!(" {w} ")) && seen.insert(w.clone())).take(8).collect()
}

/// Crude word stem, so "drinking" matches "drink" and "burns" matches "burn".
fn stem(w: &str) -> &str {
    for s in ["ing", "ed", "es", "s", "e"] { if let Some(r) = w.strip_suffix(s) { if r.len() > 3 { return r } } }
    w
}

fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn tag<'a>(s: &'a str, t: &str) -> &'a str { s.split_once(&format!("<{t}>")).and_then(|(_, r)| r.split_once(&format!("</{t}>"))).map_or("", |(v, _)| v) }

impl Library {
    pub fn url(&self) -> String { format!("http://127.0.0.1:{}/", self.port) }

    fn hits(&self, terms: &str) -> Vec<(String, String, String, String)> {
        let u = format!("{}search?pattern={}&books.filter.lang=eng&format=xml&pageLength=12", self.url(), encode(terms));
        let Ok(b) = llm::local_get(&u, 1 << 20, Duration::from_secs(30)) else { return vec![] };
        String::from_utf8_lossy(&b).split("<item>").skip(1).filter_map(|i| {
            let link = entities(tag(i, "link"));
            link.starts_with("/content/").then(|| (entities(tag(i, "title")), link, plain(&entities(tag(i, "description"))), entities(tag(tag(i, "book"), "title"))))
        }).collect()
    }

    /// Up to three passages for a question, the card first. `extra` are search phrases suggested by the model. `budget` is total characters.
    pub fn find(&self, question: &str, extra: &[String], budget: usize, card: Option<Source>) -> Vec<Source> {
        if !self._tool.lock().unwrap().running() { return card.into_iter().collect() }
        let base = words(question);
        let mut queries: Vec<String> = extra.iter().map(|e| words(e).join(" ")).filter(|q| !q.is_empty()).take(2).collect();
        if !base.is_empty() { queries.push(base.join(" ")); }
        let mut terms: Vec<String> = queries.iter().flat_map(|q| q.split(' ')).chain(base.iter().map(String::as_str)).map(|w| stem(w).to_string()).collect();
        terms.sort(); terms.dedup();
        let mut all: Vec<Source> = vec![];
        for (qi, q) in queries.iter().enumerate() {
            let qt: Vec<&str> = q.split(' ').map(stem).collect();
            for (rank, (title, link, snip, book)) in self.hits(q).into_iter().enumerate() {
                let t = title.to_lowercase();
                let title_words = words(&title);
                let in_title = qt.iter().filter(|w| title_words.iter().any(|x| x.starts_with(**w))).count() as f64;
                let in_text = qt.iter().filter(|w| snip.to_lowercase().contains(**w)).count() as f64;
                // Titles made up of the search words are the best sign; long titles with one match are weak.
                let score = 3.0 * in_title / qt.len() as f64 + 2.0 * in_title / title_words.len().max(1) as f64 + in_text / qt.len() as f64 - 0.08 * rank as f64
                    - 0.2 * qi as f64 - if t.starts_with("category:") || t.starts_with("list of") || t.starts_with("portal:") { 3.0 } else { 0.0 };
                match all.iter_mut().find(|s| s.title.eq_ignore_ascii_case(&title)) {
                    Some(s) => s.score = s.score.max(score) + 0.7, // found twice
                    None => all.push(Source { title, book, url: format!("http://127.0.0.1:{}{link}", self.port), text: String::new(), score }),
                }
            }
        }
        all.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut out: Vec<Source> = card.into_iter().collect();
        let best = all.first().map_or(0.0, |s| s.score);
        for mut s in all.into_iter().take(7).filter(|s| s.score >= 0.5 * best) {
            let raw = s.url.replacen("/content/", "/raw/", 1);
            let (book, path) = raw.split_once("/raw/").and_then(|(_, r)| r.split_once('/')).unwrap_or(("", ""));
            let Ok(html) = llm::local_get(&format!("{}raw/{book}/content/{path}", self.url()), 3 << 20, Duration::from_secs(15)) else { continue };
            s.text = passage(&text_of(&String::from_utf8_lossy(&html)), &terms, budget / 3);
            if s.text.len() > 80 && !out.iter().any(|o| o.text == s.text) { out.push(s); }
            if out.len() == 3 { break }
        }
        out
    }
}

/// The best stretch of an article for these word stems.
pub fn passage(text: &str, terms: &[String], max: usize) -> String {
    let paras: Vec<&str> = text.lines().map(str::trim).filter(|p| p.len() > 1).collect();
    let score: Vec<f64> = paras.iter().map(|p| {
        let l = p.to_lowercase();
        let hit = terms.iter().filter(|t| l.contains(t.as_str())).count() as f64;
        hit * hit * (p.len().min(400) as f64 / 400.0).max(0.25)
    }).collect();
    let (mut best, mut at) = (-1.0, 0);
    for i in (0..paras.len()).filter(|i| *i == 0 || score[*i] > 0.0) {
        let (mut len, mut s) = (0, 0.0);
        for j in i..paras.len() { if len > max { break } len += paras[j].len(); s += score[j]; }
        s += if i == 0 { 0.5 } else { 0.0 };
        if s > best + 0.01 { best = s; at = i; }
    }
    let mut o = String::new();
    for p in &paras[at.min(paras.len())..] {
        let left = max.saturating_sub(o.len());
        if left < 40 { break }
        if p.len() <= left { o.push_str(p) } else { o.extend(p.char_indices().take_while(|(i, _)| *i < left).map(|(_, c)| c)); o.push('…') }
        o.push('\n');
    }
    o.trim().to_string()
}

pub fn entities(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let end = r.char_indices().take(12).find(|(_, c)| *c == ';').map(|(i, _)| i);
        let c = end.and_then(|e| match &r[1..e] {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '),
            "ndash" => Some('–'), "mdash" => Some('—'), "deg" => Some('°'), "times" => Some('×'), "hellip" => Some('…'), "rsquo" => Some('’'), "frac12" => Some('½'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        });
        match (c, end) { (Some(c), Some(e)) => { o.push(c); r = &r[e + 1..]; } _ => { o.push('&'); r = &r[1..]; } }
    }
    o + r
}

fn plain(s: &str) -> String { let mut on = true; s.chars().filter(|c| match c { '<' => { on = false; false } '>' => { on = true; false } _ => on }).collect() }

/// Readable text of an HTML page: scripts, menus and reference lists removed, one block per line.
pub fn text_of(html: &str) -> String {
    let mut o = String::new();
    let (mut r, mut skip): (&str, Option<String>) = (html, None);
    let body = html.find("<body").unwrap_or(0);
    r = &r[body..];
    while let Some(i) = r.find('<') {
        if skip.is_none() { o.push_str(&r[..i]); }
        r = &r[i..];
        if r.starts_with("<!--") { r = r.find("-->").map_or("", |e| &r[e + 3..]); continue }
        let Some(e) = r.find('>') else { break };
        let t = &r[1..e];
        let name: String = t.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
        let closing = t.starts_with('/');
        r = &r[e + 1..];
        if let Some(s) = &skip { if closing && *s == name { skip = None } continue }
        let drop_tag = matches!(name.as_str(), "script" | "style" | "nav" | "noscript" | "svg" | "head" | "button" | "footer") || (name == "sup" && t.contains("reference")) || (name == "ol" && t.contains("references"));
        if drop_tag && !closing && !t.ends_with('/') { skip = Some(name); continue }
        if matches!(name.as_str(), "p" | "div" | "br" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "pre" | "table" | "ul" | "ol" | "dt" | "dd" | "section" | "blockquote") { o.push('\n') }
        else if matches!(name.as_str(), "td" | "th") { o.push(' ') }
    }
    if skip.is_none() { o.push_str(r); }
    let o = entities(&o);
    o.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn html_to_text() {
        let h = "<html><head><title>x</title></head><body><script>bad<b></script><h1>Water &amp; you</h1><p>Boil for <b>1&nbsp;minute</b>.<sup class=\"reference\"><a>[1]</a></sup></p><!-- <p>no --><ul><li>a<li>b</ul>tail";
        assert_eq!(text_of(h), "Water & you\nBoil for 1 minute.\na\nb\ntail");
    }
    #[test]
    fn odd_input_does_not_panic() {
        for h in ["<", "&", "&#xFFFFFFFF;", "<p", "é<", "&é;", "<script>", "<!--", "&#0;ü<ü>"] { text_of(h); entities(h); passage(h, &["x".into()], 5); }
        passage(&"ü".repeat(500), &["ü".into()], 101);
    }
    #[test]
    fn cards_are_found_by_everyday_questions() {
        let c = |t: &str, k: &str| Card { title: t.into(), source: "s".into(), link: String::new(), keywords: k.split(' ').map(|w| stem(w).to_string()).collect(), text: "x".into() };
        let cards = [c("Water", "water drink drinking bleach purify disinfect safe clean"), c("Bleeding", "stop severe bleeding wound leg tourniquet")];
        let hit = |q: &str| card_for(&cards, q).map(|s| s.title);
        assert_eq!(hit("How much bleach do I add to a gallon of water to disinfect it?").as_deref(), Some("Water"));
        assert_eq!(hit("How do I stop severe bleeding from a leg wound?").as_deref(), Some("Bleeding"));
        assert_eq!(hit("What is the boiling point of water?"), None);
        assert_eq!(hit(""), None);
        assert_eq!((hit("He is bleeding!").as_deref(), hit("bleeding leg").as_deref(), hit("Nice leg")), (Some("Bleeding"), Some("Bleeding"), None));
        let more = [c("Severe bleeding", "stop blood wound"), c("Shock after injury, bleeding or burns", "shock pale")];
        assert_eq!((card_named(&more, "bleeding").unwrap().title, card_named(&more, "shock").unwrap().title), ("Severe bleeding".into(), "Shock after injury, bleeding or burns".to_string()));
        let named = |q: &str| card_named(&cards, q).map(|s| s.title);
        assert_eq!((named("severe bleeding").as_deref(), named("tourniquet").as_deref(), named("poetry")), (Some("Bleeding"), Some("Bleeding"), None));
    }
    #[test]
    fn question_words() { assert_eq!(words("How do I make river water safe to drink?"), ["river", "water", "safe", "drink"]); assert_eq!(words("What is C++ std::vector?"), ["c", "std", "vector"][1..].to_vec()); }
    #[test]
    fn best_passage() { let t = format!("intro\n{}\nBoil the water for one minute to make it safe.\nend", "filler text here\n".repeat(50)); assert!(passage(&t, &["boil".into(), "water".into()], 60).starts_with("Boil")); }
}
