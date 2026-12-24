//! The signed list of a release: what it contains, how large it is and which checksums it must have.
use crate::{Res, text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Made with minisign by the project owner. While this is the test key, the wizard says so in its window.
pub const KEY: &str = include_str!("../../release-key.pub");
pub fn is_test_key() -> bool { KEY.contains("TEST KEY") }

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Part { pub name: String, pub size: u64, pub sha256: String }
/// One zstd file, cut into parts because GitHub takes at most 2 GiB each.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Blob { pub parts: Vec<Part>, pub raw_size: u64, pub raw_sha256: String }
impl Blob { pub fn size(&self) -> u64 { self.parts.iter().map(|p| p.size).sum() } }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Item {
    pub id: String, pub title: String, pub group: String, pub size: u64, pub sha256: String, pub url: String, pub dest: String, pub licence: String, pub version: String,
    /// No clear licence: for private use, not to be passed on.
    #[serde(default)] pub private: bool,
    /// The publisher sometimes refuses downloads by a program: go on without it.
    #[serde(default)] pub optional: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Group { pub id: String, pub title: String, pub note: String }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Preset { pub id: String, pub title: String, pub note: String, pub stick_gb: u64, pub saved_mib: u64, pub zoom: u8, pub items: Vec<String> }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Region { pub name: String, pub continent: String, #[serde(default)] pub mb: u64, pub cells: BTreeMap<String, Vec<i32>> }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Limine { pub mbr: String, pub stage2: String, pub stage2_at: u64 }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Release {
    pub format: u32, pub version: String, pub boot: Blob, pub boot_mib: u64, /// where the one sector with the menu choice lies in the boot partition
    pub bootmenu_at: u64, pub limine: Limine, pub pack: Blob, pub groups: Vec<Group>, pub items: Vec<Item>, pub presets: Vec<Preset>, pub regions: BTreeMap<String, Region>,
    /// Address of a map build, with {date} in it.
    pub maps: String, pub world_mb: u64,
}

/// The key in the text of a .pub file. Only the older kind of minisign (Ed25519, begins with RW) can be read.
fn key_in(text_of_file: &str) -> Res<minisign_verify::PublicKey> {
    let line = text_of_file.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("untrusted comment")).ok_or("This wizard was built without a key.")?;
    minisign_verify::PublicKey::from_base64(line).map_err(text("The key in this wizard is damaged"))
}

pub fn read(list: &[u8], signature: &str, key: &str) -> Res<Release> {
    let key = key_in(key)?;
    let sig = minisign_verify::Signature::decode(signature).map_err(text("The signature of the release list is damaged"))?;
    key.verify(list, &sig, false).map_err(|_| "The release list is not signed by the DDayOS project. Nothing from it is used.".to_string())?;
    let r: Release = serde_json::from_slice(list).map_err(text("The release list cannot be read"))?;
    if r.format != 1 { return Err("This release needs a newer wizard. Get it from the project page.".into()) }
    let ok = |s: &str| !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c));
    if !r.boot.parts.iter().chain(&r.pack.parts).all(|p| ok(&p.name)) || r.bootmenu_at % 512 != 0 { return Err("The release list has an odd entry.".into()) }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    // made with minisign and a throwaway key, for this test only
    const LIST: &str = include_str!("../tests/list.json"); const SIG: &str = include_str!("../tests/list.json.minisig"); const PUB: &str = include_str!("../tests/list.pub");
    #[test]
    fn the_key_in_the_project_can_be_read() {
        key_in(KEY).unwrap();
        // what minisign 2.0 makes without -E begins with U0; anything of another kind must not pass
        assert!(key_in("untrusted comment: x\nU0RZDBUINJ2lZksMU8roWeRxp4jg4C5RYpsdQgPuzsrUps0DUs78YiRu").is_err());
    }
    #[test]
    fn only_the_signed_list_is_taken() {
        let r = read(LIST.as_bytes(), SIG, PUB).unwrap(); assert_eq!(r.version, "test");
        assert!(read(LIST.replace("test", "tesT").as_bytes(), SIG, PUB).unwrap_err().contains("not signed"));
        assert!(read(LIST.as_bytes(), SIG, KEY).is_err()); assert!(read(LIST.as_bytes(), "", PUB).is_err()); assert!(read(LIST.as_bytes(), SIG, "untrusted comment: nothing").is_err());
    }
}
