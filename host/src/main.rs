//! DDayOS host. One program: serves the interface on this PC only, runs the document library and the local model,
//! talks to remote services when asked, and keeps their keys.
mod actions;
mod check;
mod docs;
mod engine;
mod http;
mod llm;
mod proc;
mod vault;
mod widgets;

use actions::Step;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use vault::Service;

struct App {
    root: PathBuf,
    engine: Arc<engine::Engine>,
    library: Mutex<Result<Arc<docs::Library>, String>>,
    cards: Vec<docs::Card>,
    services: Mutex<Vec<(Service, bool)>>, // bool: also saved in the vault
    unlocked: AtomicBool,
    vault_lock: Mutex<()>,
    quit: mpsc::Sender<()>,
    widgets: widgets::Library,
    frame: Option<u16>, // port of the frame that widgets run in
}

const DOCUMENTS: &str = include_str!("../prompts/documents.txt");
/// An earlier answer is sent again only up to this length. The same cut every time, so that the engine can reuse what it has read.
const OLD_ANSWER: usize = 3000;

impl App {
    fn vault_path(&self) -> PathBuf { self.root.join("my-files").join("vault.age") }

    fn status(&self) -> Value {
        let lib = self.library.lock().unwrap();
        json!({
            "engine": engine::status(&self.engine),
            "library": match &*lib { Ok(l) => json!({"url": l.url()}), Err(e) => json!({"message": e}) },
            "frame": self.frame,
            "maps": self.has_maps(),
            "guides": self.root.join("docs/html/survival/index.html").is_file(),
            "vault": {"exists": self.vault_path().exists(), "unlocked": self.unlocked.load(Ordering::SeqCst)},
            "services": self.services.lock().unwrap().iter().map(|(s, saved)| json!({"name": s.name, "base": s.base, "model": s.model, "saved": saved, "clear_text": s.lan_http})).collect::<Vec<_>>(),
        })
    }

    fn handle(self: &Arc<Self>, mut r: http::Request) {
        let page = match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/") => Some(("text/html; charset=utf-8", include_str!("../ui/index.html"))),
            ("GET", "/app.js") => Some(("text/javascript; charset=utf-8", include_str!("../ui/app.js"))),
            ("GET", "/widgets.js") => Some(("text/javascript; charset=utf-8", include_str!("../ui/widgets.js"))),
            ("GET", "/places.js") => Some(("text/javascript; charset=utf-8", include_str!("../ui/places.js"))),
            ("GET", "/app.css") => Some(("text/css; charset=utf-8", include_str!("../ui/app.css"))),
            ("GET", "/map.html") => Some(("text/html; charset=utf-8", include_str!("../ui/map.html"))),
            ("GET", "/map.js") => Some(("text/javascript; charset=utf-8", include_str!("../ui/map.js"))),
            ("GET", "/map.css") => Some(("text/css; charset=utf-8", include_str!("../ui/map.css"))),
            ("GET", "/base.css") => Some(("text/css; charset=utf-8", include_str!("../ui/base.css"))),
            ("GET", "/theme.js") => Some(("text/javascript; charset=utf-8", include_str!("../ui/theme.js"))),
            ("GET", "/icon.svg") => Some(("image/svg+xml", include_str!("../ui/icon.svg"))),
            _ => None,
        };
        if let Some((kind, text)) = page { return r.reply(200, kind, text.replacen("<!--icons-->", include_str!("../ui/icons.html"), 1).as_bytes()) }
        if r.method == "GET" {
            match r.path.as_str() { "/sans.woff2" => return r.reply(200, "font/woff2", include_bytes!("../ui/sans.woff2")), "/mono.woff2" => return r.reply(200, "font/woff2", include_bytes!("../ui/mono.woff2")), _ => {} }
            // Three folders of the stick can be read: the pages, the maps and the map viewer.
            let found = [("/pages/", "docs/html"), ("/maps/", "docs/maps"), ("/lib/", "apps/shared/map")].iter().find_map(|(at, dir)| Some((self.root.join(dir), http::inside(r.path.strip_prefix(at)?)?)));
            if let Some((dir, rest)) = found {
                let (p, kind) = (dir.join(rest), http::kind_of(&r.path));
                // A map label in a script without letters on the stick: an empty set of letters, not an error that hides every label nearby.
                if r.path.ends_with(".pbf") && !p.exists() { return r.reply(200, kind, b"") }
                return r.file(&p, kind)
            }
        }
        if r.method == "GET" && r.path == "/api/status" { let s = self.status(); return r.json(200, &s) }
        if r.method == "GET" && r.path == "/api/widgets" { let l = self.widgets.list(); return r.json(200, &l) }
        if r.method != "POST" { return r.reply(404, "text/plain", b"Not found") }
        let Ok(mut v) = serde_json::from_slice::<Value>(&r.body) else { return r.reply(400, "text/plain", b"Not valid JSON") };
        let path = r.path.clone();
        if path == "/api/chat" {
            if let Ok(mut out) = r.events() {
                if let Err(e) = self.chat(&v, &mut out) { let _ = http::send_event(&mut out, &json!({"error": e})); }
                let _ = http::send_event(&mut out, &json!({"end": true}));
                let _ = out.shutdown(std::net::Shutdown::Both);
            }
            return
        }
        let result = match path.as_str() {
            "/api/model" => self.pick_model(&v),
            "/api/service" => self.add_service(&v),
            "/api/service/delete" => self.delete_service(&v),
            "/api/vault/unlock" => self.unlock(&v),
            "/api/vault/lock" => { self.services.lock().unwrap().retain(|(_, saved)| !saved); self.unlocked.store(false, Ordering::SeqCst); Ok(()) }
            "/api/widget/open" | "/api/widget/save" | "/api/widget/delete" => {
                let id = v["id"].as_str();
                let a = match path.as_str() {
                    "/api/widget/open" => self.widgets.open(id.unwrap_or("")),
                    "/api/widget/save" => self.widgets.save(id, v["title"].as_str().unwrap_or(""), v["code"].as_str()),
                    _ => self.widgets.delete(id.unwrap_or("")).map(|()| json!({})),
                };
                return match a { Ok(a) => r.json(200, &a), Err(e) => r.json(400, &json!({"error": e})) }
            }
            "/api/quit" => { r.json(200, &json!({"ok": true})); let _ = self.quit.send(()); return }
            _ => return r.reply(404, "text/plain", b"Not found"),
        };
        wipe(&mut v);
        match result { Ok(()) => { let s = self.status(); r.json(200, &s) } Err(e) => r.json(400, &json!({"error": e})) }
    }

    fn pick_model(self: &Arc<Self>, v: &Value) -> Result<(), String> {
        let Some(file) = v["file"].as_str() else { self.engine.stop(); return Ok(()) };
        if !self.engine.models().iter().any(|m| m.file == file) { return Err("This model file is not on the stick.".into()) }
        let (app, file, cpu) = (self.clone(), file.to_string(), v["cpu"].as_bool().unwrap_or(false));
        std::thread::spawn(move || app.engine.load(&file, cpu));
        std::thread::sleep(std::time::Duration::from_millis(50));
        Ok(())
    }

    fn unlock(&self, v: &Value) -> Result<(), String> {
        let _g = self.vault_lock.lock().unwrap();
        let found = vault::open(&self.vault_path(), v["pass"].as_str().unwrap_or(""))?;
        self.show_saved(found);
        Ok(())
    }

    /// Change the vault. The passphrase is asked each time and never kept.
    fn edit_vault(&self, pass: &str, f: impl FnOnce(&mut Vec<Service>)) -> Result<(), String> {
        let _g = self.vault_lock.lock().unwrap();
        let p = self.vault_path();
        let mut all = if p.exists() { vault::open(&p, pass)? } else { vec![] };
        f(&mut all);
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        vault::save(&p, pass, &all)?;
        self.show_saved(all);
        Ok(())
    }

    fn show_saved(&self, found: Vec<Service>) {
        let mut s = self.services.lock().unwrap();
        s.retain(|(x, saved)| !saved && !found.iter().any(|f| f.name == x.name));
        s.extend(found.into_iter().map(|f| (f, true)));
        self.unlocked.store(true, Ordering::SeqCst);
    }

    fn add_service(&self, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        let lan_ok = v["lan_ok"].as_bool().unwrap_or(false);
        let base = llm::check_base(&t("base"), lan_ok)?;
        let clear = base.starts_with("http://") && llm::check_base(&base, false).is_err();
        let s = Service { name: t("name"), model: t("model"), key: t("key"), base, lan_http: clear };
        if s.name.is_empty() || s.name.chars().count() > 40 { return Err("Give the service a short name.".into()) }
        if s.model.is_empty() { return Err("Enter the model name the service expects.".into()) }
        if s.key.chars().any(|c| !c.is_ascii_graphic()) { return Err("The key contains spaces or unusual characters. Paste it again.".into()) }
        let save = v["save"].as_bool().unwrap_or(false);
        if save {
            return self.edit_vault(v["pass"].as_str().unwrap_or(""), move |all| { all.retain(|x| x.name != s.name); all.push(s) });
        }
        let mut list = self.services.lock().unwrap();
        if list.iter().any(|(x, saved)| *saved && x.name == s.name) { return Err("A saved service has this name. Pick another one.".into()) }
        list.retain(|(x, _)| x.name != s.name);
        list.push((s, false));
        Ok(())
    }

    fn delete_service(&self, v: &Value) -> Result<(), String> {
        let name = v["name"].as_str().unwrap_or("").to_string();
        let saved = self.services.lock().unwrap().iter().any(|(s, saved)| s.name == name && *saved);
        if saved { let n = name.clone(); self.edit_vault(v["pass"].as_str().unwrap_or(""), move |all| all.retain(|x| x.name != n))?; }
        self.services.lock().unwrap().retain(|(s, _)| s.name != name);
        Ok(())
    }

    /// One message from the person. First the model either answers or names an action; then the action is carried out.
    /// Its longer notes, document text and widget code are put in front of the model only for that second step and are never sent again.
    fn chat(&self, v: &Value, out: &mut std::net::TcpStream) -> Result<(), String> {
        let service = match v["service"].as_str() { // absent means local; we never change it ourselves
            None => None,
            Some(n) => Some(self.services.lock().unwrap().iter().find(|(s, _)| s.name == n).map(|(s, _)| s.clone()).ok_or("This service is not set up, or the vault is locked.")?),
        };
        let base = match &service { Some(s) => s.base.clone(), None => self.local_base()? };
        let state = self.engine.state();
        let mut talk = Talk { app: self, out, base, thinker: service.is_none() && state.model.to_lowercase().contains("inkling"), slow: service.is_none() && state.tokens_per_second < 20.0, service, restarted: false, temperature: 0.3 };
        let mut past: Vec<(&str, String)> = v["messages"].as_array().ok_or("No messages.")?.iter().filter_map(|m| {
            let role = m["role"].as_str().filter(|r| ["user", "assistant"].contains(r))?;
            Some((role, m["content"].as_str().map(|t| if role == "user" { t.to_string() } else { clip(t, OLD_ANSWER) })?))
        }).collect();
        let question = past.pop().filter(|m| m.0 == "user").ok_or("The last message must be a question.")?.1;
        // Keep the newest messages within the model's working memory (8k tokens locally, with room for the second step).
        let limit = if talk.service.is_none() { 12_000 } else { 200_000 };
        if question.len() > limit { return Err("This message is too long for the model.".into()) }
        let (mut room, mut keep) = (limit - question.len(), vec![]);
        for m in past.into_iter().rev() {
            if m.1.len() > room { talk.say(json!({"note": "Older messages were left out: the conversation is long."})); break }
            room -= m.1.len();
            keep.push(m);
        }
        keep.reverse();
        while keep.first().is_some_and(|m| m.0 == "assistant") { keep.remove(0); }

        let old = v["widget"]["code"].as_str().filter(|c| !c.is_empty());
        let lib = self.library.lock().unwrap().clone();
        let docs = v["docs"].as_bool().unwrap_or(true);
        let has = actions::Has { library: docs && lib.is_ok(), cards: !self.cards.is_empty(), maps: self.has_maps(), widget: old.is_some() };
        let mut list: Vec<Value> = std::iter::once(json!({"role": "system", "content": actions::system(has, talk.large())}))
            .chain(keep.iter().map(|(r, c)| json!({"role": r, "content": c}))).chain([json!({"role": "user", "content": question})]).collect();

        // In the second step a large model would still follow "reply with only one line". The small one does not, and reads faster when the beginning stays the same.
        let first = |l: &mut Vec<Value>, t: &Talk| if t.large() { l[0] = json!({"role": "system", "content": actions::plain()}) };
        // The page asks for a repair when a new widget reports an error. That needs no history and no decision.
        if let Some(e) = v["fix"].as_str() {
            let title = widgets::title(v["widget"]["title"].as_str().unwrap_or(""));
            talk.temperature = 0.7; // at the usual one, a small model writes the same mistake again
            list = vec![list.remove(0), list.pop().unwrap(), json!({"role": "assistant", "content": format!("WIDGET {title}")})];
            first(&mut list, &talk);
            return self.make_widget(&mut talk, list, title, old, Some(&clip(e, 300)))
        }

        // The emergency cards are always used when one fits, whatever the model decides: a small model must not answer these from memory.
        let card = docs::card_for(&self.cards, &question);
        talk.wait_note();
        let (mut reader, mut picked, mut said) = (actions::Reader::new(has), None, String::new());
        let mut step = |t: &mut Talk, s: Step| match s {
            Step::Wait => true,
            Step::Say(_) if card.is_some() => { picked = Some(("SEARCH", String::new())); false }
            Step::Say(x) => { said.push_str(&x); x.is_empty() || t.say(json!({"text": x})) }
            Step::Do(w, a) => { picked = Some((w, a)); false }
        };
        let whole = talk.ask(&list, 2000, &mut |t, p| { let s = reader.feed(p); step(t, s) })?;
        if whole { let s = reader.end(); step(&mut talk, s); }
        let Some((word, about)) = picked else {
            // Large models sometimes write a whole page as their answer instead of naming the action. Then it is a widget all the same.
            if let Some((title, code)) = actions::page(&said) { talk.say(json!({"widget": {"title": title, "code": code, "whole": true}, "keep": format!("WIDGET {title}")})); }
            return Ok(())
        };
        first(&mut list, &talk);
        self.act(&mut talk, word, about, list, &question, card, lib.ok().filter(|_| docs), old)
    }

    /// Carry out what the model decided. `keep` is what the page sends as this answer from now on, instead of code or card text.
    #[allow(clippy::too_many_arguments)]
    fn act(&self, talk: &mut Talk, word: &'static str, about: String, mut list: Vec<Value>, question: &str, card: Option<docs::Source>, lib: Option<Arc<docs::Library>>, old: Option<&str>) -> Result<(), String> {
        let line = format!("{word} {about}").trim().to_string();
        list.push(json!({"role": "assistant", "content": line}));
        match word {
            "MAP" => { talk.say(json!({"map": about, "keep": line})); Ok(()) }
            "WIDGET" | "CHANGE" => {
                let title = if word == "WIDGET" || old.is_none() { widgets::title(&about) } else { String::new() }; // a changed widget keeps its name
                self.make_widget(talk, list, title, old.filter(|_| word == "CHANGE"), None)
            }
            _ => {
                let named = if word == "CARD" { card.clone().or_else(|| docs::card_named(&self.cards, &about)) } else { None };
                let mut found: Vec<docs::Source> = vec![];
                if let Some(c) = &named {
                    talk.say(json!({"card": {"title": c.title, "url": c.url, "text": c.text}, "keep": line}));
                    if question.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|q| ["show", "open", "card", "see"].contains(&q)) { return Ok(()) }
                    found.push(c.clone());
                } else if let Some(lib) = &lib {
                    talk.say(json!({"status": "Searching the documents…"}));
                    let phrases: Vec<String> = about.split([',', ';', '|']).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).take(2).collect();
                    found = lib.find(question, &phrases, if talk.slow { 2400 } else { 6000 }, card);
                    talk.say(json!({"sources": found, "phrases": phrases}));
                } else if let Some(c) = card { found.push(c); talk.say(json!({"sources": found})); }
                let text = if found.is_empty() {
                    talk.say(json!({"note": "Nothing useful was found in the documents. This answer is from the model alone."}));
                    "Nothing was found. Answer my question from general knowledge, in plain words, no command line.".to_string()
                } else { found.iter().enumerate().map(|(i, s)| format!("[{}] {} ({})\n{}\n\n", i + 1, s.title, s.book, s.text)).collect::<String>() + DOCUMENTS.trim_end() };
                list.push(json!({"role": "user", "content": text}));
                talk.wait_note();
                // Document text is in front of the model now, so nothing it writes from here on can start an action: it is only shown.
                let mut all = line + "\n";
                talk.ask(&list, 2000, &mut |t, p| { all.push_str(p); t.say(json!({"text": p})) })?;
                talk.say(json!({"keep": all}));
                Ok(())
            }
        }
    }

    /// Have the model write a widget, or change or repair one, and hand the code to the page.
    fn make_widget(&self, talk: &mut Talk, mut list: Vec<Value>, title: String, old: Option<&str>, error: Option<&str>) -> Result<(), String> {
        if old.is_some_and(|c| c.len() > 12_000) && talk.service.is_none() { return Err("This widget is too long for the model to change.".into()) }
        let mut ask = String::new();
        if let Some(c) = old { ask = format!("The widget now:\n```html\n{c}\n```\n"); }
        if let Some(e) = error { ask += &format!("It fails with: {e}\n"); }
        ask += &actions::widget_notes(&format!("{} {title}", list[list.len() - 2]["content"].as_str().unwrap_or("")));
        if old.is_some() { ask += if error.is_some() { "\nWrite the whole corrected widget." } else { "\nWrite the whole changed widget. Keep what I did not ask to change." }; }
        list.push(json!({"role": "user", "content": ask}));
        talk.wait_note();
        let keep = list[list.len() - 2]["content"].clone();
        for again in [false, true] {
            let (mut reply, mut lines) = (String::new(), 0);
            let over = talk.ask(&list, 3000, &mut |t, p| {
                reply.push_str(p);
                let n = reply.matches('\n').count();
                if n == lines { return reply.len() < widgets::MAX_CODE }
                lines = n;
                t.say(json!({"status": format!("Writing the widget: {n} lines")})) && reply.len() < widgets::MAX_CODE
            })?;
            if let Some((code, whole)) = actions::html(&reply) { talk.say(json!({"widget": {"title": title, "code": code, "whole": whole}, "keep": keep})); return Ok(()) }
            if again || !over { talk.say(json!({"text": reply, "keep": keep})); return Ok(()) }
            // A model may only repeat its first line.
            list.push(json!({"role": "assistant", "content": reply}));
            list.push(json!({"role": "user", "content": "That is not the widget. Write its ```html block now."}));
        }
        Ok(())
    }

    fn has_maps(&self) -> bool { self.root.join("docs/maps/maps.json").is_file() && self.root.join("apps/shared/map").is_dir() }

    /// The local engine; after a crash, start it again without the graphics card.
    fn local_base(&self) -> Result<String, String> {
        match self.engine.base() {
            Err(e) if e == "CRASHED" => {
                let name = self.engine.state().model;
                let file = self.engine.models().into_iter().find(|m| m.name == name).map(|m| m.file).ok_or("The local model stopped.")?;
                self.engine.load(&file, true);
                self.engine.base()
            }
            r => r,
        }
    }
}

/// One exchange with a model, local or remote.
struct Talk<'a> { app: &'a App, out: &'a mut std::net::TcpStream, base: String, service: Option<Service>, thinker: bool, slow: bool, restarted: bool, temperature: f64 }

impl Talk<'_> {
    fn large(&self) -> bool { self.thinker || self.service.is_some() }
    /// Send an event to the page. False when the page went away.
    fn say(&mut self, v: Value) -> bool { http::send_event(self.out, &v).is_ok() }
    fn wait_note(&mut self) { let s = if self.slow { "Reading. Without a graphics card this can take a minute…" } else { "Thinking…" }; self.say(json!({"status": s})); }

    /// Ask the model. `each` gets the text as it comes and returns false to stop. True when the reply came to its end.
    fn ask(&mut self, list: &[Value], most: u32, each: &mut dyn FnMut(&mut Self, &str) -> bool) -> Result<bool, String> {
        loop {
            let mut body = json!({"model": self.service.as_ref().map_or("local", |s| s.model.as_str()), "messages": list});
            if self.service.is_none() { body["max_tokens"] = json!(if self.thinker { most + 3000 } else { most }); body["temperature"] = json!(self.temperature); }
            // The large model always thinks, by itself for hundreds of words. This little is enough, also to pick the right action (MEASUREMENTS.md).
            if self.thinker { body["chat_template_kwargs"] = json!({"reasoning_effort": "minimal"}); }
            let (base, service) = (self.base.clone(), self.service.clone());
            let (mut any, mut whole) = (false, true);
            let r = llm::chat(&base, service.as_ref(), body, &mut |p| {
                let go = match p {
                    llm::Piece::Text(t) => { any = true; each(self, &t) }
                    llm::Piece::Thinking(t) => self.say(json!({"thinking": t})),
                    llm::Piece::Speed(s) => self.say(json!({"speed": s})),
                };
                whole &= go;
                go
            });
            if r.is_ok() && !any && whole { self.say(json!({"note": "The model stopped without an answer. Try a shorter or simpler question."})); }
            if r.is_err() && service.is_none() && !any && !self.restarted && self.app.engine.base().is_err_and(|e| e == "CRASHED") {
                self.restarted = true;
                self.say(json!({"status": "The local model stopped. Starting it again on the processor…"}));
                self.base = self.app.local_base()?;
                continue
            }
            if r.is_err() && service.is_none() && self.app.engine.base().is_err() { return Err("The local model stopped while answering. Ask again to restart it on the processor.".into()) }
            return r.map(|()| whole)
        }
    }
}

fn clip(s: &str, n: usize) -> String { s.chars().take(n).collect() }

/// Clear keys and passphrases from a parsed request.
fn wipe(v: &mut Value) {
    use zeroize::Zeroize;
    for k in ["key", "pass"] { if let Some(Value::String(s)) = v.get_mut(k) { s.zeroize() } }
}

fn find_root(exe: &Path) -> Option<PathBuf> { exe.ancestors().skip(1).take(5).find(|d| d.join("docs").is_dir() && d.join("models").is_dir()).map(Path::to_path_buf) }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    if flag("--version") { return println!("DDayOS host {}", env!("CARGO_PKG_VERSION")) }
    let exe = std::env::current_exe().unwrap_or_default();
    let root = args.iter().position(|a| a == "--root").and_then(|i| args.get(i + 1)).map(PathBuf::from).or_else(|| find_root(&exe));
    let Some(root) = root.and_then(|r| std::path::absolute(r).ok()).filter(|r| r.is_dir()) else { eprintln!("  The DDayOS folder was not found."); std::process::exit(1) };
    if flag("--check") {
        println!("  Checking every file in {}. This reads the whole stick.", root.display());
        match check::check(&root, |d, t| println!("  {} of {} GiB", d >> 30, t >> 30)) {
            Err(e) => { println!("  {e}"); std::process::exit(2) }
            Ok(r) if r.bad.is_empty() => return println!("  All {} files are intact.", r.good),
            Ok(r) => { println!("  {} files are intact, {} are not:", r.good, r.bad.len()); for b in &r.bad { println!("    {b}"); } println!("  Copy DDayOS onto the stick again."); std::process::exit(3) }
        }
    }
    let bin = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    sweep_old_sessions();
    let tmp = std::env::temp_dir().join(format!("ddayos-{}", &engine::secret()[..8]));
    if let Err(e) = make_private_dir(&tmp) { eprintln!("  Could not make a temporary folder: {e}"); std::process::exit(1) }

    // Held while we run, so that a later start can tell our folder from one left behind.
    let lock = std::fs::File::create(tmp.join("lock"));
    if let Ok(l) = &lock { let _ = l.lock(); }

    let listener = match http::bind(8789) { Ok(l) => l, Err(e) => { eprintln!("  Could not start: {e}"); std::process::exit(1) } };
    let port = listener.local_addr().unwrap().port();
    let frame = widgets::serve_frame(port).ok();
    http::allow_frame(frame);
    // Saved widgets: on a running PC in my-files. The booted system names its encrypted saved area, or "none" when nothing is saved.
    let store = match args.iter().find_map(|a| a.strip_prefix("--widgets=")) { Some("none") => None, Some(d) => Some(PathBuf::from(d)), None => Some(root.join("my-files").join("widgets")) };

    let (quit, wait) = mpsc::channel();
    let app = Arc::new(App {
        engine: engine::Engine::new(&root, &bin, tmp.join("chat.log")), library: Mutex::new(Err("The document library is starting. From a slow stick this can take minutes.".into())),
        services: Mutex::new(vec![]), unlocked: AtomicBool::new(false), vault_lock: Mutex::new(()), quit: quit.clone(), cards: docs::read_cards(&root.join("docs").join("cards")), root: root.clone(), widgets: widgets::Library::new(store), frame,
    });
    let secret = engine::secret();
    let url = format!("http://127.0.0.1:{port}/{secret}/");
    let once = engine::secret();
    { let (app, ticket) = (app.clone(), Arc::new(Mutex::new((!flag("nobrowser")).then(|| once.clone())))); std::thread::spawn(move || http::serve(listener, secret, ticket, Arc::new(move |r| app.handle(r)))); }
    { let (app, root, bin) = (app.clone(), root.clone(), bin.clone()); std::thread::spawn(move || { let l = docs::start(&root, &bin).map(Arc::new); *app.library.lock().unwrap() = l; }); }
    if !flag("docs") {
        let (app, cpu) = (app.clone(), flag("cpu"));
        std::thread::spawn(move || {
            let _ = app.engine.detect();
            match app.engine.best() {
                Some(m) => app.engine.load(&m, cpu),
                None => app.engine.explain(if app.engine.models().is_empty() { "There is no model on this stick." } else { "This PC has too little memory for the chat. You can still try a model in Settings." }),
            }
        });
    }
    println!("\n  DDayOS\n\n  Open: {url}\n\n  This address works only on this PC and only until you stop.\n  Keep this window open. Press Enter here, or close it, to stop everything.\n");
    if !flag("nobrowser") { proc::open_browser(&format!("http://127.0.0.1:{port}/{once}")); }
    proc::on_stop_signal(quit.clone());
    std::thread::spawn(move || { let mut s = String::new(); if matches!(std::io::stdin().read_line(&mut s), Ok(n) if n > 0) { let _ = quit.send(()); } });
    let _ = wait.recv();
    println!("  Stopping…");
    app.engine.stop();
    *app.library.lock().unwrap() = Err(String::new());
    app.services.lock().unwrap().clear();
    proc::stop_all();
    drop(lock);
    let _ = std::fs::remove_dir_all(&tmp);
    std::process::exit(0);
}

/// Remove temporary folders of sessions that were killed. A live session holds its lock file.
fn sweep_old_sessions() {
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let ours = name.strip_prefix("ddayos-").is_some_and(|r| r.len() == 8 && r.bytes().all(|b| b.is_ascii_hexdigit()));
        if !ours || !e.file_type().is_ok_and(|t| t.is_dir()) { continue }
        let Ok(l) = std::fs::File::open(e.path().join("lock")) else { continue };
        if l.try_lock().is_ok() { drop(l); let _ = std::fs::remove_dir_all(e.path()); }
    }
}

fn make_private_dir(p: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    { use std::os::unix::fs::DirBuilderExt; return std::fs::DirBuilder::new().mode(0o700).create(p) }
    #[cfg(not(unix))]
    std::fs::create_dir(p)
}
