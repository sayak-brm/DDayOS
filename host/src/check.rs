//! `ddayos --check`: read every file on the stick and compare it with SHA256SUMS. Finds damage; changes nothing.
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

pub struct Outcome { pub good: usize, pub bad: Vec<String> }

pub fn check(root: &Path, mut progress: impl FnMut(u64, u64)) -> Result<Outcome, String> {
    let list = std::fs::read_to_string(root.join("SHA256SUMS")).map_err(|e| format!("The checksum list SHA256SUMS cannot be read: {e}"))?;
    let items: Vec<(&str, &str)> = list.lines().filter_map(|l| l.split_once("  ")).collect();
    if items.is_empty() || items.iter().any(|(h, n)| h.len() != 64 || Path::new(n).is_absolute() || n.split('/').any(|p| p == "..")) { return Err("The checksum list is damaged.".into()) }
    let total: u64 = items.iter().filter_map(|(_, n)| std::fs::metadata(root.join(n)).ok()).map(|m| m.len()).sum();
    let (mut done, mut shown) = (0u64, 0u64);
    let mut out = Outcome { good: 0, bad: vec![] };
    let mut buf = vec![0u8; 4 << 20];
    for (want, name) in items {
        let mut one = || -> std::io::Result<String> {
            let mut f = std::fs::File::open(root.join(name))?;
            let mut h = Sha256::new();
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 { break }
                h.update(&buf[..n]);
                done += n as u64;
                if done - shown > 512 << 20 { shown = done; progress(done, total) }
            }
            Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
        };
        match one() { Ok(h) if h == want => out.good += 1, Ok(_) => out.bad.push(format!("{name}: damaged")), Err(e) => out.bad.push(format!("{name}: {e}")) }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_damage() {
        let d = std::env::temp_dir().join(format!("ddayos-check-test-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a")).unwrap();
        for n in ["a/x", "y", "z"] { std::fs::write(d.join(n), "abc").unwrap(); }
        let h = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        std::fs::write(d.join("SHA256SUMS"), format!("{h}  a/x\n{h}  y\n{h}  z\n")).unwrap();
        assert_eq!(super::check(&d, |_, _| ()).unwrap().good, 3);
        std::fs::write(d.join("y"), "abd").unwrap();
        std::fs::remove_file(d.join("z")).unwrap();
        let r = super::check(&d, |_, _| ()).unwrap();
        assert_eq!((r.good, r.bad.len()), (1, 2));
        std::fs::write(d.join("SHA256SUMS"), format!("{h}  ../../etc/passwd\n")).unwrap();
        assert!(super::check(&d, |_, _| ()).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
