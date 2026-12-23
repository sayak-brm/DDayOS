//! Compile and run C programs written by the model. Each job runs in its own process, which can only talk over its pipes.
//! The compiler is a sandboxed program too. Machine code made from it is kept in memory and never read from disk.
use crate::proc;
use crate::wasi::{self, Ctx, Fs, Stop};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wasmtime::{Config, Engine, Linker, Module, OptLevel, Store};

const PROGRAM_MEMORY: usize = 256 << 20;
const COMPILER_MEMORY: usize = 1 << 30;
const STACK: &str = "-Wl,-z,stack-size=8388608";
/// Files with longer paths than this are not handed out.
const MAX_PATH: usize = 400;
pub const MAX_SOURCE: usize = 256 * 1024;
/// Largest answers a worker may send back. A program could have taken over its worker.
const MAX_COMPILER: u64 = 600 << 20;
const MAX_PROGRAM: u64 = 72 << 20;
const MAX_REPORT: usize = 13 << 20; // 1 MiB of output, at worst written as \u0000

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct Report { pub ok: bool, pub output: String, pub errors: String, pub exit: i32, pub stopped: String, #[serde(default)] pub files: Vec<(String, usize)> }

#[derive(Clone)]
struct Compiler { code: Arc<Vec<u8>>, tree: Arc<Vec<u8>> }
pub struct Sandbox { compiler: Mutex<Result<Compiler, String>>, jobs: Mutex<()> }

// ---- messages: a count, then length-prefixed parts
fn send(w: &mut impl Write, parts: &[&[u8]]) -> std::io::Result<()> {
    w.write_all(&(parts.len() as u32).to_le_bytes())?;
    for p in parts { w.write_all(&(p.len() as u64).to_le_bytes())?; w.write_all(p)?; }
    w.flush()
}
fn receive(r: &mut impl Read, max: u64) -> std::io::Result<Vec<Vec<u8>>> {
    let bad = || std::io::Error::other("bad message");
    let mut n = [0u8; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n);
    if n > 2000 { return Err(bad()) }
    let (mut left, mut out) = (max, vec![]);
    for _ in 0..n {
        let mut l = [0u8; 8];
        r.read_exact(&mut l)?;
        let l = u64::from_le_bytes(l);
        if l > left { return Err(bad()) }
        left -= l;
        let mut b = Vec::new();
        r.take(l).read_to_end(&mut b)?;
        if b.len() as u64 != l { return Err(bad()) }
        out.push(b);
    }
    Ok(out)
}

/// On Linux with bubblewrap (always so when booted from the stick): a second wall. The worker sees an empty file system,
/// no network, no other programs. Elsewhere the worker is a plain process and WebAssembly is the only wall besides limits.
fn walled(exe: &Path) -> std::process::Command {
    #[cfg(target_os = "linux")]
    {
        static WORKS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let wrap = || {
            let mut c = std::process::Command::new("/usr/bin/bwrap");
            c.args(["--unshare-all", "--die-with-parent", "--new-session", "--cap-drop", "ALL", "--clearenv", "--ro-bind"]).arg(exe).args(["/ddayos", "--chdir", "/", "/ddayos"]);
            c
        };
        if *WORKS.get_or_init(|| wrap().arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output().is_ok_and(|o| o.status.success() && o.stdout.starts_with(b"DDayOS"))) { return wrap() }
    }
    std::process::Command::new(exe)
}


/// Run one job in a fresh process. None: it had to be ended at the time limit.
fn job(parts: &[&[u8]], limit: Duration, memory: usize, reply: u64) -> Result<Option<Vec<Vec<u8>>>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = walled(&exe);
    c.arg("--worker").arg((limit.as_secs() + 5).to_string()).env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    if let Some(r) = std::env::var_os("SystemRoot") { c.env("SystemRoot", r); }
    c.current_dir(if cfg!(windows) { std::env::var_os("SystemRoot").unwrap_or_else(|| ".".into()) } else { "/".into() });
    let mut t = proc::Tool::start_limited(c, memory).map_err(|e| format!("The sandbox could not start: {e}"))?;
    let (mut to, mut from) = (t.child().stdin.take().unwrap(), t.child().stdout.take().unwrap());
    std::thread::scope(|s| {
        s.spawn(move || { let _ = send(&mut to, parts); });
        let (tx, rx) = std::sync::mpsc::channel();
        s.spawn(move || { let _ = tx.send(receive(&mut from, reply)); });
        let r = rx.recv_timeout(limit);
        t.stop(); // ends the pipes, so both helper threads finish
        match r { Ok(Ok(v)) => Ok(Some(v)), Ok(Err(_)) => Err("The sandbox ended unexpectedly. The program may have used too much memory.".into()), Err(_) => Ok(None) }
    })
}

impl Sandbox {
    pub fn new() -> Arc<Sandbox> { Arc::new(Sandbox { compiler: Mutex::new(Err("The compiler is being prepared…".into())), jobs: Mutex::new(()) }) }
    pub fn state(&self) -> String { match &*self.compiler.lock().unwrap() { Ok(_) => String::new(), Err(e) => e.clone() } }

    /// Turn the compiler into machine code once per session. Takes 10 to 30 seconds.
    pub fn prepare(&self, root: &Path) {
        let r = (|| {
            let d = root.join("apps").join("shared").join("clang");
            let read = |n: &str| std::fs::read(d.join(n)).map_err(|_| "The C compiler is not on this stick.".to_string());
            let (core, tree) = (read("llvm.core.wasm")?, read("llvm-resources.tar")?);
            let v = job(&[b"prepare", &core], Duration::from_secs(400), 6 << 30, MAX_COMPILER)?.ok_or("Preparing the C compiler took too long.")?;
            let code = v.into_iter().next().filter(|c| !c.is_empty()).ok_or("The C compiler could not be prepared.")?;
            Ok(Compiler { code: Arc::new(code), tree: Arc::new(tree) })
        })();
        *self.compiler.lock().unwrap() = r;
    }

    /// C11 source to a WebAssembly program. Err holds what to tell the model or the user.
    pub fn compile(&self, source: &str) -> Result<Vec<u8>, String> {
        if source.len() > MAX_SOURCE { return Err("The program is too long.".into()) }
        let c = self.compiler.lock().unwrap().clone()?;
        let _one = self.jobs.lock().unwrap();
        let v = job(&[b"compile", &c.code, &c.tree, source.as_bytes()], Duration::from_secs(20), 3 << 30, MAX_PROGRAM)?.ok_or("Compiling took too long and was stopped.")?;
        let [wasm, errors] = &v[..] else { return Err("The compiler gave no answer.".into()) };
        if wasm.is_empty() { Err(clip(&String::from_utf8_lossy(errors), 8192)) } else { Ok(wasm.clone()) }
    }

    pub fn run(&self, wasm: &[u8], stdin: &[u8], files: &[(String, Vec<u8>)], limit: Duration) -> (Report, Vec<(String, Vec<u8>)>) {
        let _one = self.jobs.lock().unwrap();
        let names = serde_json::to_vec(&files.iter().map(|f| &f.0).collect::<Vec<_>>()).unwrap_or_default();
        let mut parts: Vec<&[u8]> = vec![b"run", wasm, stdin, &names];
        parts.extend(files.iter().map(|f| f.1.as_slice()));
        match job(&parts, limit, 1200 << 20, MAX_PROGRAM + MAX_REPORT as u64) {
            Err(e) => (Report { stopped: e, ..Default::default() }, vec![]),
            Ok(None) => (Report { stopped: format!("Stopped after {} seconds. It may be in an endless loop, or need a longer time limit.", limit.as_secs()), ..Default::default() }, vec![]),
            Ok(Some(v)) => {
                let mut it = v.into_iter();
                let r: Report = it.next().filter(|b| b.len() <= MAX_REPORT).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Report { stopped: "The sandbox gave no answer.".into(), ..Default::default() });
                if r.files.len() > wasi::MAX_NODES || r.files.iter().any(|f| f.0.len() > MAX_PATH) { return (Report { stopped: "The sandbox gave a wrong answer.".into(), ..Default::default() }, vec![]) }
                let files = r.files.iter().map(|f| f.0.clone()).zip(it).collect();
                (r, files)
            }
        }
    }
}

pub fn clip(s: &str, n: usize) -> String { if s.len() <= n { s.into() } else { let mut e = n; while !s.is_char_boundary(e) { e -= 1 } format!("{}\n… (cut off)", &s[..e]) } }

// ---- worker side: no file is opened below this line
fn engine() -> wasmtime::Result<Engine> {
    let mut c = Config::new();
    c.cranelift_opt_level(OptLevel::Speed).wasm_simd(true).wasm_memory64(false).wasm_multi_memory(false).max_wasm_stack(1 << 20)
        .memory_init_cow(false); // would need an in-memory file on Linux, which the no-files limit forbids
    Engine::new(&c)
}

fn execute(e: &Engine, m: &Module, ctx: Ctx) -> (Ctx, i32, String) {
    let go = || -> wasmtime::Result<(Store<Ctx>, wasmtime::Result<()>)> {
        let mut l = Linker::new(e);
        wasi::link(&mut l)?;
        let mut s = Store::new(e, ctx);
        s.limiter(|c| &mut c.limits);
        let i = l.instantiate(&mut s, m)?;
        let f = i.get_typed_func::<(), ()>(&mut s, "_start")?;
        let r = f.call(&mut s, ());
        Ok((s, r))
    };
    match go() {
        Err(e) => (Ctx::new(Fs::new(0), &[], &[], vec![], 0), -1, format!("The program could not start: {}", clip(&format!("{e:#}"), 500))),
        Ok((s, r)) => {
            let (code, why) = match r {
                Ok(()) => (0, String::new()),
                Err(e) => match (e.downcast_ref::<Stop>(), e.downcast_ref::<wasmtime::Trap>()) {
                    (Some(Stop::Exit(c)), _) => (*c, String::new()),
                    (Some(Stop::TooMuchOutput), _) => (-1, "Stopped: it wrote more than 1 MiB of output.".into()),
                    (_, Some(t)) => (-1, format!("The program crashed: {}", explain(*t))),
                    _ => (-1, "The program crashed.".into()),
                },
            };
            (s.into_data(), code, why)
        }
    }
}
fn explain(t: wasmtime::Trap) -> String {
    use wasmtime::Trap::*;
    match t {
        MemoryOutOfBounds => "it used memory outside its bounds (bad pointer or array index).".into(),
        StackOverflow => "it ran out of stack (recursion too deep).".into(),
        IntegerDivisionByZero => "it divided by zero.".into(),
        UnreachableCodeReached => "it hit abort(), a failed assert, or undefined behaviour.".into(),
        IndirectCallToNull | BadSignature | TableOutOfBounds => "it called a wrong function pointer.".into(),
        t => format!("{t}."),
    }
}

fn compile(p: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let [_, code, tree, source] = p else { return Err("bad job".into()) };
    let e = engine().map_err(|e| e.to_string())?;
    // SAFETY: these bytes were made by our own "prepare" job in this session and only ever held in the parent's memory.
    let m = unsafe { Module::deserialize(&e, code) }.map_err(|e| e.to_string())?;
    let mut base = Fs::new(wasi::MAX_BYTES);
    let mut t = tar::Archive::new(tree.as_slice());
    for f in t.entries().map_err(|e| e.to_string())? {
        let mut f = f.map_err(|e| e.to_string())?;
        if !f.header().entry_type().is_file() { continue }
        let name = f.path().map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        if name.starts_with("include/c++/") || name.starts_with("share/") || name.contains("libc++") { continue } // C only
        let mut b = Vec::new();
        f.read_to_end(&mut b).map_err(|e| e.to_string())?;
        base.put(&format!("/usr/{name}"), Some(b.into()), false);
    }
    base.put("/work", None, true);
    base.put("/work/main.c", Some(source.as_slice().into()), false);
    base.put("/tmp", None, true);
    let roots = ["/usr", "/work", "/tmp"];
    let flags = ["-std=c11", "-O1", "-Wall", "-Wno-unused", STACK, "-D_WASI_EMULATED_PROCESS_CLOCKS", "-D_WASI_EMULATED_SIGNAL", "/work/main.c", "-o", "/work/out.wasm",
        "-lwasi-emulated-process-clocks", "-lwasi-emulated-signal", "-lc-printscan-long-double"];
    let args: Vec<&str> = ["yowasp-llvm", "clang", "-###"].into_iter().chain(flags).collect();
    let (c, exit, why) = execute(&e, &m, Ctx::new(base.clone(), &roots, &args, vec![], COMPILER_MEMORY));
    let plan = String::from_utf8_lossy(&c.out[1]).into_owned();
    let steps: Vec<Vec<String>> = plan.lines().filter(|l| l.starts_with(" \"")).map(split_line).collect();
    if exit != 0 || steps.is_empty() { return Err(format!("{plan}{why} (compiler driver ended with code {exit})")) }
    let mut fs = base;
    let mut said = String::new();
    for s in &steps {
        let args: Vec<&str> = std::iter::once("yowasp-llvm").chain(s.iter().map(String::as_str)).collect();
        let (c, exit, why) = execute(&e, &m, Ctx::new(fs, &roots, &args, vec![], COMPILER_MEMORY));
        said += &String::from_utf8_lossy(&c.out[1]);
        if exit != 0 && said.is_empty() && why.is_empty() { return Err(format!("The compiler ended with code {exit} at step {}.", s.first().map_or("", String::as_str))) }
        if exit != 0 || !why.is_empty() { return Err(if why.is_empty() { said.replace("/work/", "") } else { format!("{}The compiler stopped. {why}", said.replace("/work/", "")) }) }
        fs = c.fs;
    }
    fs.list("/work").into_iter().find(|f| f.0 == "out.wasm").map(|f| f.1).ok_or_else(|| "The compiler made no program.".into())
}

/// The arguments on one line of `clang -###`.
fn split_line(l: &str) -> Vec<String> {
    let (mut out, mut c) = (vec![], l.chars().peekable());
    while let Some(x) = c.next() {
        if x == ' ' { continue }
        let mut a = String::new();
        if x == '"' { while let Some(y) = c.next() { match y { '"' => break, '\\' => a.extend(c.next()), y => a.push(y) } } }
        else { a.push(x); while let Some(y) = c.next_if(|y| *y != ' ') { a.push(y) } }
        if !a.is_empty() { out.push(a); } // the driver prints an empty first argument
    }
    out
}

fn run(p: &[Vec<u8>]) -> (Report, Vec<Vec<u8>>) {
    let bad = |e: String| (Report { stopped: e, ..Default::default() }, vec![]);
    let [_, wasm, stdin, names, inputs @ ..] = p else { return bad("bad job".into()) };
    let names: Vec<String> = serde_json::from_slice(names).unwrap_or_default();
    let mut fs = Fs::new(wasi::MAX_BYTES);
    fs.put("/in", None, false);
    fs.put("/work", None, true);
    for (n, b) in names.iter().zip(inputs) { fs.put(&format!("/in/{}", n.replace(['/', '\\'], "_")), Some(b.as_slice().into()), false); }
    let e = match engine() { Ok(e) => e, Err(e) => return bad(e.to_string()) };
    let m = match Module::new(&e, wasm) { Ok(m) => m, Err(e) => return bad(format!("This is not a valid program: {}", clip(&format!("{e:#}"), 300))) };
    let (c, exit, stopped) = execute(&e, &m, Ctx::new(fs, &["/in", "/work"], &["program"], stdin.clone(), PROGRAM_MEMORY));
    let made: Vec<_> = c.fs.list("/work").into_iter().filter(|f| f.0.len() <= MAX_PATH).collect();
    let r = Report { ok: exit == 0 && stopped.is_empty(), output: String::from_utf8_lossy(&c.out[0]).into(), errors: String::from_utf8_lossy(&c.out[1]).into(), exit, stopped, files: made.iter().map(|f| (f.0.clone(), f.1.len())).collect() };
    (r, made.into_iter().map(|f| f.1).collect())
}

pub fn worker(seconds: u64) {
    proc::harden_worker();
    // The parent ends us at its time limit. If the parent is gone, end here.
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(seconds)); std::process::exit(9) });
    // The program may use 1 MiB of this thread's stack; leave plenty for the rest.
    let _ = std::thread::Builder::new().stack_size(32 << 20).spawn(work).map(|t| t.join());
}

fn work() {
    let Ok(p) = receive(&mut std::io::stdin().lock(), 1 << 30) else { return };
    let mut out = std::io::stdout().lock();
    let _ = match p.first().map(Vec::as_slice) {
        Some(b"prepare") if p.len() == 2 => { let b = engine().and_then(|e| Module::new(&e, &p[1])).and_then(|m| m.serialize()).unwrap_or_default(); send(&mut out, &[&b]) }
        Some(b"compile") => match compile(&p) { Ok(w) => send(&mut out, &[&w, b""]), Err(e) => send(&mut out, &[b"", if e.is_empty() { b"The compiler failed." } else { e.as_bytes() }]) },
        Some(b"run") => { let (r, f) = run(&p); let j = serde_json::to_vec(&r).unwrap_or_default(); let mut v: Vec<&[u8]> = vec![&j]; v.extend(f.iter().map(Vec::as_slice)); send(&mut out, &v) }
        _ => Ok(()),
    };
}

#[cfg(test)]
mod tests {
    /// Needs the compiler files: set DDAYOS_CLANG to the folder with llvm.core.wasm. Prints every WASI call that fails.
    #[test]
    #[ignore]
    fn compile_hello() {
        let d = std::path::PathBuf::from(std::env::var_os("DDAYOS_CLANG").unwrap());
        let e = super::engine().unwrap();
        let code = wasmtime::Module::new(&e, std::fs::read(d.join("llvm.core.wasm")).unwrap()).unwrap().serialize().unwrap();
        let p = [vec![], code, std::fs::read(d.join("llvm-resources.tar")).unwrap(), b"#include <stdio.h>\nint main(void){puts(\"hi\");return 0;}\n".to_vec()];
        let w = super::compile(&p).unwrap();
        let (r, _) = super::run(&[vec![], w, vec![], b"[]".to_vec()]);
        assert_eq!(r.output, "hi\n");
    }
    #[test]
    fn clang_lines() { assert_eq!(super::split_line(r#" "clang" -cc1 "-D" "A=\"b c\"" x"#), ["clang", "-cc1", "-D", "A=\"b c\"", "x"]); }
}
