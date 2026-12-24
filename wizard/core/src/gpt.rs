//! The partition table (GPT), with the same partitions as image/make-stick.sh.
use crate::Res;
use crate::target::Target;
pub const MIB: u64 = 1 << 20;
const DATA: &str = "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7";
const EFI: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
const BIOS: &str = "21686148-6449-6e6f-744e-656564454649";
const LUKS: &str = "ca7d7ccb-63ed-4c53-861c-1742536059cc";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts { pub data: (u64, u64), pub boot: (u64, u64), pub saved: (u64, u64) } // start and length in bytes

/// Data first, then boot, then the saved area; everything on MiB borders, one MiB free at each end.
pub fn divide(disk: u64, boot: u64, saved: u64) -> Option<Parts> {
    let end = disk / MIB * MIB - MIB;
    let data = end.checked_sub(MIB + boot + saved)? / MIB * MIB;
    (data >= 64 * MIB).then_some(Parts { data: (MIB, data), boot: (MIB + data, boot), saved: (MIB + data + boot, saved) })
}

fn guid(s: &str) -> [u8; 16] {
    let h: Vec<u8> = s.replace('-', "").as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()).collect();
    let mut g: [u8; 16] = h.try_into().unwrap();
    g[..4].reverse(); g[4..6].reverse(); g[6..8].reverse();
    g
}

pub fn crc32(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }))
}

/// The first 34 sectors and the last 33. `ids`: random numbers for the disk and the four partitions. `code`: Limine's first part for PCs without UEFI, or nothing.
pub fn build(disk: u64, p: &Parts, mut ids: [[u8; 16]; 5], code: &[u8]) -> (Vec<u8>, Vec<u8>) {
    for i in &mut ids { i[7] = i[7] & 0x0f | 0x40; i[8] = i[8] & 0x3f | 0x80; }
    let last = disk / 512 - 1;
    let mut table = vec![0u8; 128 * 128];
    // Bits 62 and 63 on the saved area: Windows hides it and gives it no letter, so it does not offer to format it.
    for (n, (kind, (start, len), flags, name)) in [(DATA, p.data, 0u64, "ddayos-data"), (EFI, p.boot, 0, "ddayos-boot"), (LUKS, p.saved, 3 << 62, "ddayos-saved"), (BIOS, (34 * 512, 2014 * 512), 3 << 62, "ddayos-bios")].into_iter().enumerate() {
        let e = &mut table[n * 128..][..128];
        e[..16].copy_from_slice(&guid(kind)); e[16..32].copy_from_slice(&ids[n + 1]);
        e[32..40].copy_from_slice(&(start / 512).to_le_bytes()); e[40..48].copy_from_slice(&((start + len) / 512 - 1).to_le_bytes()); e[48..56].copy_from_slice(&flags.to_le_bytes());
        for (i, c) in name.encode_utf16().enumerate() { e[56 + 2 * i..][..2].copy_from_slice(&c.to_le_bytes()); }
    }
    let head = |me: u64, other: u64, entries: u64| {
        let mut h = [0u8; 512];
        h[..8].copy_from_slice(b"EFI PART"); h[8..12].copy_from_slice(&0x10000u32.to_le_bytes()); h[12..16].copy_from_slice(&92u32.to_le_bytes());
        h[24..32].copy_from_slice(&me.to_le_bytes()); h[32..40].copy_from_slice(&other.to_le_bytes()); h[40..48].copy_from_slice(&34u64.to_le_bytes()); h[48..56].copy_from_slice(&(last - 33).to_le_bytes());
        h[56..72].copy_from_slice(&ids[0]); h[72..80].copy_from_slice(&entries.to_le_bytes()); h[80..84].copy_from_slice(&128u32.to_le_bytes()); h[84..88].copy_from_slice(&128u32.to_le_bytes()); h[88..92].copy_from_slice(&crc32(&table).to_le_bytes());
        let c = crc32(&h[..92]); h[16..20].copy_from_slice(&c.to_le_bytes());
        h
    };
    let mut first = vec![0u8; 512];
    let n = code.len().min(440); first[..n].copy_from_slice(&code[..n]);
    first[446..462].copy_from_slice(&[0, 0, 2, 0, 0xEE, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 0, 0, 0, 0]);
    first[458..462].copy_from_slice(&(last.min(u32::MAX as u64) as u32).to_le_bytes()); first[510] = 0x55; first[511] = 0xAA;
    first.extend(head(1, last, 2)); first.extend(&table);
    table.extend(head(last, 1, last - 32));
    (first, table)
}

/// Start and length of the boot partition of a finished stick. The table on the stick is untrusted: everything must be exactly as
/// `build` or image/make-stick.sh makes it, or the answer is no.
pub fn boot_part(t: &dyn Target) -> Res<(u64, u64)> {
    let no = |why: &str| format!("This stick is not divided as DDayOS does it ({why}). Its boot partition was not touched.");
    let mut b = vec![0u8; 64 * 512]; if t.size() < 64 * MIB { return Err(no("too small")) }
    t.read(0, &mut b).map_err(|e| format!("Reading from the stick failed: {e}"))?;
    let n8 = |at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap()); let n4 = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let mut h = b[512..604].to_vec(); h[16..20].fill(0);
    let sectors = t.size() / 512;
    if &b[512..520] != b"EFI PART" || n4(524) != 92 || n4(528) != crc32(&h) || n8(536) != 1 || n8(584) != 2 || n4(592) != 128 || n4(596) != 128 { return Err(no("no valid table")) }
    let table = &b[1024..1024 + 128 * 128];
    if n4(600) != crc32(table) { return Err(no("the table is damaged")) }
    let mut parts = vec![];
    for e in table.chunks(128).filter(|e| e[..16].iter().any(|x| *x != 0)) {
        let at = |k: usize| u64::from_le_bytes(e[k..k + 8].try_into().unwrap());
        let name = String::from_utf16_lossy(&e[56..128].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>());
        let (first, last) = (at(32), at(40));
        if first < 34 || last < first || last >= sectors - 33 { return Err(no("a partition lies outside the stick")) }
        parts.push((name, e[..16].to_vec(), first, last));
    }
    parts.sort_by_key(|p| p.2);
    if parts.windows(2).any(|w| w[1].2 <= w[0].3) { return Err(no("partitions overlap")) }
    let names: Vec<&str> = parts.iter().map(|p| p.0.as_str()).filter(|n| *n != "ddayos-bios").collect();
    if names != ["ddayos-data", "ddayos-boot", "ddayos-saved"] { return Err(no("other partitions")) }
    let p = parts.iter().find(|p| p.0 == "ddayos-boot").unwrap();
    let (start, len) = (p.2 * 512, (p.3 - p.2 + 1) * 512);
    if p.1 != guid(EFI) || start % MIB != 0 || len % MIB != 0 || len > 16 << 30 { return Err(no("an odd boot partition")) }
    Ok((start, len))
}
/// A checksum of the first part of Limine for PCs without UEFI: 440 bytes of the first sector, and what lies between the table and the first partition.
pub fn limine_mark(mbr: &[u8], stage2: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let n = stage2.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
    let mut m = mbr.to_vec(); m.resize(440, 0);
    crate::hex(&Sha256::new().chain_update(&m).chain_update(&stage2[..n]).finalize())
}
/// The same, read from a stick.
pub fn limine_on(t: &dyn Target) -> std::io::Result<String> { let mut b = vec![0u8; MIB as usize]; t.read(0, &mut b)?; Ok(limine_mark(&b[..440], &b[34 * 512..2048 * 512])) }

#[cfg(test)]
mod tests {
    use super::*;
    /// A small finished stick in memory, only its table.
    pub struct Mem(pub std::sync::Mutex<Vec<u8>>);
    impl Target for Mem {
        fn size(&self) -> u64 { self.0.lock().unwrap().len() as u64 }
        fn read(&self, at: u64, b: &mut [u8]) -> std::io::Result<()> { b.copy_from_slice(&self.0.lock().unwrap()[at as usize..][..b.len()]); Ok(()) }
        fn write(&self, at: u64, b: &[u8]) -> std::io::Result<()> { self.0.lock().unwrap()[at as usize..][..b.len()].copy_from_slice(b); Ok(()) }
        fn flush(&self) -> std::io::Result<()> { Ok(()) }
        fn finish(&self) -> std::io::Result<()> { Ok(()) }
    }
    #[test]
    fn only_our_own_table_gives_a_boot_partition() {
        let size = 200 * MIB; let p = divide(size, 16 * MIB, 8 * MIB).unwrap(); let (a, z) = build(size, &p, [[7; 16]; 5], &[]);
        // `f` changes the table; the checksums are made right again, as an attacker would do it
        let with = |f: &dyn Fn(&mut [u8]), fix: bool| { let mut v = vec![0u8; size as usize]; v[..a.len()].copy_from_slice(&a); let n = v.len() - z.len(); v[n..].copy_from_slice(&z); f(&mut v[1024..1024 + 128 * 128]);
            if fix { let c = crc32(&v[1024..1024 + 128 * 128]); v[600..604].copy_from_slice(&c.to_le_bytes()); v[528..532].fill(0); let c = crc32(&v[512..604]); v[528..532].copy_from_slice(&c.to_le_bytes()); } boot_part(&Mem(std::sync::Mutex::new(v))) };
        assert_eq!(with(&|_| {}, false).unwrap(), p.boot); assert_eq!(with(&|_| {}, true).unwrap(), p.boot);
        assert!(with(&|t| t[128 + 40] ^= 1, false).is_err()); // a damaged table
        let put = |t: &mut [u8], at: usize, v: u64| t[at..at + 8].copy_from_slice(&v.to_le_bytes());
        assert!(with(&|t| put(t, 128 + 32, 2048), true).is_err()); // over the user's files
        assert!(with(&|t| put(t, 128 + 40, p.saved.0 / 512 + 2047), true).is_err()); // into the saved data
        assert!(with(&|t| put(t, 128 + 40, u64::MAX), true).is_err()); assert!(with(&|t| put(t, 128 + 40, 1), true).is_err()); // outside, and backwards
        assert!(with(&|t| t[128..256].fill(0), true).is_err()); // none at all
        assert!(with(&|t| { let e = t[128..256].to_vec(); t[512..640].copy_from_slice(&e); }, true).is_err()); // twice
        assert!(with(&|t| { let n = t[56..128].to_vec(); let m = t[128 + 56..256].to_vec(); t[56..128].copy_from_slice(&m); t[128 + 56..256].copy_from_slice(&n); }, true).is_err()); // the names of two swapped
        assert!(with(&|t| t[128] ^= 1, true).is_err()); // another kind
        assert!(boot_part(&Mem(std::sync::Mutex::new(vec![0; size as usize]))).is_err()); assert!(boot_part(&Mem(std::sync::Mutex::new(vec![0; 4096]))).is_err());
    }
    #[test]
    fn same_places_as_the_image_builder() {
        // make-stick.sh leaves 2 MiB more unused; otherwise the same order and sizes
        let p = divide(29_599_203_328, 2560 * MIB, 2048 * MIB).unwrap();
        assert_eq!((p.data.0 / 512, (p.data.0 + p.data.1) / 512), (2048, 48_371_712));
        assert_eq!(p.saved.0 + p.saved.1 + MIB, 29_599_203_328 / MIB * MIB);
        assert!(divide(3 << 30, 2560 * MIB, 2048 * MIB).is_none());
    }
    #[test]
    fn checksums() { assert_eq!(crc32(b"123456789"), 0xCBF4_3926); let (a, b) = build(1 << 32, &divide(1 << 32, 64 * MIB, 64 * MIB).unwrap(), [[7; 16]; 5], &[]); assert_eq!((a.len(), b.len()), (34 * 512, 33 * 512)); assert_eq!(&b[32 * 512..][..8], b"EFI PART"); }
}
