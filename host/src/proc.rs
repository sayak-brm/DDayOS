//! Child programs: started so that they end with us, stopped only by us.
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Children still alive, so that quitting can end them even when another thread holds them.
static ALIVE: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// End every child. Only for just before we exit.
pub fn stop_all() {
    #[cfg(unix)]
    for p in ALIVE.lock().unwrap().iter() { unsafe { libc::kill(*p as i32, libc::SIGKILL); } }
    // On Windows the job objects do this when our process ends.
}

/// Linux ends a child when the *thread* that started it ends, so all children are started from one thread that never does.
fn spawn(cmd: Command) -> io::Result<Child> {
    use std::sync::{Mutex, OnceLock, mpsc};
    type Ask = (Command, mpsc::Sender<io::Result<Child>>);
    static STARTER: OnceLock<Mutex<mpsc::Sender<Ask>>> = OnceLock::new();
    let s = STARTER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Ask>();
        std::thread::spawn(move || for (mut c, back) in rx { let _ = back.send(c.spawn()); });
        Mutex::new(tx)
    });
    let (tx, rx) = mpsc::channel();
    s.lock().unwrap().send((cmd, tx)).map_err(io::Error::other)?;
    rx.recv().map_err(io::Error::other)?
}

pub struct Tool { child: Child, #[cfg(windows)] _job: Option<win::Job> }

impl Tool {
    pub fn start(#[allow(unused_mut)] mut cmd: Command) -> io::Result<Tool> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        #[cfg(target_os = "linux")]
        unsafe {
            use std::os::unix::process::CommandExt;
            let parent = libc::getpid();
            cmd.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                if libc::getppid() != parent { return Err(io::Error::other("parent gone")) }
                Ok(())
            });
        }
        let child = spawn(cmd)?;
        #[cfg(windows)]
        let _job = win::Job::holding(&child);
        ALIVE.lock().unwrap().push(child.id());
        Ok(Tool { child, #[cfg(windows)] _job })
    }
    pub fn running(&mut self) -> bool { matches!(self.child.try_wait(), Ok(None)) }
    pub fn child(&mut self) -> &mut Child { &mut self.child }
    /// Wait up to `limit`; None means it was still running and has been killed.
    pub fn wait(&mut self, limit: Duration) -> Option<std::process::ExitStatus> {
        let end = Instant::now() + limit;
        loop {
            if let Ok(Some(s)) = self.child.try_wait() { return Some(s) }
            if Instant::now() > end { self.stop(); return None }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let id = self.child.id();
        ALIVE.lock().unwrap().retain(|p| *p != id); // before wait: afterwards the number may belong to another program
        let _ = self.child.wait();
    }
}
impl Drop for Tool { fn drop(&mut self) { self.stop() } }

/// A command that sees none of our environment except what the system needs.
pub fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    c.env_clear().stdin(Stdio::null());
    for k in ["SystemRoot", "SystemDrive", "windir", "PATH", "TEMP", "TMP", "TMPDIR", "HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "ProgramData", "ProgramFiles",
              "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "XDG_RUNTIME_DIR", "XDG_CACHE_HOME", "VK_DRIVER_FILES", "VK_ICD_FILENAMES", "LANG"] {
        if let Some(v) = std::env::var_os(k) { c.env(k, v); }
    }
    if let (true, Some(dir)) = (cfg!(target_os = "linux"), exe.parent()) { c.env("LD_LIBRARY_PATH", dir); }
    c
}

/// Total and available memory in bytes.
pub fn memory() -> (u64, u64) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::*;
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        (m.ullTotalPhys, m.ullAvailPhys)
    }
    #[cfg(target_os = "linux")]
    {
        let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let f = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
        (f("MemTotal:"), f("MemAvailable:"))
    }
    #[cfg(target_os = "macos")]
    {
        let t = Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]).output().ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0);
        (t, t / 2) // macOS has no simple "available" figure
    }
}

pub fn open_browser(url: &str) {
    #[cfg(windows)]
    let r = Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let r = Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = ["xdg-open", "firefox-esr", "firefox", "chromium", "google-chrome"].iter() // the booted system has only Firefox
        .find_map(|b| Command::new(b).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()).ok_or(());
    if r.is_err() { println!("  Open this address in your browser: {url}"); }
}

#[cfg(windows)]
pub mod win {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::*;
    /// A Windows job: closing it ends every program in it, also when we crash.
    pub struct Job(HANDLE);
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}
    impl Job {
        pub fn holding(child: &std::process::Child) -> Option<Job> {
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() { return None }
                let job = Job(h);
                let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(h, JobObjectExtendedLimitInformation, (&raw const i).cast(), size_of_val(&i) as u32) != 0
                    && AssignProcessToJobObject(h, child.as_raw_handle() as HANDLE) != 0;
                ok.then_some(job)
            }
        }
    }
    impl Drop for Job { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
}

/// Ctrl-C, a closed window or a polite kill: tell the main thread to stop everything.
pub fn on_stop_signal(quit: std::sync::mpsc::Sender<()>) {
    #[cfg(windows)]
    let _ = ctrlc::set_handler(move || { let _ = quit.send(()); std::thread::sleep(Duration::from_secs(4)); }); // Windows ends us when this returns
    #[cfg(unix)]
    unsafe {
        use std::sync::atomic::{AtomicI32, Ordering};
        static PIPE: AtomicI32 = AtomicI32::new(-1);
        extern "C" fn note(_: libc::c_int) { unsafe { libc::write(PIPE.load(Ordering::Relaxed), [1u8].as_ptr().cast(), 1); } }
        let mut fds = [0i32; 2];
        if libc::pipe(fds.as_mut_ptr()) != 0 { return }
        for f in fds { libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); }
        PIPE.store(fds[1], Ordering::Relaxed);
        for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] { libc::signal(s, note as extern "C" fn(libc::c_int) as libc::sighandler_t); }
        std::thread::spawn(move || { let mut b = [0u8; 1]; while libc::read(fds[0], b.as_mut_ptr().cast(), 1) == 1 { let _ = quit.send(()); } });
    }
}
