//! Keys on disk: one standard age file, encrypted with a passphrase. Opens with the normal `age` tool too.
use serde::{Deserialize, Serialize};
use std::path::Path;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Service {
    pub name: String,
    /// Address the key belongs to. The key is never sent anywhere else.
    pub base: String,
    pub model: String,
    pub key: String,
    #[serde(default)]
    pub lan_http: bool,
}

pub fn check_passphrase(p: &str) -> Result<(), String> {
    if p.chars().count() < 12 { return Err("Use at least 12 characters. Four or more random words work well.".into()) }
    let e = zxcvbn::zxcvbn(p, &["ddayos", "dday", "offline", "vault"]);
    if e.guesses_log10() < 12.0 { return Err("This passphrase is too easy to guess. Use four or more random words.".into()) }
    Ok(())
}

pub fn save(path: &Path, pass: &str, services: &[Service]) -> Result<(), String> {
    check_passphrase(pass)?;
    save_with(path, pass, services, 18)
}

fn save_with(path: &Path, pass: &str, services: &[Service], work: u8) -> Result<(), String> {
    let plain = Zeroizing::new(serde_json::to_vec(services).map_err(|e| e.to_string())?);
    let mut to = age::scrypt::Recipient::new(age::secrecy::SecretString::from(pass.to_owned()));
    to.set_work_factor(work);
    let sealed = age::encrypt(&to, &plain).map_err(|e| e.to_string())?;
    // Write beside the old file, then swap, so a pulled stick cannot leave a half-written vault.
    let tmp = path.with_extension("age.new");
    let w = || -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&sealed)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    };
    w().map_err(|e| format!("Could not save the vault: {e}"))
}

pub fn open(path: &Path, pass: &str) -> Result<Vec<Service>, String> {
    let sealed = std::fs::read(path).map_err(|e| format!("Could not read the vault: {e}"))?;
    if sealed.len() > 1 << 20 { return Err("The vault file is too large.".into()) }
    let mut id = age::scrypt::Identity::new(age::secrecy::SecretString::from(pass.to_owned()));
    id.set_max_work_factor(20);
    let plain = Zeroizing::new(age::decrypt(&id, &sealed).map_err(|e| match e {
        age::DecryptError::DecryptionFailed | age::DecryptError::KeyDecryptionFailed => "Wrong passphrase, or the vault is damaged.".to_string(),
        e => format!("Could not open the vault: {e}"),
    })?);
    serde_json::from_slice(&plain).map_err(|_| "The vault opened but its contents are damaged.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_wrong_passphrase() {
        let p = std::env::temp_dir().join(format!("ddayos-vault-test-{}.age", std::process::id()));
        let s = vec![Service { name: "a".into(), base: "https://x.example/v1".into(), model: "m".into(), key: "MARKER-KEY-123".into(), lan_http: false }];
        save_with(&p, "correct horse battery staple zebra", &s, 10).unwrap();
        let raw = std::fs::read(&p).unwrap();
        assert!(raw.starts_with(b"age-encryption.org/v1\n-> scrypt "));
        assert!(!raw.windows(6).any(|w| w == b"MARKER"));
        assert_eq!(open(&p, "correct horse battery staple zebra").unwrap()[0].key, "MARKER-KEY-123");
        assert!(open(&p, "wrong").is_err());
        let mut bad = raw.clone();
        let n = bad.len() - 3;
        bad[n] ^= 1;
        std::fs::write(&p, bad).unwrap();
        assert!(open(&p, "correct horse battery staple zebra").is_err());
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn weak_passphrases_are_refused() {
        for p in ["short", "passwordpassword", "123456789012", "ddayosddayos", "aaaaaaaaaaaaaaaa"] { assert!(check_passphrase(p).is_err(), "{p}") }
        check_passphrase("maple-orbit-tundra-violin-9").unwrap();
    }
}
