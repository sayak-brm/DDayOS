// Stands in for llama-server to test driver trouble. Reads mode.txt beside it: crash-detect, hang-detect, crash-load, die-later.
// Processor runs always go to the real program, llama-real.exe. Build: rustc -O fake-llama.rs
use std::process::{Command, abort, exit};
use std::time::{Duration, Instant};
fn main() {
    let dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let mode = std::fs::read_to_string(dir.join("mode.txt")).unwrap_or_default().trim().to_string();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (list, cpu) = (args.iter().any(|a| a == "--list-devices"), args.iter().any(|a| a == "--device"));
    if list && mode == "crash-detect" { abort() }
    if list && mode == "hang-detect" { std::thread::sleep(Duration::from_secs(3600)) }
    if !list && !cpu && mode == "crash-load" { eprintln!("vk: device lost"); abort() }
    let mut c = Command::new(dir.join("llama-real.exe")).args(&args).spawn().unwrap();
    let t = Instant::now();
    loop {
        if let Some(s) = c.try_wait().unwrap() { exit(s.code().unwrap_or(1)) }
        if !list && !cpu && mode == "die-later" && t.elapsed() > Duration::from_secs(25) { let _ = c.kill(); abort() }
        std::thread::sleep(Duration::from_millis(50));
    }
}
