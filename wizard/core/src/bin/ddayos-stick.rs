//! The wizard without its window, for tests and for people who prefer a terminal.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use wizard_core::{disks, fetch::*, helper, make, release, target::FileTarget};

const HELP: &str = "ddayos-stick list
ddayos-stick make --stick ID --serial SERIAL [options]      ERASES the stick
ddayos-stick make --image FILE --size BYTES [options]       writes an ordinary file instead
options: --preset lite|standard|full   --region NAME (again for more)   --menu grub|limine   --only ITEM (again; instead of the preset's)
         --no-world  --zoom N  --saved MIB  --base ADDRESS-OR-FOLDER  --key PUBLIC-KEY-FILE  --cache FOLDER";
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "--helper") { std::process::exit(helper::run(&a[1..])) }
    let one = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let all = |k: &str| a.windows(2).filter(|w| w[0] == k).map(|w| w[1].clone()).collect::<Vec<_>>();
    let r = match a.first().map(String::as_str) {
        Some("list") => disks::list().map(|l| if l.is_empty() { println!("No USB drives found.") } else { for s in l { println!("{}  {}  serial {}  {:.1} GB  {}  {}", s.id, s.name, s.serial, s.size as f64 / 1e9, s.holds, if s.problem.is_empty() { "usable".into() } else { format!("NOT USABLE: {}", s.problem) }) } }),
        Some("make") => make(&one, &all, a.iter().any(|x| x == "--no-world")),
        _ => { println!("{HELP}"); Ok(()) }
    };
    if let Err(e) = r { eprintln!("STOPPED: {e}"); std::process::exit(1) }
}
fn make(one: &dyn Fn(&str) -> Option<String>, all: &dyn Fn(&str) -> Vec<String>, no_world: bool) -> Result<(), String> {
    let base = one("--base").map_or_else(|| Base::Url(wizard_core::BASE.into()), |b| if b.starts_with("http") { Base::Url(b) } else { Base::Dir(b.into()) });
    let key = one("--key").map_or(Ok(release::KEY.to_string()), |f| std::fs::read_to_string(f).map_err(|e| e.to_string()))?;
    let (net, stop) = (Net::new(), AtomicBool::new(false));
    let list = net.release_file(&base, "release.json", &stop)?;
    let sig = String::from_utf8_lossy(&net.release_file(&base, "release.json.minisig", &stop)?).into_owned();
    let rel = release::read(&list, &sig, &key)?;
    let mut sel = make::preset(&rel, &one("--preset").unwrap_or("standard".into())).ok_or("No such preset.")?;
    sel.regions = all("--region"); sel.world = !no_world;
    let only = all("--only"); if !only.is_empty() { sel.items = only.into_iter().filter(|x| x != "none").collect(); }
    if let Some(m) = one("--menu") { sel.menu = m; }
    if let Some(z) = one("--zoom") { sel.zoom = z.parse().map_err(|_| "--zoom needs a number")?; }
    if let Some(z) = one("--saved") { sel.saved_mib = z.parse().map_err(|_| "--saved needs a number")?; }
    let cache = one("--cache").map_or_else(|| std::env::temp_dir().join("ddayos-wizard"), PathBuf::from);
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let last = std::sync::Mutex::new((String::new(), std::time::Instant::now()));
    let tell = |p: make::Progress| { let mut l = last.lock().unwrap(); let line = format!("{} {}", p.phase, p.what); if l.0.split(' ').next() != Some(p.phase) || l.1.elapsed().as_secs() >= 10 { println!("{line}  {}", if p.total > 0 { format!("{:.0}% of {:.2} GB", p.done as f64 * 100.0 / p.total as f64, p.total as f64 / 1e9) } else { String::new() }); *l = (line, std::time::Instant::now()); } };
    let t0 = std::time::Instant::now();
    let go = |t: &dyn wizard_core::target::Target, name: &str| { let j = make::Job { net: &net, base: &base, release: &rel, cache: cache.clone(), journal: cache.join("progress.json"), stop: &stop, tell: &tell }; make::run(&j, &sel, t, name) };
    if let Some(s) = one("--stop-after").and_then(|s| s.parse::<u64>().ok()) { let s = std::time::Duration::from_secs(s); std::thread::scope(|x| { x.spawn(|| { std::thread::sleep(s); stop.store(true, SeqCst); }); run(one, &go) })?; }
    else { run(one, &go)?; }
    println!("Done in {:.0} s. Everything was read back and is right.", t0.elapsed().as_secs_f64());
    Ok(())
}
type Go<'a> = &'a dyn Fn(&dyn wizard_core::target::Target, &str) -> Result<(), String>;
fn run(one: &dyn Fn(&str) -> Option<String>, go: Go) -> Result<(), String> {
    if let Some(f) = one("--image") {
        let size = one("--size").and_then(|s| s.parse().ok()).ok_or("--size needs a number of bytes")?;
        return go(&FileTarget::open(f.as_ref(), size).map_err(|e| e.to_string())?, &f)
    }
    let (id, serial) = (one("--stick").ok_or("Say which stick: see  ddayos-stick list")?, one("--serial").ok_or("Give the serial number too")?);
    let s = disks::list()?.into_iter().find(|s| s.id == id && s.serial == serial).ok_or("There is no such stick.")?;
    if !s.problem.is_empty() { return Err(s.problem) }
    println!("EVERYTHING ON THIS STICK WILL BE ERASED: {} {} {:.1} GB, now: {}\nType its serial number to go on:", s.id, s.name, s.size as f64 / 1e9, s.holds);
    let mut l = String::new(); std::io::stdin().read_line(&mut l).map_err(|e| e.to_string())?;
    if l.trim() != serial { return Err("That did not match. Nothing was written.".into()) }
    go(&helper::open(&s)?, &s.serial)
}
