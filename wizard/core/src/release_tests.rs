//! The signed files are in tests/signed/, made by tests/make-signed.sh with test keys that no longer exist.
//! Names: r1-5 is release number 5, signed by release key 1. n1 is key notice 1 (release key 2), n2 is notice 2 (release key 3).
use super::*;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;

fn at(name: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/signed").join(name) }
fn file(name: &str) -> String { fs::read_to_string(at(name)).unwrap() }
fn public(name: &str) -> String { bare(&file(&format!("{name}.pub"))).to_string() }
/// A wizard with release key 1 and backup key 1, as it came with release 3.
fn wizard() -> Trust { Trust { key: Key { notice: 0, key: public("release1") }, backup: public("backup1"), least: 3 } }
struct Pc { dir: PathBuf, net: Net }
impl Drop for Pc { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }
impl Pc {
    fn new() -> Pc { let dir = std::env::temp_dir().join(format!("ddwiz-seen-{}", crate::hex(&crate::random::<6>()))); fs::create_dir_all(&dir).unwrap(); Pc { dir, net: Net::new() } }
    fn settings(&self) -> PathBuf { self.dir.join("settings") }
    fn copies(&self) -> [PathBuf; 2] { ["releases.json", "releases-copy.json"].map(|f| self.settings().join(f)) }
    /// A folder with a release and, unless empty, a notice.
    fn base(&self, list: &str, notice: &str) -> PathBuf {
        let d = self.dir.join(format!("base-{}", crate::hex(&crate::random::<4>()))); fs::create_dir_all(&d).unwrap();
        for (n, to) in [(list, "release.json"), (notice, "keys.json")] { if !n.is_empty() { for e in ["", ".minisig"] { fs::copy(at(&format!("{n}.json{e}")), d.join(format!("{to}{e}"))).unwrap(); } } }
        d
    }
    fn go(&self, base: PathBuf, t: &Trust, older: bool) -> Res<Release> { load_as(&self.net, &Base::Dir(base), Some(&self.settings()), &Options { key: None, allow_older: older }, t) }
    fn load(&self, list: &str, notice: &str) -> Res<Release> { self.go(self.base(list, notice), &wizard(), false) }
    /// Is this what the wizard does? Ok: the number of the release.
    #[track_caller] fn takes(&self, list: &str, notice: &str) -> Release { self.load(list, notice).unwrap_or_else(|e| panic!("{list} {notice}: {e}")) }
    #[track_caller] fn refuses(&self, list: &str, notice: &str, why: &str) { let e = self.load(list, notice).map(|r| r.version).unwrap_err(); assert!(e.contains(why), "{list} {notice}: {e}"); }
}

// ---- what is in the project
#[test]
fn the_keys_in_the_project_can_be_read() {
    key_in(KEY).unwrap();
    // what minisign 2.0 makes without -E begins with U0; anything of another kind must not pass
    assert!(key_in("untrusted comment: x\nU0RZDBUINJ2lZksMU8roWeRxp4jg4C5RYpsdQgPuzsrUps0DUs78YiRu").is_err());
    if !bare(BACKUP).is_empty() { key_in(BACKUP).unwrap(); assert_ne!(bare(BACKUP), bare(KEY)); }
    let t = Trust::built_in().unwrap(); assert!(t.least > 0);
    // after a change of the key: the notice lies in the project, and says the same as the key and the number in the wizard
    let n = |e: &str| fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(format!("keys.json{e}")));
    match (n(""), n(".minisig")) {
        (Ok(b), Ok(sig)) => { let n: Notice = serde_json::from_slice(&b).unwrap(); assert_eq!(n.key(), t.key, "release-key.pub or release-numbers.json does not fit to keys.json");
            // with a newer backup key the old signature stays, for old wizards
            if let Err(e) = Notice::read(&b, &String::from_utf8_lossy(&sig), BACKUP) { println!("NOTE: keys.json is not signed with the backup key in the project: {e}"); } }
        (Err(_), Err(_)) => assert_eq!(t.key.notice, 0, "keys.json is missing"),
        _ => panic!("keys.json and keys.json.minisig belong together"),
    }
}
#[test]
fn todays_build_without_a_backup_key_works_and_says_so() {
    let pc = Pc::new(); let t = Trust { backup: String::new(), ..wizard() };
    let r = pc.go(pc.base("r1-5", ""), &t, false).unwrap(); assert!(r.notes.len() == 1 && r.notes[0].contains("without a backup key"), "{:?}", r.notes);
    assert!(pc.go(pc.base("r1-5", "n1"), &t, false).unwrap_err().contains("keys.json"));
}

// ---- the list
#[test]
fn only_the_signed_list_is_taken() {
    let (list, sig, key) = (file("r1-5.json"), file("r1-5.json.minisig"), public("release1"));
    let r = read(list.as_bytes(), &sig, &key).unwrap(); assert_eq!((r.version.as_str(), r.serial, r.made.as_str()), ("0.5.0", 5, "2099-03-01"));
    assert!(read(list.replace("0.5", "0.6").as_bytes(), &sig, &key).unwrap_err().contains("not signed"));
    assert!(read(list.as_bytes(), &sig, KEY).is_err()); assert!(read(list.as_bytes(), "", &key).is_err()); assert!(read(list.as_bytes(), &sig, "untrusted comment: nothing").is_err());
    for (n, why) in [("r1-zero", "wrong number"), ("r1-over", "wrong number"), ("r1-day", "wrong number or date"), ("r1-format2", "newer wizard")] { assert!(read(file(&format!("{n}.json")).as_bytes(), &file(&format!("{n}.json.minisig")), &key).unwrap_err().contains(why), "{n}"); }
}
#[test]
fn there_is_no_way_back() {
    let pc = Pc::new(); let r = pc.takes("r1-3", ""); assert_eq!((r.serial, r.notes.len(), r.key.notice), (3, 0, 0)); // number 3 is the one the wizard came with
    pc.takes("r1-5", ""); pc.takes("r1-5", ""); // the same number is fine
    pc.refuses("r1-3", "", "older than one already used on this PC"); let e = pc.load("r1-3", "").unwrap_err(); assert!(e.contains("2099-01-01") && e.contains("2099-03-01") && e.contains("--allow-older"), "{e}");
    let r = pc.go(pc.base("r1-3", ""), &wizard(), true).unwrap(); assert!(r.serial == 3 && r.notes[0].contains("because of --allow-older"));
    pc.refuses("r1-3", "", "older"); // once on purpose is not for ever
}
#[test]
fn a_release_older_than_the_wizard() {
    let pc = Pc::new(); let t = Trust { least: 6, ..wizard() };
    assert!(pc.go(pc.base("r1-5", ""), &t, false).unwrap_err().contains("older than this wizard")); assert!(!pc.settings().exists());
    assert_eq!(pc.go(pc.base("r1-5", ""), &t, true).unwrap().serial, 5);
}
#[test]
fn more_than_a_year_old_is_only_said() {
    let pc = Pc::new(); let r = pc.takes("r1-5-old", ""); assert!(r.notes.len() == 1 && r.notes[0].contains("2020-03-01"));
    for (m, t, o) in [("2027-01-15", "2028-01-15", false), ("2027-01-15", "2028-01-16", true), ("2028-02-29", "2029-03-01", true), ("2099-01-01", "1980-01-01", false), ("9999-12-31", "2027-01-01", false)] { assert_eq!(over_a_year(m, t), o, "{m} {t}"); }
}
#[test]
fn a_key_of_ones_own_has_its_own_memory() {
    let pc = Pc::new(); pc.takes("r1-5", "");
    let own = |list: &str, notice: &str| load_as(&pc.net, &Base::Dir(pc.base(list, notice)), Some(&pc.settings()), &Options { key: Some(file("release2.pub")), allow_older: false }, &wizard());
    assert_eq!(own("r2-4", "").unwrap().serial, 4); assert!(own("r1-5", "").is_err()); // 4 is under another key than 5
    assert_eq!(own("r2-6", "n1-by-release").unwrap().serial, 6); assert!(own("r2-4", "").unwrap_err().contains("already used")); // notices do not concern it
    assert!(pc.settings().join("releases.json").exists()); pc.takes("r1-5", "");
}

// ---- another key
#[test]
fn a_new_key_replaces_the_old_one() {
    let pc = Pc::new(); pc.takes("r1-5", ""); pc.refuses("r2-6", "", "not signed");
    let r = pc.takes("r2-6", "n1"); assert_eq!((r.serial, r.key.notice, r.key.key.as_str()), (6, 1, public("release2").as_str())); assert!(r.notes.iter().any(|n| n.contains("new key since 2027-06-01") && n.contains("A test.")));
    assert!(pc.takes("r2-6", "n1").notes.is_empty()); // said once
    pc.takes("r2-6", ""); // the notice is remembered: taking it away does not help anybody
    pc.refuses("r1-5", "", "not signed"); pc.refuses("r1-5", "n1", "not signed"); assert!(pc.go(pc.base("r1-huge", ""), &wizard(), true).is_err()); // not even with --allow-older
    let r = pc.takes("r3-7", "n2"); assert_eq!(r.key.notice, 2); pc.refuses("r2-6", "n1", "number 1, and number 2 is already known"); pc.refuses("r2-6", "", "not signed");
}
#[test]
fn a_notice_counts_even_if_the_list_with_it_is_refused() { let pc = Pc::new(); pc.refuses("r1-5", "n1", "not signed"); pc.refuses("r1-5", "", "not signed"); pc.takes("r2-6", ""); }
#[test]
fn a_huge_number_of_a_thief_ends_with_the_key() {
    let pc = Pc::new(); pc.takes("r1-huge", ""); pc.refuses("r1-5", "", "older"); // that is the harm a thief can do
    assert_eq!(pc.takes("r2-4", "n1").serial, 4); pc.takes("r2-6", "n1"); pc.refuses("r2-4", "n1", "older");
}
#[test]
fn wrong_notices_stop_everything() {
    let pc = Pc::new();
    for n in ["n1-by-release", "n1-by-backup2", "n1-format2", "n1-newkind", "n1-is-backup", "n0"] { for l in ["r1-5", "r2-6"] { pc.refuses(l, n, "the old key is not tried"); } }
    assert!(!pc.settings().exists()); // none of them was remembered
    let b = pc.base("r1-5", "n1"); fs::write(b.join("keys.json"), file("n1.json").replace("A test", "a test")).unwrap(); assert!(pc.go(b.clone(), &wizard(), false).unwrap_err().contains("right key"));
    fs::write(b.join("keys.json"), "").unwrap(); assert!(pc.go(b.clone(), &wizard(), false).is_err());
    fs::remove_file(b.join("keys.json.minisig")).unwrap(); assert!(pc.go(b.clone(), &wizard(), false).unwrap_err().contains("no signature"));
    fs::remove_file(b.join("keys.json")).unwrap(); fs::create_dir(b.join("keys.json")).unwrap(); assert!(pc.go(b, &wizard(), false).unwrap_err().contains("Could not find out")); // there, but it cannot be read
    pc.takes("r2-6", "n1"); pc.refuses("r3-7", "n1-other", "two different ones"); pc.takes("r2-6", "n1");
}
/// A server that holds the notice back, or does not have one.
#[test]
fn only_not_found_means_no_notice() {
    let pc = Pc::new(); let (list, sig) = (file("r1-5.json"), file("r1-5.json.minisig"));
    let serve = move |code: &'static str| { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let u = format!("http://{}", l.local_addr().unwrap()); let (list, sig) = (list.clone(), sig.clone());
        std::thread::spawn(move || for mut s in l.incoming().flatten() { let mut b = [0u8; 4096]; let k = s.read(&mut b).unwrap_or(0); let q = String::from_utf8_lossy(&b[..k]).into_owned(); let (c, d) = if q.contains("/keys.json") { (code, "") } else if q.contains(".minisig") { ("200", sig.as_str()) } else { ("200", list.as_str()) }; let _ = s.write_all(format!("HTTP/1.1 {c} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{d}", d.len()).as_bytes()); });
        load_as(&pc.net, &Base::Url(u), Some(&pc.settings()), &Options::default(), &wizard()) };
    assert_eq!(serve("404").unwrap().serial, 5); assert!(serve("403").unwrap_err().contains("Could not find out whether"));
}

// ---- wizards of different age on one PC
#[test]
fn an_older_wizard_learns_from_a_newer_one() {
    let pc = Pc::new(); let new = Trust { key: Key { notice: 1, key: public("release2") }, backup: public("backup1"), least: 6 };
    pc.takes("r1-5", ""); assert_eq!(pc.go(pc.base("r2-6", "n1"), &new, false).unwrap().serial, 6);
    pc.takes("r2-6", ""); pc.refuses("r1-5", "", "not signed"); pc.refuses("r2-4", "", "older"); // the new one kept the notice for it, although it had it built in
}
#[test]
fn a_new_backup_key_locks_nobody_out() {
    // key 1 was lost, and later the backup key too: the newest wizard has backup key 2, the notice in the releases is signed with backup key 1
    let pc = Pc::new(); let new = Trust { key: Key { notice: 1, key: public("release2") }, backup: public("backup2"), least: 6 };
    assert_eq!(pc.go(pc.base("r2-6", "n1"), &new, false).unwrap().serial, 6); pc.takes("r2-6", "n1"); // both wizards take it
    assert!(pc.go(pc.base("r2-6", "n1-other"), &new, false).is_err()); // but only the notice it knows already
    assert_eq!(pc.go(pc.base("r3-7", "n2-by-backup2"), &new, false).unwrap().key.notice, 2); assert!(pc.go(pc.base("r2-6", "n1"), &new, false).is_err());
    pc.refuses("r3-7", "n2-by-backup2", "newest wizard"); pc.takes("r2-6", "n1"); // the old one has to be replaced, and its own memory is still whole
}

// ---- the memory on the PC
#[test]
fn one_broken_copy_costs_nothing() {
    let pc = Pc::new(); pc.takes("r2-6", "n1"); let whole = fs::read(&pc.copies()[0]).unwrap(); assert_eq!(whole, fs::read(&pc.copies()[1]).unwrap());
    for i in 0..2 { for damage in ["cut", "flip", "gone", "empty"] {
        let f = &pc.copies()[i]; let mut b = whole.clone(); match damage { "cut" => b.truncate(b.len() / 2), "flip" => { let p = b.iter().position(|c| *c == b'6').unwrap(); b[p] = b'9' } _ => b.clear() } if damage == "gone" { fs::remove_file(f).unwrap() } else { fs::write(f, b).unwrap() }
        pc.refuses("r2-4", "", "older"); assert!(pc.takes("r2-6", "").notes.is_empty(), "{damage}"); assert_eq!(fs::read(f).unwrap(), whole); // and it is mended
    } }
    assert_eq!(fs::read_dir(pc.settings()).unwrap().count(), 2); // no temporary files are left
}
#[test]
fn two_broken_copies_are_said_and_lock_nobody_out() {
    use sha2::{Digest, Sha256}; let sum = |b: &str| format!("{b}\n{}\n", crate::hex(&Sha256::digest(b)));
    let (k1, k2) = (public("release1"), public("backup1")); let n = |text: &str, sig: &str| format!(r#"{{"format":1,"releases":{{}},"notices":{{"{k2}":{{"notice":{},"signature":{}}}}}}}"#, serde_json::to_string(text).unwrap(), serde_json::to_string(sig).unwrap());
    let r = |v: &str| sum(&format!(r#"{{"format":1,"releases":{{{v}}},"notices":{{}}}}"#));
    let bad = [String::new(), "\n".into(), "null".into(), "\u{0}".repeat(5000), "x".repeat(2 << 20), "[".repeat(100_000), sum(&"[".repeat(100_000)), sum("null"), sum("{}"), sum(r#"{"format":"1"}"#), r("").replace(":1", ":2"),
        r(&format!(r#""{k1}":{{"serial":18446744073709551615,"made":"2099-01-01"}}"#)), r(&format!(r#""{k1}":{{"serial":-1,"made":"2099-01-01"}}"#)), r(&format!(r#""{k1}":{{"serial":9,"made":"é9-01-01x"}}"#)), r(r#""no key":{"serial":9,"made":"2099-01-01"}"#),
        // a notice nobody has signed must never bring in a key
        sum(&n(&file("n1.json"), &file("n1-by-release.json.minisig"))), sum(&n(&file("n1.json"), "")), sum(&n(&file("n1-by-backup2.json"), &file("n1-by-backup2.json.minisig")))];
    for b in &bad {
        let pc = Pc::new(); pc.takes("r1-5", ""); for f in pc.copies() { fs::write(f, b).unwrap(); }
        let x = pc.takes("r1-3", ""); assert!(x.notes.len() == 1 && x.notes[0].contains("is damaged"), "{:?} {:?}", &b[..b.len().min(80)], x.notes); assert_eq!(x.key.key, k1);
        assert!(pc.takes("r1-5", "").notes.is_empty()); pc.refuses("r1-3", "", "older"); // it remembers again
    }
}
#[test]
fn a_memory_of_a_later_wizard_is_left_alone() {
    use sha2::{Digest, Sha256}; let pc = Pc::new(); fs::create_dir_all(pc.settings()).unwrap(); let b = r#"{"format":2,"new":true}"#; let t = format!("{b}\n{}\n", crate::hex(&Sha256::digest(b))); fs::write(&pc.copies()[0], &t).unwrap();
    assert!(pc.takes("r1-5", "").notes[0].contains("newer wizard")); assert_eq!(fs::read_to_string(&pc.copies()[0]).unwrap(), t); assert!(!pc.copies()[1].exists());
}
#[test]
fn a_pc_that_cannot_remember_still_works() {
    let pc = Pc::new(); fs::write(pc.settings(), "a file where the folder should be").unwrap(); let r = pc.takes("r1-5", ""); assert!(r.notes.iter().any(|n| n.contains("could not remember")), "{:?}", r.notes);
    let r = load_as(&pc.net, &Base::Dir(pc.base("r1-5", "")), None, &Options::default(), &wizard()).unwrap(); assert!(r.notes.len() == 1 && r.notes[0].contains("no place"));
}
#[test]
fn two_wizards_at_once() {
    let pc = Pc::new(); std::thread::scope(|s| { for i in 0..8 { let pc = &pc; s.spawn(move || for _ in 0..5 { pc.go(pc.base(if i % 2 == 0 { "r1-5" } else { "r1-huge" }, ""), &wizard(), true).unwrap(); }); } });
    let mut notes = vec![]; let m = Memory::open(Some(&pc.settings()), &mut notes); assert!(notes.is_empty(), "{notes:?}"); assert!(m.seen(&public("release1")).is_some()); assert_eq!(fs::read_dir(pc.settings()).unwrap().count(), 2);
}
