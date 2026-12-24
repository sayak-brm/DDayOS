#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window of the wizard. All real work is in the core library.
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use wizard_core::{BASE, disks, fetch::*, helper, make, release, target::FileTarget};

struct App { net: Net, base: Base, release: Mutex<Option<Arc<release::Release>>>, stop: AtomicBool, busy: AtomicBool, image: Option<(PathBuf, u64)> }

#[tauri::command]
fn about(app: State<'_, Arc<App>>) -> Value { json!({"version": env!("CARGO_PKG_VERSION"), "test_key": release::is_test_key(), "image": app.image.is_some(), "system": std::env::consts::OS}) }

/// The signed list of the newest release.
#[tauri::command]
async fn load(app: State<'_, Arc<App>>) -> Result<Arc<release::Release>, String> {
    let a = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(r) = &*a.release.lock().unwrap() { return Ok(r.clone()) }
        let never = AtomicBool::new(false);
        let list = a.net.release_file(&a.base, "release.json", &never).map_err(|e| if e.starts_with("Not found") { "There is no DDayOS release for this wizard yet. Look at the project page.".into() } else { e })?;
        let sig = a.net.release_file(&a.base, "release.json.minisig", &never).map_err(|_| "The release list has no signature. Nothing from it is used.")?;
        let r = Arc::new(release::read(&list, &String::from_utf8_lossy(&sig), release::KEY)?);
        *a.release.lock().unwrap() = Some(r.clone());
        Ok(r)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn sticks(app: State<'_, Arc<App>>) -> Result<Vec<disks::Stick>, String> {
    if let Some((f, size)) = &app.image { return Ok(vec![disks::Stick { id: f.display().to_string(), name: "Test file, not a stick".into(), serial: "TEST0001".into(), size: *size, ..Default::default() }]) }
    tauri::async_runtime::spawn_blocking(disks::list).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn room(size: u64, boot_mib: u64, saved_mib: u64) -> u64 { make::room(size, boot_mib, saved_mib) }

#[tauri::command]
fn stop(app: State<'_, Arc<App>>) { app.stop.store(true, SeqCst) }

/// Work in the background and send "progress", then "done" or "failed".
#[tauri::command]
fn start(window: AppHandle, app: State<'_, Arc<App>>, selection: make::Selection, stick: disks::Stick) -> Result<(), String> {
    let a = app.inner().clone();
    let rel = a.release.lock().unwrap().clone().ok_or("The release list is not loaded.")?;
    if a.busy.swap(true, SeqCst) { return Err("It is already working.".into()) }
    a.stop.store(false, SeqCst);
    let cache = window.path().app_cache_dir().unwrap_or_else(|_| std::env::temp_dir().join("ddayos-wizard"));
    std::thread::spawn(move || {
        let _awake = awake();
        let last = Mutex::new((String::new(), std::time::Instant::now()));
        let tell = |p: make::Progress| { let mut l = last.lock().unwrap(); let key = format!("{}{}", p.phase, if p.total == 0 { p.what.as_str() } else { "" }); if l.0 != key || l.1.elapsed().as_millis() > 200 { let _ = window.emit("progress", &p); *l = (key, std::time::Instant::now()); } };
        let work = || -> Result<(), String> {
            std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
            let job = make::Job { net: &a.net, base: &a.base, release: &rel, cache: cache.clone(), journal: cache.join("progress.json"), stop: &a.stop, tell: &tell };
            if let Some((f, size)) = &a.image { return make::run(&job, &selection, &FileTarget::open(f, *size).map_err(|e| e.to_string())?, &f.display().to_string()) }
            // the same drive, still there and still allowed? The helper checks this once more by itself.
            let now = disks::list()?.into_iter().find(|s| s.id == stick.id && s.serial == stick.serial && s.size == stick.size && s.problem.is_empty()).ok_or("The stick is no longer there. Nothing was written.")?;
            tell(make::Progress { phase: "ask", done: 0, total: 0, what: "Waiting for your permission to write to the stick".into() });
            let t = helper::open(&now)?;
            make::run(&job, &selection, &t, &now.serial)
        };
        let r = work();
        a.busy.store(false, SeqCst);
        let _ = match r { Ok(()) => window.emit("done", ()), Err(e) => window.emit("failed", json!({"message": e, "stopped": e == STOPPED})) };
    });
    Ok(())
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
    let app = Arc::new(App { net: Net::new(), base, release: Mutex::new(None), stop: AtomicBool::new(false), busy: AtomicBool::new(false), image });
    tauri::Builder::default().manage(app.clone()).invoke_handler(tauri::generate_handler![about, load, sticks, room, start, stop])
        .on_window_event(move |w, e| if let tauri::WindowEvent::CloseRequested { api, .. } = e && app.busy.load(SeqCst) { api.prevent_close(); let _ = w.emit("closing", ()); })
        .run(tauri::generate_context!()).expect("the window could not be opened");
}
