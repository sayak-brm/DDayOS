use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

pub struct Mem(pub Mutex<Vec<u8>>, AtomicUsize, Duration);
fn mem(size: usize) -> Arc<Mem> { Arc::new(Mem(Mutex::new(vec![0; size]), AtomicUsize::new(0), Duration::ZERO)) }
impl Target for Arc<Mem> {
    fn size(&self) -> u64 { self.0.lock().unwrap().len() as u64 }
    fn read(&self, at: u64, b: &mut [u8]) -> io::Result<()> { check(at, b.len(), self.size())?; b.copy_from_slice(&self.0.lock().unwrap()[at as usize..][..b.len()]); Ok(()) }
    fn write(&self, at: u64, b: &[u8]) -> io::Result<()> { check(at, b.len(), self.size())?; self.0.lock().unwrap()[at as usize..][..b.len()].copy_from_slice(b); Ok(()) }
    fn flush(&self) -> io::Result<()> { self.1.fetch_add(1, SeqCst); std::thread::sleep(self.2); Ok(()) }
    fn finish(&self) -> io::Result<()> { Ok(()) }
}
const DRIVE: &str = if cfg!(windows) { "\\\\.\\PhysicalDrive63" } else if cfg!(target_os = "macos") { "disk99" } else { "/dev/sdzz" };
fn stick() -> disks::Stick { disks::Stick { id: DRIVE.into(), serial: "AA 01".into(), size: 1 << 20, ..Default::default() } }

/// No test here may wait for ever: what is not done after this time has failed. Without it one hanging line stops the whole test run.
const LONGEST: Duration = Duration::from_secs(60);
fn soon(f: impl FnOnce() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel(); let name = std::thread::current().name().unwrap_or("test").to_string();
    let t = std::thread::Builder::new().name(name).spawn(move || { f(); let _ = tx.send(()); }).unwrap();
    if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(LONGEST) { panic!("not done after {LONGEST:?}: one side of the line waits for ever") }
    if let Err(e) = t.join() { std::panic::resume_unwind(e) }
}

/// Instead of the question of the system: `f` gets the helper's end and the arguments after "--helper", in a thread.
fn begin(door: &mut Door, args: &[String], f: impl FnOnce(Wire, Vec<String>) + Send + 'static) -> Res<Running> {
    assert_eq!((args.len(), args[0].as_str()), (7, "--helper")); let a = args[1..].to_vec();
    #[cfg(target_os = "linux")] let line = { let w = Wire(door.theirs.take().unwrap()); move || w };
    // The real helper on macOS is root, and the window lets nobody else in. Here this test plays the helper, so its own user is the right one.
    // That a new door wants root, and that others are turned away: `the_way_of_macos`.
    #[cfg(target_os = "macos")] { door.who = unsafe { libc::geteuid() }; }
    #[cfg(not(target_os = "linux"))] let line = { let _ = door; let way = a[4].clone(); move || wire::reach(&way).unwrap() };
    let t = std::thread::spawn(move || f(line(), a));
    Ok(Running { alive: Box::new(move || !t.is_finished()), pid: std::process::id() })
}
/// The two sides of a line without the greetings.
fn line() -> (Wire, Wire) {
    let mut d = Door::new().unwrap(); let (tx, rx) = std::sync::mpsc::channel(); let way = d.way(); let a: Vec<String> = ["--helper", "", "", "", "", &way, ""].iter().map(|s| s.to_string()).collect();
    let mut run = begin(&mut d, &a, move |mut w, _| { w.write_all(b"\n").unwrap(); tx.send(w).unwrap() }).unwrap(); run.alive = Box::new(|| true);
    let end = Instant::now() + Duration::from_secs(10);
    let mut w = loop { if let Some(w) = d.look(&run).unwrap() { break w } assert!(Instant::now() < end, "the window let nobody in for 10 seconds: it takes this test for a stranger, or the helper's end never came") }; w.read_exact(&mut [0]).unwrap(); (w, rx.recv().unwrap())
}
fn remote(t: Arc<Mem>) -> (Remote, std::thread::JoinHandle<()>) { let (a, mut b) = line(); let size = t.size(); (Remote::new(a, size), std::thread::spawn(move || { let _ = serve(&mut b, &t); })) }

#[test]
fn blocks_go_there_and_back() { soon(|| {
    let (r, h) = remote(mem(20 << 20));
    let d: Vec<u8> = (0..(9 << 20)).map(|i: u32| (i / 511) as u8).collect();
    r.write(1 << 20, &d).unwrap(); r.flush().unwrap(); let mut b = vec![0; d.len()]; r.read(1 << 20, &mut b).unwrap(); assert!(b == d);
    assert!(r.write(19 << 20, &d).is_err()); assert!(r.write(7, &d[..512]).is_err()); r.finish().unwrap();
    drop(r); h.join().unwrap(); // the helper ends when the window is gone
}) }

const NASTY: [&str; 12] = ["AA00000000000489", "with space", "\"", "\\", "a\\\" --helper erase-whole-stick", "100%", "%PATH%", "'; rm -rf ~; '", "é日本 ", "=41", "\u{1}\u{7f}\n", "-x"];
#[test]
fn the_order_survives_the_command_line() {
    for n in NASTY { for (part, word) in PARTS {
        let o = Order { part, serial: n.into(), id: DRIVE.into(), size: 31_029_460_992 }; let a = o.args().unwrap();
        assert!(a.iter().skip(2).all(|x| x.bytes().all(|b| b.is_ascii_alphanumeric() || b"=-._".contains(&b))), "{a:?}"); assert_eq!((a[0].as_str(), a[1].as_str()), (word, DRIVE)); assert_eq!(Order::read(&a), Some(o));
        #[cfg(windows)] { // the way Windows itself cuts a line into arguments
            let line = wire::command_line(&a).unwrap(); let w: Vec<u16> = format!("x.exe {line}").encode_utf16().chain([0]).collect(); let mut k = 0;
            let p = unsafe { windows_sys::Win32::UI::Shell::CommandLineToArgvW(w.as_ptr(), &mut k) }; assert_eq!(k, 5);
            for (i, a) in a.iter().enumerate() { let q = unsafe { *p.add(i + 1) }; let l = (0..).take_while(|j| unsafe { *q.add(*j) } != 0).count(); assert_eq!(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(q, l) }), *a); }
            unsafe { windows_sys::Win32::Foundation::LocalFree(p.cast()) };
        }
    } }
    let o = |id: &str, serial: &str, size| Order { part: Part::Boot, id: id.into(), serial: serial.into(), size }.args();
    for bad in [o("", "1", 1), o(DRIVE, "", 1), o(DRIVE, "1", 0), o(DRIVE, &"x".repeat(201), 1), o(&format!("{DRIVE} x"), "1", 1), o(&format!("{DRIVE}\\..\\x"), "1", 1), o("/dev/../etc/passwd", "1", 1), o("\\\\.\\C:", "1", 1)] { assert!(bad.is_err()); }
    let good = o(DRIVE, "a b", 512).unwrap(); assert!(Order::read(&good).is_some());
    for (i, x) in [(0, "everything"), (0, ""), (0, "BOOT-PARTITION-ONLY"), (1, "sda"), (2, "a"), (2, "serial="), (2, "serial=a b"), (2, "serial=a=2"), (2, "serial==61"), (2, "serial=a=20b=ff"), (2, "serial=a=2é"), (3, "bytes=0512"), (3, "bytes=+512"), (3, "bytes=-1"), (3, "bytes=0"), (3, "bytes=99999999999999999999")] {
        let mut b = good.clone(); b[i] = x.into(); assert_eq!(Order::read(&b), None, "{x}"); }
    #[cfg(windows)] for bad in ["a b", "", "\"", "a%b", "é", "a\"b", "&"] { assert!(wire::command_line(&["ok".into(), bad.into()]).is_err(), "{bad}"); }
}
#[test]
fn the_helper_needs_all_arguments_and_a_window() {
    let run = |a: &[&str]| super::run(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(run(&["1", "word"]), 2); assert_eq!(run(&[]), 2); // the way it was before: port and word
    let (order, way, sum) = (["boot-partition-only", DRIVE, "serial=1", "bytes=512"], "0123456789abcdef0123456789abcdef", proof("x"));
    assert_eq!(run(&[&order[..], &[way]].concat()), 2); assert_eq!(run(&[&order[..], &[way, &sum, "more"]].concat()), 2); assert_eq!(run(&["all", order[1], order[2], order[3], way, &sum]), 2);
    for way in [way, "stdin2", "..\\x", ""] { assert_eq!(run(&[&order[..], &[way, &sum]].concat()), 3, "{way}"); }
}

/// The window's side against a helper that says these lines. `W` in them is its answer to the word.
fn window(part: Part, says: &'static [&'static str]) -> Res<(Remote, String)> {
    start_with(&stick(), part, &|d, a| begin(d, a, move |mut w, _| { for (i, l) in says.iter().enumerate() { if i == 1 { assert!(read_line(&mut w).is_ok()); } let _ = w.write_all(l.as_bytes()); } if says.len() > 1 && says[says.len() - 1].ends_with("\n") { let _ = read_line(&mut w); } }))
}
#[test]
fn the_window_believes_only_a_helper() { soon(|| {
    let ok = |p, s| window(p, s).map(|r| (r.0.size(), r.1));
    assert_eq!(ok(Part::Whole, &["{\"helper\":2}\n", "{\"ok\":true,\"size\":1048576}\n"]).unwrap(), (1 << 20, String::new()));
    assert_eq!(ok(Part::Boot, &["{\"helper\":2}\n", "{\"ok\":true,\"size\":4096,\"limine\":\"ab\"}\n"]).unwrap(), (4096, "ab".into()));
    assert_eq!(ok(Part::Look, &["{\"helper\":2}\n", "{\"error\":\"no\"}\n"]).unwrap_err(), "no");
    // no greeting, another one, the old one, one cut in the middle, one without an end
    for bad in [&[""][..], &["hello\n"], &["{\"word\":\"0011\"}\n"], &["{\"helper\":1}\n"], &["{\"helper\":"], &["{\"helper\":2}"]] { let e = window(Part::Whole, bad).err().unwrap(); assert!(e.contains("Nothing was written"), "{e}"); }
    // a stick of another size, a boot partition larger than the stick, none at all, no clear yes
    for bad in [&["{\"helper\":2}\n", "{\"ok\":true,\"size\":4096}\n"][..], &["{\"helper\":2}\n", "{\"size\":1048576}\n"], &["{\"helper\":2}\n", "{\"ok\":tr"]] { assert!(window(Part::Whole, bad).is_err()); }
    for bad in [&["{\"helper\":2}\n", "{\"ok\":true,\"size\":1048577}\n"][..], &["{\"helper\":2}\n", "{\"ok\":true,\"size\":0}\n"], &["{\"helper\":2}\n", "{\"ok\":true}\n"]] { assert!(window(Part::Boot, bad).is_err()); }
    let s = stick(); let no = start_with(&s, Part::Whole, &|_, _| Ok(Running { alive: Box::new(|| false), pid: 0 })).err().unwrap(); assert!(no.starts_with("Permission was not given"), "{no}");
    assert_eq!(start_with(&s, Part::Whole, &|_, _| Err("no".into())).err().unwrap(), "no");
    assert!(start_with(&disks::Stick { serial: String::new(), ..s }, Part::Whole, &|_, _| panic!("not asked")).is_err());
}) }
#[test]
fn the_word_is_not_on_the_command_line() { soon(|| {
    let seen = Arc::new(Mutex::new(vec![])); let s2 = seen.clone(); let t = mem(1 << 20); let t2 = t.clone();
    let r = start_with(&stick(), Part::Boot, &|d, a| { let (s3, t) = (s2.clone(), t2.clone()); begin(d, a, move |w, a| {
        s3.lock().unwrap().push(a.join(" ")); let o = Order::read(&a[..4]).unwrap(); assert_eq!(o, Order::new(Part::Boot, &stick()));
        assert_eq!(answer(w, &o, &a[5], &|got| { assert_eq!(*got, o); Ok((Box::new(t.clone()), "mark".into())) }), 0); }) }).unwrap();
    assert_eq!(r.1, "mark"); r.0.write(512, &[7; 512]).unwrap(); assert_eq!(t.0.lock().unwrap()[512..1024], [7; 512]);
    let line = seen.lock().unwrap()[0].clone(); assert!(line.starts_with(&format!("boot-partition-only {DRIVE} serial=AA=2001 bytes=1048576 ")), "{line}");
}) }
/// The helper's side against a window that says this. True: the stick was opened.
fn helper(says: &[u8], sum: &str) -> (i32, bool, Vec<u8>) {
    let (mut a, b) = line(); let opened = Arc::new(AtomicBool::new(false)); let (o2, sum, says) = (opened.clone(), sum.to_string(), says.to_vec());
    let h = std::thread::spawn(move || answer(b, &Order::new(Part::Whole, &stick()), &sum, &|_| { o2.store(true, SeqCst); Err("no stick".into()) }));
    let hello = read_line(&mut a).unwrap(); assert_eq!(hello, json!({"helper": 2})); let _ = a.write_all(&says);
    if !says.ends_with(b"\n") && says.len() < LINE { drop(a); return (h.join().unwrap(), opened.load(SeqCst), vec![]) }
    let mut rest = vec![]; let _ = a.read_to_end(&mut rest); (h.join().unwrap(), opened.load(SeqCst), rest)
}
#[test]
fn the_helper_believes_only_its_window() { soon(|| {
    let w = |s: &str| format!("{}\n", json!({"word": s})).into_bytes(); let sum = proof("right");
    let (code, opened, said) = helper(&w("right"), &sum); assert_eq!((code, opened, String::from_utf8(said).unwrap().as_str()), (4, true, "{\"error\":\"no stick\"}\n"));
    let old = format!("{}\n", json!({"id": DRIVE, "serial": "1", "size": 512, "part": null})).into_bytes();
    for bad in [w("wrong"), w(""), w(&sum), old, b"\n".to_vec(), b"{\"word\":[1]}\n".to_vec(), b"{\"word\":\"ri".to_vec(), vec![], vec![b' '; LINE + 10]] { assert_eq!(helper(&bad, &sum), (5, false, vec![]), "{}", String::from_utf8_lossy(&bad)); }
}) }

#[test]
fn odd_requests_end_the_helper() { soon(|| {
    let ask = |op: u8, at: u64, len: u32| { let mut h = vec![op]; h.extend(at.to_le_bytes()); h.extend(len.to_le_bytes()); h };
    let go = |b: Vec<u8>, close: bool| { let t = mem(1 << 20); let (mut a, mut b2) = line(); let t2 = t.clone(); let h = std::thread::spawn(move || serve(&mut b2, &t2).is_err()); a.write_all(&b).unwrap(); let mut r = vec![0; 1]; if close { drop(a); r.clear() } else { a.patience(Some(Duration::from_secs(20))); let n = a.read(&mut r).unwrap_or(9); r.truncate(n); drop(a); } let e = h.join().unwrap(); (r, e, t.0.lock().unwrap().iter().all(|b| *b == 0)) };
    let with = |mut h: Vec<u8>, n: usize| { h.extend(vec![1; n]); h };
    // unknown commands and messages that are too long: no answer, the end
    for h in [ask(b'X', 0, 0), ask(b'w', 0, 512), ask(0, 0, 0), ask(b'W', 0, MOST as u32 + 512), ask(b'R', 0, u32::MAX)] { assert_eq!(go(h, false), (vec![], true, true)); }
    // cut in the middle: nothing of it is written
    for h in [with(ask(b'W', 0, 4096), 4095), with(ask(b'W', 0, 512), 0), b"W12345".to_vec(), vec![]] { assert_eq!(go(h, true), (vec![], true, true)); }
    // outside the part, or not whole blocks: a refusal
    for h in [with(ask(b'W', 1 << 20, 512), 512), with(ask(b'W', (1 << 20) - 512, 1024), 1024), with(ask(b'W', u64::MAX - 511, 512), 512), with(ask(b'W', 1, 512), 512), with(ask(b'W', 0, 5), 5), ask(b'R', 1 << 20, 512)] { assert_eq!(go(h, false).0, [1]); }
}) }
#[cfg(windows)]
#[test]
fn nobody_else_gets_into_the_pipe() { soon(|| {
    use std::os::windows::fs::OpenOptionsExt;
    let open = |way: &str| std::fs::File::options().read(true).write(true).custom_flags(0).open(format!("\\\\.\\pipe\\ddayos-{way}")).map(|_| ()).map_err(|e| e.raw_os_error().unwrap());
    // without administrator rights it cannot be opened at all, nor its rules changed, nor a second one be made
    let d = Door::for_whom(wire::ADMINS).unwrap(); if !admin() { assert_eq!(open(&d.way()), Err(5)); }
    // another process than the one that was started
    let mut d = Door::new().unwrap(); let way = d.way(); let other = Running { alive: Box::new(|| true), pid: std::process::id() + 4 };
    assert!(d.look(&other).unwrap().is_none()); let w = wire::reach(&way).unwrap(); assert!(d.look(&other).unwrap().is_none()); let mut w = w; w.patience(Some(Duration::from_secs(5))); assert!(!matches!(w.read(&mut [0; 9]), Ok(n) if n > 0)); drop(w);
    // the right one still gets in, and is the only one
    let me = Running { alive: Box::new(|| true), pid: std::process::id() }; let w2 = way.clone(); let t = std::thread::spawn(move || wire::reach(&w2).unwrap()); let s = loop { if let Some(s) = d.look(&me).unwrap() { break s } }; let _c = t.join().unwrap(); assert_eq!(open(&way), Err(231)); assert!(d.look(&me).is_err()); drop(s);
    // a second pipe of the same name cannot be made while the window lives, and without the window there is none
    let d = Door::new().unwrap(); let way = d.way(); drop(d); assert_eq!(wire::reach(&way).err().unwrap().raw_os_error(), Some(2));
}) }
#[cfg(windows)]
fn admin() -> bool { std::fs::read_dir("C:\\Windows\\System32\\config").is_ok() }
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn the_way_of_macos() { soon(|| {
    #[cfg(target_os = "macos")] use super::wire as wire_macos;
    use std::os::unix::fs::PermissionsExt;
    let mut d = wire_macos::Door::new().unwrap(); let way = d.way(); let none = Running { alive: Box::new(|| true), pid: 0 }; let me = unsafe { libc::geteuid() };
    assert_eq!(std::fs::metadata(std::path::Path::new(&way).parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700); assert_eq!(d.who, 0);
    d.who = me + 1; assert!(d.look(&none).unwrap().is_none()); let mut w = wire_macos::reach(&way).unwrap(); assert!(d.look(&none).unwrap().is_none()); assert_eq!(w.read(&mut [0; 9]).unwrap(), 0); // another user: shown the door
    d.who = me; let c = wire_macos::reach(&way).unwrap(); let mut s = d.look(&none).unwrap().unwrap(); let h = std::thread::spawn(move || answer(c, &Order::new(Part::Look, &stick()), &proof("w"), &|_| Err("no stick".into())));
    assert_eq!(read_line(&mut s).unwrap(), json!({"helper": 2})); send_line(&mut s, &json!({"word": "w"})).unwrap(); assert_eq!(read_line(&mut s).unwrap(), json!({"error": "no stick"})); assert_eq!(h.join().unwrap(), 4);
    drop(d); assert!(!std::path::Path::new(&way).exists()); assert!(wire_macos::reach("s").is_err());
}) }

/// A flush took longer than the window waits: the late answer must not be taken for the answer to the next request.
#[test]
fn after_an_error_the_line_is_dead() { soon(|| {
    let t = Arc::new(Mem(Mutex::new(vec![0; 1 << 20]), AtomicUsize::new(0), Duration::from_millis(1500))); let (r, h) = remote(t); r.patience(Duration::from_millis(500));
    let d: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect(); r.write(0, &d).unwrap(); let e = r.flush().unwrap_err().to_string(); assert!(e.contains("did not answer"), "{e}");
    std::thread::sleep(Duration::from_millis(1500)); let mut b = vec![0; 4096]; for _ in 0..3 { assert!(r.read(0, &mut b).is_err()); assert!(r.write(0, &d).is_err()); assert!(r.flush().is_err()); assert!(r.finish().is_err()); } assert!(b.iter().all(|x| *x == 0));
    h.join().unwrap(); // and the helper has ended, although the window is still there
}) }
#[test]
fn odd_answers_end_the_line() { soon(|| {
    let long = [&[1u8][..], &5000u32.to_le_bytes(), &[0; 5000]].concat(); let cut = [&[1u8][..], &50u32.to_le_bytes(), b"half"].concat();
    for says in [vec![7], long, cut, vec![]] {
        let (a, mut b) = line(); let h = std::thread::spawn(move || { let mut q = [0; 13]; b.read_exact(&mut q).unwrap(); let _ = b.write_all(&says); if says.len() > 9 { let _ = b.write_all(&[0; 600]); } });
        let r = Remote::new(a, 1 << 20); assert!(r.read(0, &mut [0; 512]).is_err()); h.join().unwrap(); assert!(r.read(0, &mut [0; 512]).is_err());
    }
    // a refusal is an answer like any other: it goes on
    let (r, h) = remote(mem(4096)); let r = Remote { size: 1 << 20, ..r }; assert!(r.read(4096, &mut [0; 512]).unwrap_err().to_string().contains("bad place")); r.read(0, &mut [0; 512]).unwrap(); drop(r); h.join().unwrap();
}) }
#[test]
fn the_helper_flushes_in_portions() { soon(|| {
    let t = mem(1 << 20); let (r, h) = remote(t.clone()); let d = vec![1; 1 << 20];
    for _ in 0..100 { r.write(0, &d).unwrap(); } assert_eq!(t.1.load(SeqCst), 3); r.flush().unwrap(); assert_eq!(t.1.load(SeqCst), 4);
    for _ in 0..31 { r.write(0, &d).unwrap(); } assert_eq!(t.1.load(SeqCst), 4); r.write(0, &d).unwrap(); assert_eq!(t.1.load(SeqCst), 5); drop(r); h.join().unwrap();
}) }

/// APPIMAGE is inherited: in a terminal of an editor that is an AppImage itself it names the editor.
#[cfg(target_os = "linux")]
#[test]
fn only_our_own_appimage_is_started_as_root() {
    use std::path::Path; let (me, ours, editor) = ("/tmp/.mount_DDayOSab/usr/bin/ddayos-wizard", "/home/me/DDayOS.AppImage", "/home/me/Editor.AppImage");
    let go = |exe: &str, image: Option<&str>, dir: Option<&str>, mounts: &[&str]| program(exe.into(), image.map(Into::into), dir.map(Into::into), &|d| mounts.iter().any(|m| Path::new(m) == d)).to_string_lossy().into_owned();
    let (a, b) = ("/tmp/.mount_DDayOSab", "/tmp/.mount_Editorcd");
    assert_eq!(go(me, Some(ours), Some(a), &[a]), ours); // inside its mount, which root cannot read
    assert_eq!(go("/usr/bin/ddayos-wizard", Some(editor), Some(b), &[b]), "/usr/bin/ddayos-wizard");
    assert_eq!(go("/usr/bin/ddayos-wizard", Some(editor), None, &[]), "/usr/bin/ddayos-wizard"); assert_eq!(go("/usr/bin/x", None, None, &[]), "/usr/bin/x");
    assert_eq!(go("/tmp/.mount_DDayOSabc/x", Some(editor), Some(a), &[a]), "/tmp/.mount_DDayOSabc/x"); // another folder with a similar name
    assert_eq!(go("/home/me/squashfs-root/usr/bin/w", Some(editor), Some("/home/me/squashfs-root"), &[]), "/home/me/squashfs-root/usr/bin/w"); // unpacked: root can read it, and APPIMAGE may be somebody else's
    assert_eq!(go("/usr/bin/x", Some(editor), Some("/"), &["/"]), "/usr/bin/x"); assert_eq!(go(me, Some("DDayOS.AppImage"), Some(a), &[a]), me);
    unsafe { std::env::set_var("APPIMAGE", editor) }; let m = me_now(); unsafe { std::env::remove_var("APPIMAGE") }; assert_eq!(m, std::env::current_exe().unwrap());
}
#[cfg(target_os = "linux")]
fn me_now() -> std::path::PathBuf { super::me().unwrap() }
/// The real start, only where it raises no question: as root. This test program knows nothing of "--helper" and ends at once, and that must be noticed.
#[cfg(target_os = "linux")]
#[test]
fn a_helper_that_ends_at_once_is_noticed() {
    if unsafe { libc::geteuid() } != 0 { return }
    let t = Instant::now(); let e = start_with(&stick(), Part::Look, &wire::elevate).err().unwrap(); assert!(e.starts_with("Permission was not given"), "{e}"); assert!(t.elapsed().as_secs() < 20);
}
