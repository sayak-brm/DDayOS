//! Local model: which one fits this PC, graphics card or processor, start, check, fall back.
use crate::{llm, proc};
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GIB: f64 = 1073741824.0;
/// Below this the processor is tried too, and the faster one stays.
const FAST_ENOUGH: f64 = 12.0;

#[derive(Clone, Debug, serde::Serialize, PartialEq)]
pub struct Gpu { pub id: String, pub name: String, pub total_mib: u64, pub free_mib: u64, pub own_memory: bool }

#[derive(Clone, Debug, serde::Serialize)]
pub struct Model { pub file: String, pub name: String, pub gib: f64, pub need_gib: f64, pub fits: bool, pub note: String }

#[derive(Clone, Default, Debug, serde::Serialize)]
pub struct State { pub phase: String, pub model: String, pub device: String, pub tokens_per_second: f64, pub message: String }

pub struct Engine { bin: PathBuf, dir: PathBuf, log: PathBuf, inner: Mutex<Inner>, state: Mutex<State>, pub gpus: Mutex<Option<Vec<Gpu>>>, loading: Mutex<()>, wanted: std::sync::atomic::AtomicU64 }
struct Inner { tool: Option<proc::Tool>, base: String }

/// Graphics cards from `llama-server --list-devices`.
pub fn parse_devices(t: &str) -> Vec<Gpu> {
    t.lines().filter_map(|l| {
        let (id, rest) = l.strip_prefix("  ")?.split_once(": ")?;
        if id.contains(' ') || id.starts_with("CPU") || id.starts_with("BLAS") { return None }
        let (name, mem) = rest.rsplit_once(" (")?;
        let mut n = mem.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u64>().ok());
        let (total_mib, free_mib) = (n.next()?, n.next().unwrap_or(0));
        let u = name.to_lowercase();
        if u.contains("llvmpipe") || u.contains("swiftshader") || u.contains("basic render") { return None } // software, not a card
        // Shared graphics memory is normal memory. Count it separately only for cards known to have their own.
        let own_memory = ["geforce", "rtx", "gtx", "quadro", "tesla", "radeon rx", "radeon pro w", "arc(tm) a", "arc(tm) b", "arc a", "arc b"].iter().any(|k| u.contains(k));
        Some(Gpu { id: id.into(), name: name.into(), total_mib, free_mib, own_memory })
    }).collect()
}

/// Memory rule from the measurements: file size + 1.4 GiB, and 3 GiB left for the system and a browser.
pub fn judge(file: &str, bytes: u64, total_ram: u64, gpus: &[Gpu]) -> Model {
    let gib = bytes as f64 / GIB;
    let need = gib + 1.4;
    let ram = total_ram as f64 / GIB;
    let vram = gpus.iter().filter(|g| g.own_memory).map(|g| g.free_mib as f64 / 1024.0).fold(0.0, f64::max);
    let in_card = vram >= need + 0.5 && ram >= 7.0;
    let fits = in_card || need + 3.0 <= ram + 0.3; // PCs report a little less than their nominal size
    let note = if in_card { "Fits on the graphics card".into() } else if fits { "Fits in memory".into() } else { format!("Needs a PC with about {:.0} GB of memory", (need + 3.0).ceil()) };
    Model { file: file.into(), name: nice_name(file), gib, need_gib: need, fits, note }
}

fn nice_name(f: &str) -> String {
    let s = f.trim_end_matches(".gguf");
    ["-UD-", "-Q", "-IQ", "-BF", "-F16"].iter().filter_map(|m| s.find(m)).min().map_or(s, |i| &s[..i]).to_string()
}

pub fn secret() -> String { let mut b = [0u8; 16]; getrandom::fill(&mut b).expect("random numbers"); b.iter().map(|x| format!("{x:02x}")).collect() }

impl Engine {
    pub fn new(root: &Path, bin: &Path, log: PathBuf) -> Arc<Engine> {
        Arc::new(Engine { bin: bin.into(), dir: root.join("models"), log, inner: Mutex::new(Inner { tool: None, base: String::new() }),
            state: Mutex::new(State { phase: "off".into(), ..Default::default() }), gpus: Mutex::new(None), loading: Mutex::new(()), wanted: 0.into() })
    }
    fn exe(&self) -> PathBuf { self.bin.join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" }) }
    pub fn state(&self) -> State { self.state.lock().unwrap().clone() }
    pub fn explain(&self, why: &str) { self.set(|s| { s.phase = "off".into(); s.message = why.into() }) }
    fn set(&self, f: impl FnOnce(&mut State)) { f(&mut self.state.lock().unwrap()) }

    /// Look for cards in a separate process: a graphics driver may crash or hang. 10 s, then processor only.
    pub fn detect(&self) -> Result<Vec<Gpu>, String> {
        if let Some(g) = &*self.gpus.lock().unwrap() { return Ok(g.clone()) }
        let mut c = proc::command(&self.exe());
        c.arg("--list-devices").current_dir(&self.bin).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut t = proc::Tool::start(c).map_err(|e| blocked(&e))?;
        let mut pipe = t.child().stdout.take().unwrap();
        let reader = std::thread::spawn(move || { let mut s = Vec::new(); let _ = (&mut pipe).take(1 << 16).read_to_end(&mut s); String::from_utf8_lossy(&s).into_owned() });
        let ok = t.wait(Duration::from_secs(10)).is_some_and(|s| s.success());
        let text = reader.join().unwrap_or_default();
        let g = if ok { parse_devices(&text) } else { vec![] };
        *self.gpus.lock().unwrap() = Some(g.clone());
        Ok(g)
    }

    pub fn models(&self) -> Vec<Model> {
        let (total, _) = proc::memory();
        let gpus = self.gpus.lock().unwrap().clone().unwrap_or_default();
        let mut v: Vec<Model> = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter_map(|e| {
            let n = e.file_name().into_string().ok()?;
            (n.ends_with(".gguf") && !n.starts_with("._") && !n.starts_with("mmproj")).then(|| judge(&n, e.metadata().map(|m| m.len()).unwrap_or(0), total, &gpus))
        }).collect();
        v.sort_by(|a, b| a.gib.total_cmp(&b.gib));
        v
    }
    pub fn best(&self) -> Option<String> { self.models().into_iter().rfind(|m| m.fits).map(|m| m.file) }

    pub fn stop(&self) {
        self.wanted.fetch_add(1, SeqCst);
        self.inner.lock().unwrap().tool = None;
        self.set(|s| *s = State { phase: "off".into(), ..Default::default() });
    }

    /// Base address of a working engine. "CRASHED" means it was running and died: load it again.
    pub fn base(&self) -> Result<String, String> {
        let mut i = self.inner.lock().unwrap();
        let alive = i.tool.as_mut().is_some_and(|t| t.running());
        let s = self.state();
        match s.phase.as_str() {
            "ready" if alive => Ok(i.base.clone()),
            "ready" => { self.set(|s| { s.phase = "crashed".into(); s.message = "The local model stopped unexpectedly. Ask again to start it on the processor.".into() }); Err("CRASHED".into()) }
            "crashed" => Err("CRASHED".into()),
            _ => Err(if s.message.is_empty() { "No local model is running.".into() } else { s.message }),
        }
    }

    fn current(&self, ticket: u64) -> bool { self.wanted.load(SeqCst) == ticket }
    /// Change the shown state, unless a newer load or stop has taken over. They raise `wanted` before touching the state.
    fn set_for(&self, ticket: u64, f: impl FnOnce(&mut State)) { let mut s = self.state.lock().unwrap(); if self.current(ticket) { f(&mut s) } }
    fn fail(&self, ticket: u64, why: String) { self.set_for(ticket, |s| { s.phase = "failed".into(); s.message = why }) }

    /// Load a model. Returns when it is ready or has failed. A newer request cancels an older one.
    pub fn load(&self, file: &str, cpu_only: bool) {
        let ticket = self.wanted.fetch_add(1, SeqCst) + 1;
        self.inner.lock().unwrap().tool = None;
        let _one = self.loading.lock().unwrap();
        if !self.current(ticket) { return }
        let Some(m) = self.models().into_iter().find(|m| m.file == file) else { return self.fail(ticket, "This model file is not on the stick.".into()) };
        self.set_for(ticket, |s| *s = State { phase: "loading".into(), model: m.name.clone(), message: "Looking for a graphics card…".into(), ..Default::default() });
        let gpus = match self.detect() { Ok(g) => g, Err(e) => return self.fail(ticket, e) };
        let card = (!cpu_only).then(|| gpus.iter().max_by_key(|g| (g.own_memory, g.free_mib))).flatten();
        let mut why = String::new();
        let mut attempt = |gpu: bool| -> Option<f64> {
            if !self.current(ticket) { return None }
            let label = if gpu { card.map(|g| g.name.clone()).unwrap_or_default() } else { "Processor".into() };
            self.set_for(ticket, |s| { s.device = label.clone(); s.message = format!("Loading {} on: {label}. From a USB stick this can take a few minutes.", m.name) });
            match self.launch(&m, gpu, ticket) {
                Ok(base) => self.speed(&base).filter(|s| *s > 0.0),
                Err(e) => { why = e; None }
            }
        };
        let speed = if card.is_none() { attempt(false) } else {
            let on_card = attempt(true);
            if on_card.is_some_and(|s| s >= FAST_ENOUGH) { on_card } else {
                let on_cpu = attempt(false);
                // Keep the faster one. If the card won but will not start again, the processor still works.
                if on_card.is_some() && on_card > on_cpu { attempt(true).or_else(|| attempt(false)) } else { on_cpu }
            }
        };
        let i = self.inner.lock().unwrap(); // stop() and newer loads clear the engine under this lock
        match speed {
            Some(v) if i.tool.is_some() => self.set_for(ticket, |s| { s.phase = "ready".into(); s.tokens_per_second = v; s.message = String::new() }),
            _ => { drop(i); if self.current(ticket) { self.inner.lock().unwrap().tool = None; } self.fail(ticket, if why.is_empty() { "The model did not answer.".into() } else { why }) }
        }
    }

    /// Start the engine and wait until it answers. It is stored at once, so that stop() can end it while it loads.
    fn launch(&self, m: &Model, gpu: bool, ticket: u64) -> Result<String, String> {
        self.inner.lock().unwrap().tool = None;
        let port = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port();
        let key = secret();
        let out = std::fs::File::create(&self.log).map_err(|e| e.to_string())?;
        let mut c = proc::command(&self.exe());
        // The path goes in the environment: other users can read command lines on Linux and macOS.
        c.env("LLAMA_ARG_API_PREFIX", format!("/{key}")).current_dir(&self.bin).arg("-m").arg(self.dir.join(&m.file))
            .args(["--host", "127.0.0.1", "--port", &port.to_string(), "--cors-origins", "localhost", "--no-ui",
                   "--offline", "--no-slots", "-np", "1", "-c", "8192", "--cache-ram", "512", "--load-mode", "none"]);
        if m.name.to_lowercase().contains("inkling") { c.args(["--reasoning-budget", "3000"]); } else { c.args(["--reasoning", "off"]); }
        if !gpu { c.args(["--device", "none"]); }
        c.stdout(out.try_clone().map_err(|e| e.to_string())?).stderr(out);
        let base = format!("http://127.0.0.1:{port}/{key}");
        {
            let mut i = self.inner.lock().unwrap();
            if !self.current(ticket) { return Err("Cancelled.".into()) }
            i.tool = Some(proc::Tool::start(c).map_err(|e| blocked(&e))?);
            i.base = format!("{base}/v1");
        }
        let end = Instant::now() + Duration::from_secs(1200);
        while Instant::now() < end {
            {
                let mut i = self.inner.lock().unwrap();
                if !self.current(ticket) { return Err("Cancelled.".into()) }
                if !i.tool.as_mut().is_some_and(|t| t.running()) { return Err(format!("{} could not be started. {}", m.name, self.reason())) }
            }
            if llm::local_get(&format!("{base}/health"), 1000, Duration::from_secs(2)).is_ok() { return Ok(format!("{base}/v1")) }
            std::thread::sleep(Duration::from_millis(250));
        }
        Err("Loading took too long.".into())
    }

    fn reason(&self) -> String {
        let t = std::fs::read(&self.log).unwrap_or_default();
        let t = String::from_utf8_lossy(&t[t.len().saturating_sub(20000)..]).to_lowercase();
        if ["out of memory", "outofdevicememory", "failed to allocate", "bad_alloc", "unable to allocate"].iter().any(|w| t.contains(w)) { "There was not enough memory. Close other programs or pick a smaller model.".into() }
        else if t.contains("failed to load model") || t.contains("invalid magic") { "The model file may be damaged. Check the stick.".into() }
        else { String::new() }
    }

    fn speed(&self, base: &str) -> Option<f64> {
        let mut v = None;
        let body = json!({"messages": [{"role": "user", "content": "Count from 1 to 20."}], "max_tokens": 24, "temperature": 0});
        llm::chat(base, None, body, &mut |p| { if let llm::Piece::Speed(s) = p { v = Some(s) } true }).ok()?;
        v.filter(|s: &f64| s.is_finite())
    }
}

fn blocked(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "The system did not allow the chat program to start. Windows may block unsigned programs that run from a USB stick. The documents still work. \
            If Windows shows a notification with Unblock, and this is your PC and you trust this stick, choose it and try again. On a company PC, ask the people who manage it.".into(),
        std::io::ErrorKind::NotFound => "There is no chat program for this kind of computer on the stick.".into(),
        _ => format!("The chat program could not start: {e}"),
    }
}

pub fn status(e: &Engine) -> Value {
    let (t, a) = proc::memory();
    json!({"state": e.state(), "models": e.models(), "best": e.best(), "gpus": *e.gpus.lock().unwrap(), "ram_gib": t as f64 / GIB, "free_gib": a as f64 / GIB})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn devices() {
        let g = parse_devices("Available devices:\n  Vulkan0: NVIDIA GeForce RTX 3090 (24539 MiB, 23770 MiB free)\n  Vulkan1: AMD Radeon(TM) Graphics (RADV RENOIR) (8000 MiB, 7000 MiB free)\n  Vulkan2: llvmpipe (LLVM 19) (9000 MiB, 9000 MiB free)\n");
        assert_eq!(g.len(), 2);
        assert!(g[0].own_memory && g[0].free_mib == 23770);
        assert!(!g[1].own_memory && g[1].name == "AMD Radeon(TM) Graphics (RADV RENOIR)");
        assert!(parse_devices("Available devices:\n  (none)\n").is_empty());
    }
    #[test]
    fn model_choice_by_memory() {
        let (small, large) = (2740937888u64, 9138716608u64);
        let gb = |x: f64| (x * GIB) as u64;
        let fits = |ram: f64, g: &[Gpu]| (judge("s", small, gb(ram), g).fits, judge("l", large, gb(ram), g).fits);
        assert_eq!(fits(3.8, &[]), (false, false));
        assert_eq!(fits(5.8, &[]), (false, false));
        assert_eq!(fits(7.7, &[]), (true, false));
        assert_eq!(fits(11.7, &[]), (true, false));
        assert_eq!(fits(15.5, &[]), (true, true));
        let card = |own| [Gpu { id: "V".into(), name: "x".into(), total_mib: 24000, free_mib: 23000, own_memory: own }];
        assert_eq!(fits(7.7, &card(true)), (true, true));
        assert_eq!(fits(7.7, &card(false)), (true, false)); // shared memory must not count twice
    }
    #[test]
    fn names() { assert_eq!(nice_name("Inkling-2-Mini-UD-Q2_K_XL.gguf"), "Inkling-2-Mini"); assert_eq!(nice_name("Qwen3.5-4B-Q4_K_M.gguf"), "Qwen3.5-4B"); }
}
