//! The wizard without its window, for tests and for people who prefer a terminal.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use wizard_core::{check, disks, fetch::*, gpt, helper, make, release, seen, target::{FileTarget, Target, Window}, update};

const HELP: &str = "ddayos-stick list
ddayos-stick make --stick ID --serial SERIAL [options]      ERASES the stick
ddayos-stick make --image FILE --size BYTES [options]       writes an ordinary file instead. A file that is there and is something else: only with --overwrite
options: --preset lite|standard|full   --region NAME (again for more)   --menu grub|limine   --only ITEM (again; instead of the preset's)
         --no-world  --zoom N  --saved MIB  --base ADDRESS-OR-FOLDER  --key PUBLIC-KEY-FILE  --cache FOLDER

ddayos-stick look --folder F                                what is on a finished stick. F: where it is mounted, for example E:\\ or /media/me/DDAYOS
ddayos-stick check --folder F [--stick ID --serial SERIAL]  reads every file back. With the drive: also the boot partition (asks for permission, changes nothing)
ddayos-stick update --folder F [--stick ID --serial SERIAL] [--add ITEM] [--remove ITEM] [--dry-run] [--no-boot] [--repair]
         brings programs, documents and models to the newest release. Your own files stay. Without --stick it looks for the drive by itself.
         --no-boot: leaves the boot partition alone, no administrator rights needed.  --repair: reads every file first, then writes again what is damaged:
         programs, documents, models, and the boot partition
         --base, --key and --cache as above

For make, check and update:
--key PUBLIC-KEY-FILE  releases of somebody else, signed with this key
--cache FOLDER         where downloads wait; otherwise in your own cache folder, under ddayos-wizard
--allow-older          take a release that is older than this wizard or than one used before. A stick is never updated to an older one
--settings FOLDER      where the wizard remembers which releases it has used; otherwise in your settings folder, under ddayos-wizard";
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "--helper") { std::process::exit(helper::run(&a[1..])) }
    let one = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let all = |k: &str| a.windows(2).filter(|w| w[0] == k).map(|w| w[1].clone()).collect::<Vec<_>>();
    let r = match a.first().map(String::as_str) {
        Some("list") => disks::list().map(|l| if l.is_empty() { println!("No USB drives found.") } else { for s in l { println!("{}  {}  serial {}  {:.1} GB  {}  {}", s.id, s.name, s.serial, s.size as f64 / 1e9, s.holds, if s.problem.is_empty() { "usable".into() } else { format!("NOT USABLE: {}", s.problem) }) } }),
        Some("make") => make(&one, &all, a.iter().any(|x| x == "--no-world")),
        Some("look") => folder(&one).and_then(|f| update::look(&f)).map(|f| show(&f)),
        Some("check") => check(&one),
        Some("update") => update(&one, &all, &|k| a.iter().any(|x| x == k)),
        _ => { println!("{HELP}"); Ok(()) }
    };
    if let Err(e) = r { eprintln!("STOPPED: {e}"); std::process::exit(1) }
}
type One<'a> = &'a dyn Fn(&str) -> Option<String>;
/// The signed list, and where the rest of the release is.
fn newest(one: One, net: &Net) -> Result<(Base, release::Release), String> {
    let base = one("--base").map_or_else(|| Base::Url(wizard_core::BASE.into()), |b| if b.starts_with("http") { Base::Url(b) } else { Base::Dir(b.into()) });
    let key = one("--key").map(|f| std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))).transpose()?;
    let settings = one("--settings").map(PathBuf::from).or_else(seen::settings);
    let rel = release::load(net, &base, settings.as_deref(), &release::Options { key, allow_older: std::env::args().any(|a| a == "--allow-older") })?;
    for n in &rel.notes { println!("NOTE: {n}"); }
    Ok((base, rel))
}
fn cache(one: One) -> Result<PathBuf, String> { let Some(c) = one("--cache").map(PathBuf::from) else { return cache_dir(None) }; std::fs::create_dir_all(&c).map_err(|e| format!("{}: {e}", c.display()))?; Ok(c) }
/// One line for each step, and one every ten seconds.
fn teller() -> impl Fn(make::Progress) + Sync {
    let last = std::sync::Mutex::new((String::new(), std::time::Instant::now()));
    move |p| { let mut l = last.lock().unwrap(); if p.phase == "note" { println!("NOTE: {}", p.what); return } let line = format!("{} {}", p.phase, p.what); if l.0.split(' ').next() != Some(p.phase) || l.1.elapsed().as_secs() >= 10 { println!("{line}  {}", if p.total > 0 { format!("{:.0}% of {:.2} GB", p.done as f64 * 100.0 / p.total as f64, p.total as f64 / 1e9) } else { String::new() }); *l = (line, std::time::Instant::now()); } }
}
fn folder(one: One) -> Result<PathBuf, String> { one("--folder").map(PathBuf::from).ok_or("Say where the stick is mounted: --folder".into()) }
fn show(f: &update::Found) {
    println!("DDayOS {}{}{}", if f.version.is_empty() { "of an unknown version, or with an update that did not finish" } else { &f.version }, if f.made.is_empty() { String::new() } else { format!(", from {}", f.made) }, if f.menu.is_empty() { String::new() } else { format!(", boot menu {}", f.menu) });
    for i in &f.items { println!("  {}  {}  {}  {}", i.id, i.title, i.version, if i.size == 0 { "MISSING".into() } else { gb(i.size) }); }
    for m in &f.maps { println!("  map: {}  {}  {}", m.title, m.date, gb(m.size)); }
    println!("free: {}", gb(f.free));
}
fn gb(n: u64) -> String { if n < 10_000_000 { format!("{:.2} MB", n as f64 / 1e6) } else { format!("{:.2} GB", n as f64 / 1e9) } }
/// The drive named on the command line, or the one the folder is on.
fn drive(one: One, folder: &std::path::Path) -> Result<Option<disks::Stick>, String> {
    let (Some(id), Some(serial)) = (one("--stick"), one("--serial")) else { return if one("--stick").is_some() || one("--serial").is_some() { Err("Give both --stick and --serial.".into()) } else { disks::of_folder(folder) } };
    disks::list()?.into_iter().find(|s| s.id == id && s.serial == serial).ok_or("There is no such stick.".into()).map(Some)
}
/// For tests: the boot partition in the image file of a stick.
fn image(one: One) -> Result<Option<(Box<dyn Target>, String)>, String> {
    let Some(f) = one("--image") else { return Ok(None) };
    let t = FileTarget::existing(f.as_ref()).map_err(|e| format!("{f}: {e}"))?;
    let (at, n) = gpt::boot_part(&t)?; let l = gpt::limine_on(&t).map_err(|e| e.to_string())?;
    Ok(Some((Box::new(Window::new(t, at, n).map_err(|e| e.to_string())?), l)))
}
fn check(one: One) -> Result<(), String> {
    let (f, stop, tell) = (folder(one)?, AtomicBool::new(false), teller());
    let mut r = check::run(&f, &stop, &tell)?;
    let t = match image(one)? { Some(t) => Some(t), None if one("--stick").is_some() => { let s = drive(one, &f)?.ok_or("There is no such stick.")?; if !disks::same_folder(s.folder.as_ref(), &f) { return Err("The folder is not on that stick.".into()) } Some(helper::open_boot(&s, false).map(|t| (Box::new(t.0) as Box<dyn Target>, t.1))?) } None => None };
    if let Some((t, _)) = t { let rel = newest(one, &Net::new()).map_err(|e| println!("NOTE: Without the signed list: {e}")).ok(); r.boot = check::boot(&f, &*t, rel.as_ref().map(|r| &r.1), &stop, &tell)?; } // the list is a help, not a must
    for (what, l) in [("MISSING", &r.missing), ("DAMAGED", &r.damaged), ("not from DDayOS", &r.unlisted)] { for n in l { println!("{what}: {n}"); } }
    println!("{} files are right, {} missing, {} damaged. Boot partition: {}", r.good, r.missing.len(), r.damaged.len(), r.boot);
    if r.missing.is_empty() && r.damaged.is_empty() && !r.boot.starts_with("damaged") { Ok(()) } else { Err("Something on this stick is not right. An update with --repair writes it again, except maps.".into()) }
}
fn update(one: One, all: &dyn Fn(&str) -> Vec<String>, has: &dyn Fn(&str) -> bool) -> Result<(), String> {
    let (f, net, stop, tell) = (folder(one)?, Net::new(), AtomicBool::new(false), teller());
    // which drive it is, is settled first: everything after counts for this one
    let img = one("--image"); let (stick, no_drive) = if img.is_some() { (None, None) } else { match drive(one, &f) { Ok(s) => (s, None), Err(e) if one("--stick").is_none() && one("--serial").is_none() => (None, Some(e)), Err(e) => return Err(e) } };
    let chosen = stick.clone().unwrap_or_default(); let mut found = update::look_on(&f, &chosen, None)?; show(&found);
    let (base, rel) = newest(one, &net)?;
    let begun: Vec<String> = update::begun(&f).into_iter().filter(|i| rel.items.iter().any(|r| r.id == *i) || found.items.iter().any(|h| h.id == *i)).collect();
    if !begun.is_empty() { println!("An update of this stick did not finish. Going on with it."); }
    let mut wanted = if begun.is_empty() { found.items.iter().map(|i| i.id.clone()).collect() } else { begun };
    for x in all("--add") { if !rel.items.iter().any(|i| i.id == x) { return Err(format!("This release has no {x}. It has:\n{}", rel.items.iter().map(|i| format!("  {}  {}  {}\n", i.id, i.title, gb(i.size))).collect::<String>())) } wanted.push(x); }
    for x in all("--remove") { if !wanted.contains(&x) { return Err(format!("{x} is not on the stick.")) } wanted.retain(|w| *w != x); }
    if has("--repair") { println!("Reading every file on the stick, to find what is damaged."); found = update::look_on(&f, &chosen, Some(&check::run(&f, &stop, &tell)?))?; for n in &found.changed { println!("NOTE: {n} changed after it was read. It is left alone. Start once more to repair it."); } }
    let mut plan = update::plan(&found, &rel, &wanted)?;
    for c in &mut plan.changes { if (c.id == "boot" || c.id == "programs") && has("--repair") { c.kind = c.id.clone(); } if c.id == "boot" && has("--no-boot") { c.kind = "keep".into(); } }
    println!("\nTo DDayOS {}:", rel.version);
    for c in &plan.changes { println!("  {:8} {}  {}{}{}", c.kind, c.title, if c.kind == "keep" { c.from.clone() } else { format!("{} -> {}", if c.from.is_empty() { "-" } else { &c.from }, if c.to.is_empty() { "-" } else { &c.to }) }, if c.download > 0 { format!("  {}", gb(c.download)) } else { String::new() }, if c.delete_first && c.kind != "keep" { "  NO ROOM FOR OLD AND NEW: the old one is deleted first. If the download stops, it is missing until you go on." } else { "" });
        for n in &c.damaged { println!("             damaged or changed, and {}: {n}", if c.kind == "remove" { "deleted now" } else { "replaced now" }); } }
    println!("Free afterwards: about {:.2} GB", plan.room_after as f64 / 1e9);
    if !plan.problem.is_empty() { return Err(plan.problem) }
    if plan.changes.iter().all(|c| c.kind == "keep") { if !found.unfinished { println!("Everything is up to date."); return Ok(()) } println!("Nothing of this changes. What the last update left on the stick is tidied up{}.", if found.waiting > 0 { format!(", {} of downloads", gb(found.waiting)) } else { String::new() }); }
    if has("--dry-run") { println!("Only a look: nothing was changed."); return Ok(()) }
    let boot = plan.changes.iter().any(|c| c.kind == "boot"); if boot && let Some(e) = no_drive { return Err(e) }
    if let Some(s) = stick.as_ref().filter(|_| boot) { println!("The boot partition of this drive is written last: {} {} serial {} {}. Do not pull it out then.", s.id, s.name, s.serial, gb(s.size)); }
    if plan.changes.iter().any(|c| c.kind != "keep" && !c.damaged.is_empty()) { println!("If you changed one of the files marked as damaged or changed yourself, copy it into my-files first: what is in it now will be lost."); }
    println!("Your own files stay as they are. Type  yes  to go on:");
    let mut l = String::new(); std::io::stdin().read_line(&mut l).map_err(|e| e.to_string())?;
    if l.trim() != "yes" { return Err("Nothing was changed.".into()) }
    let cache = cache(one)?; let j = make::Job { net: &net, base: &base, release: &rel, cache: cache.clone(), journal: cache.join("progress.json"), stop: &stop, tell: &tell };
    let go = || if img.is_some() { update::run_on(&j, &plan, &f, &|| Ok(image(one)?.map(|(t, limine)| update::Boot { t, limine }))) } else { update::run(&j, &plan, &f, &chosen) };
    if let Some(s) = one("--stop-after").and_then(|s| s.parse::<u64>().ok()) { let s = std::time::Duration::from_millis(s * 1000); std::thread::scope(|x| { x.spawn(|| { std::thread::sleep(s); stop.store(true, SeqCst); }); go() })?; } else { go()?; }
    println!("Done. New files were read back and are right."); Ok(())
}
fn make(one: One, all: &dyn Fn(&str) -> Vec<String>, no_world: bool) -> Result<(), String> {
    let (net, stop) = (Net::new(), AtomicBool::new(false));
    let (base, rel) = newest(one, &net)?;
    let mut sel = make::preset(&rel, &one("--preset").unwrap_or("standard".into())).ok_or("No such preset.")?;
    sel.regions = all("--region"); sel.world = !no_world;
    let only = all("--only"); if !only.is_empty() { sel.items = only.into_iter().filter(|x| x != "none").collect(); }
    if let Some(m) = one("--menu") { sel.menu = m; }
    if let Some(z) = one("--zoom") { sel.zoom = z.parse().map_err(|_| "--zoom needs a number")?; }
    if let Some(z) = one("--saved") { sel.saved_mib = z.parse().map_err(|_| "--saved needs a number")?; }
    let (cache, tell) = (cache(one)?, teller());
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
        return go(&FileTarget::make(f.as_ref(), size, std::env::args().any(|a| a == "--overwrite")).map_err(|e| e.to_string())?, &f)
    }
    let (id, serial) = (one("--stick").ok_or("Say which stick: see  ddayos-stick list")?, one("--serial").ok_or("Give the serial number too")?);
    let s = disks::list()?.into_iter().find(|s| s.id == id && s.serial == serial).ok_or("There is no such stick.")?;
    if !s.problem.is_empty() { return Err(s.problem) }
    println!("EVERYTHING ON THIS STICK WILL BE ERASED: {} {} {:.1} GB, now: {}\nType its serial number to go on:", s.id, s.name, s.size as f64 / 1e9, s.holds);
    let mut l = String::new(); std::io::stdin().read_line(&mut l).map_err(|e| e.to_string())?;
    if l.trim() != serial { return Err("That did not match. Nothing was written.".into()) }
    // the yes was for what was shown, and the question may have waited for a long time
    if !disks::list()?.contains(&s) { return Err("This stick is not in its place any more, or something on it changed since. Nothing was written. Start again.".into()) }
    go(&helper::open(&s)?, &s.serial)
}
