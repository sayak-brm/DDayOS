#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window of the wizard. All real work is in the core library.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use wizard_core::{BASE, Res, check, disks, fetch::*, helper, make, release, target::FileTarget, update};

struct App { net: Net, base: Base, release: Mutex<Option<Arc<release::Release>>>, stop: AtomicBool, busy: AtomicBool, image: Option<(PathBuf, u64)>, folder: Option<String> }

#[tauri::command]
fn about(app: State<'_, Arc<App>>) -> Value { json!({"version": env!("CARGO_PKG_VERSION"), "test_key": release::is_test_key(), "image": app.image.is_some() || app.folder.is_some(), "system": std::env::consts::OS}) }

/// The signed list of the newest release. Its "notes" are sentences the window must show.
#[tauri::command]
async fn load(app: State<'_, Arc<App>>) -> Result<Arc<release::Release>, String> {
    let a = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(r) = &*a.release.lock().unwrap() { return Ok(r.clone()) }
        let r = Arc::new(release::load(&a.net, &a.base, wizard_core::seen::settings().as_deref(), &release::Options { key: None, allow_older: std::env::args().any(|x| x == "--allow-older") })?);
        *a.release.lock().unwrap() = Some(r.clone());
        Ok(r)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn sticks(app: State<'_, Arc<App>>) -> Result<Vec<disks::Stick>, String> {
    if let Some((f, size)) = &app.image { return Ok(vec![disks::Stick { id: f.display().to_string(), name: "Test file, not a stick".into(), serial: "TEST0001".into(), size: *size, ..Default::default() }]) }
    // an empty id: the update then leaves the boot partition alone
    if let Some(f) = &app.folder { return Ok(vec![disks::Stick { name: "Test folder, not a stick".into(), serial: "TEST0002".into(), folder: f.clone(), ..Default::default() }]) }
    tauri::async_runtime::spawn_blocking(disks::list).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn room(size: u64, boot_mib: u64, saved_mib: u64) -> u64 { make::room(size, boot_mib, saved_mib) }

#[tauri::command]
fn stop(app: State<'_, Arc<App>>) { app.stop.store(true, SeqCst) }

/// Work in the background and send "progress", then "done" with what came out, or "failed".
fn work<F>(window: AppHandle, app: &Arc<App>, f: F) -> Res<()> where F: FnOnce(&App, PathBuf, &(dyn Fn(make::Progress) + Sync)) -> Res<Value> + Send + 'static {
    let a = app.clone();
    if a.busy.swap(true, SeqCst) { return Err("It is already working.".into()) }
    a.stop.store(false, SeqCst);
    let cache = window.path().app_cache_dir().ok();
    std::thread::spawn(move || {
        let _awake = awake();
        let last = Mutex::new((String::new(), std::time::Instant::now()));
        let tell = |p: make::Progress| { let mut l = last.lock().unwrap(); let key = format!("{}{}", p.phase, if p.total == 0 { p.what.as_str() } else { "" }); if l.0 != key || l.1.elapsed().as_millis() > 200 { let _ = window.emit("progress", &p); *l = (key, std::time::Instant::now()); } };
        let r = cache_dir(cache).and_then(|c| f(&a, c, &tell));
        a.busy.store(false, SeqCst);
        let _ = match r { Ok(v) => window.emit("done", v), Err(e) => window.emit("failed", json!({"message": e, "stopped": e == STOPPED})) };
    });
    Ok(())
}
fn loaded(app: &App) -> Res<Arc<release::Release>> { app.release.lock().unwrap().clone().ok_or("The release list is not loaded.".into()) }
fn folder_of(stick: &disks::Stick) -> Res<&Path> { if stick.folder.is_empty() { Err("The files of this stick cannot be seen. Open it once in the file manager.".into()) } else { Ok(Path::new(&stick.folder)) } }
/// The same drive, still there and still allowed? The helper checks this once more by itself.
fn still(stick: &disks::Stick) -> Res<disks::Stick> { disks::list()?.into_iter().find(|s| s.id == stick.id && s.serial == stick.serial && s.size == stick.size && s.problem.is_empty()).ok_or("The stick is no longer there. Nothing was written.".into()) }

#[tauri::command]
fn start(window: AppHandle, app: State<'_, Arc<App>>, selection: make::Selection, stick: disks::Stick) -> Res<()> {
    let rel = loaded(&app)?;
    work(window, &app, move |a, cache, tell| {
        std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
        let job = make::Job { net: &a.net, base: &a.base, release: &rel, journal: cache.join("progress.json"), cache, stop: &a.stop, tell };
        if let Some((f, size)) = &a.image { return make::run(&job, &selection, &FileTarget::open(f, *size).map_err(|e| e.to_string())?, &f.display().to_string()).map(|_| Value::Null) }
        let now = still(&stick)?;
        // the yes to erasing was for what the window showed
        if now.holds != stick.holds { return Err(format!("What is on this stick changed since you confirmed that it may be erased. On it now: {}. Nothing was written. Look at it, then confirm again.", if now.holds.is_empty() { "it looks empty" } else { &now.holds })) }
        tell(make::Progress { phase: "ask", done: 0, total: 0, what: "Waiting for your permission to write to the stick".into() });
        make::run(&job, &selection, &helper::open(&now)?, &now.serial).map(|_| Value::Null)
    })
}

/// What is on a finished stick, and in "begun" what an update that did not finish was to put there. `checked`: the report of a check of this
/// stick, if there was one. The damaged files it names are repaired, as far as they are still the same.
#[tauri::command]
async fn look(stick: disks::Stick, checked: Option<check::Report>) -> Res<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let f = folder_of(&stick)?;
        let mut v = serde_json::to_value(update::look_on(f, &stick, checked.as_ref())?).map_err(|e| e.to_string())?;
        v["begun"] = json!(update::begun(f));
        Ok(v)
    }).await.map_err(|e| e.to_string())?
}

/// `wanted`: the ids of the items that should be on the stick afterwards.
#[tauri::command]
fn plan_update(app: State<'_, Arc<App>>, found: update::Found, wanted: Vec<String>) -> Res<update::UpdatePlan> { update::plan(&found, &*loaded(&app)?, &wanted) }

#[tauri::command]
fn start_update(window: AppHandle, app: State<'_, Arc<App>>, plan: update::UpdatePlan, stick: disks::Stick) -> Res<()> {
    let rel = loaded(&app)?;
    folder_of(&stick)?;
    if stick.id.is_empty() && app.folder.is_none() { return Err("This is not a stick.".into()) }
    work(window, &app, move |a, cache, tell| {
        std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
        let job = make::Job { net: &a.net, base: &a.base, release: &rel, journal: cache.join("progress.json"), cache, stop: &a.stop, tell };
        update::run(&job, &plan, folder_of(&stick)?, &stick).map(|_| Value::Null)
    })
}

/// `only_boot`: read just the boot partition, block by block, which needs administrator rights. The report then holds only that.
#[tauri::command]
fn start_check(window: AppHandle, app: State<'_, Arc<App>>, stick: disks::Stick, only_boot: Option<bool>) -> Res<()> {
    folder_of(&stick)?;
    let rel = app.release.lock().unwrap().clone(); // a check works without it
    work(window, &app, move |a, _, tell| {
        let f = folder_of(&stick)?; update::same_drive(&stick, f)?;
        let r = if only_boot == Some(true) {
            let now = still(&stick)?;
            tell(make::Progress { phase: "ask", done: 0, total: 0, what: "Waiting for your permission to read the boot partition of the stick".into() });
            let (t, _) = helper::open_boot(&now, false)?;
            check::Report { boot: check::boot(f, &t, rel.as_deref(), &a.stop, tell)?, ..Default::default() }
        } else { check::run(f, &a.stop, tell)? };
        serde_json::to_value(r).map_err(|e| e.to_string())
    })
}

/// Save a selection into the downloads folder, never over another file. Gives its path. The window reads it back in, see ui/selection.js.
#[tauri::command]
fn save_selection(window: AppHandle, app: State<'_, Arc<App>>, selection: make::Selection) -> Res<String> {
    let p = window.path();
    let dir = p.download_dir().ok().filter(|d| d.is_dir()).or_else(|| p.document_dir().ok().filter(|d| d.is_dir())).or_else(|| p.home_dir().ok()).ok_or("No folder was found to save the file in.")?;
    let b = serde_json::to_vec_pretty(&json!({"format": 1, "kind": "DDayOS selection", "release": loaded(&app)?.version, "selection": selection})).map_err(|e| e.to_string())?;
    save_new(&dir, &b).map(|p| p.display().to_string())
}
fn save_new(dir: &Path, b: &[u8]) -> Res<PathBuf> {
    use std::io::Write;
    for n in 1..1000 {
        let p = dir.join(if n == 1 { "ddayos-selection.json".to_string() } else { format!("ddayos-selection-{n}.json") });
        match std::fs::File::options().write(true).create_new(true).open(&p) {
            Ok(mut f) => return f.write_all(b).map(|_| p.clone()).map_err(|e| format!("{}: {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
    }
    Err(format!("There are too many saved selections in {}.", dir.display()))
}

/// Keep the PC from going to sleep while this lives.
fn awake() -> impl Drop {
    struct Awake(#[allow(dead_code)] Option<std::process::Child>);
    impl Drop for Awake { fn drop(&mut self) {
        #[cfg(windows)] unsafe { windows_sys::Win32::System::Power::SetThreadExecutionState(0x8000_0000); }
        if let Some(c) = &mut self.0 { let _ = c.kill(); let _ = c.wait(); }
    } }
    #[cfg(windows)] { unsafe { windows_sys::Win32::System::Power::SetThreadExecutionState(0x8000_0001); } Awake(None) }
    #[cfg(target_os = "macos")] { Awake(std::process::Command::new("/usr/bin/caffeinate").arg("-i").spawn().ok()) }
    #[cfg(target_os = "linux")] { Awake(std::process::Command::new("systemd-inhibit").args(["--what=sleep:idle", "--who=DDayOS Wizard", "--why=Writing a stick", "sleep", "infinity"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().ok()) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "--helper") { std::process::exit(helper::run(&a[1..])) }
    // For tests: another place for the release files, and an ordinary file instead of a stick.
    let one = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let base = one("--base").map_or_else(|| Base::Url(BASE.into()), |b| if b.starts_with("http") { Base::Url(b) } else { Base::Dir(b.into()) });
    let image = one("--image").and_then(|f| Some((PathBuf::from(f), one("--size")?.parse().ok()?)));
    // For tests of update and check: an ordinary folder with the files of a stick.
    let folder = one("--folder");
    let app = Arc::new(App { net: Net::new(), base, release: Mutex::new(None), stop: AtomicBool::new(false), busy: AtomicBool::new(false), image, folder });
    tauri::Builder::default().manage(app.clone()).invoke_handler(tauri::generate_handler![about, load, sticks, room, start, stop, look, plan_update, start_update, start_check, save_selection])
        .on_window_event(move |w, e| if let tauri::WindowEvent::CloseRequested { api, .. } = e && app.busy.load(SeqCst) { api.prevent_close(); let _ = w.emit("closing", ()); })
        .run(tauri::generate_context!()).expect("the window could not be opened");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_saved_selection_never_replaces_a_file() {
        let d = std::env::temp_dir().join(format!("ddayos-save-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (save_new(&d, b"1").unwrap(), save_new(&d, b"2").unwrap());
        assert_ne!(a, b); assert_eq!((std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap()), (b"1".to_vec(), b"2".to_vec()));
        std::fs::remove_dir_all(&d).unwrap(); assert!(save_new(&d, b"3").is_err());
    }
}
