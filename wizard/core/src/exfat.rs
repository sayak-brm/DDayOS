//! A fresh exFAT file system with all its files laid out beforehand, each in one piece. Written directly, so that every
//! system makes the same stick and nothing depends on how it formats or mounts drives.
//! Format: https://learn.microsoft.com/windows/win32/fileio/exfat-specification
use std::collections::{BTreeMap, HashMap};

const UPCASE: &[u8] = include_bytes!("upcase.bin"); // the table recommended in the specification, compressed as it says

pub struct Layout {
    pub cluster: u64,
    /// Pieces of the file system itself: place in the partition and bytes.
    pub meta: Vec<(u64, Vec<u8>)>,
    /// Place of every file in the partition. Empty files are not in it.
    pub files: HashMap<String, u64>,
    pub free: u64,
}

pub fn cluster_size(part: u64) -> u64 { if part <= 64 << 30 { 32 << 10 } else { 128 << 10 } }

struct Dir { subs: BTreeMap<String, usize>, files: Vec<usize>, cluster: u32, clusters: u32 }

/// `files`: path with forward slashes, and size. They are placed in this order. `dirs`: empty folders to make.
pub fn lay_out(part_start: u64, part: u64, serial: u32, label: &str, files: &[(String, u64)], dirs: &[&str], when: u32) -> Result<Layout, String> {
    let cl = cluster_size(part);
    let (sectors, spc) = (part / 512, cl / 512);
    let fat_at = 2048u64;
    let fat_len = ((sectors / spc + 2) * 4).div_ceil(512);
    let heap = (fat_at + fat_len).next_multiple_of(8192);
    let count = sectors.checked_sub(heap).ok_or("The stick is too small.")? / spc;
    let up: Vec<u16> = upcase_table();
    let mut tree = vec![Dir { subs: BTreeMap::new(), files: vec![], cluster: 0, clusters: 0 }];
    let mut seen = std::collections::HashSet::new();
    for (path, i) in files.iter().enumerate().map(|(i, f)| (f.0.as_str(), Some(i))).chain(dirs.iter().map(|d| (*d, None))) {
        let folded: Vec<u16> = path.encode_utf16().map(|c| up[c as usize]).collect();
        if !seen.insert(folded) { return Err(format!("{path} is there twice.")) }
        let mut at = 0;
        let names: Vec<&str> = path.split('/').collect();
        for n in &names { if n.is_empty() || *n == "." || *n == ".." || n.encode_utf16().count() > 255 || n.chars().any(|c| (c as u32) < 32 || "\"*/:<>?\\|".contains(c)) { return Err(format!("{path} is not a usable file name.")) } }
        for n in &names[..names.len() - usize::from(i.is_some())] {
            at = match tree[at].subs.get(*n) { Some(d) => *d, None => { let d = tree.len(); tree.push(Dir { subs: BTreeMap::new(), files: vec![], cluster: 0, clusters: 0 }); tree[at].subs.insert(n.to_string(), d); d } };
        }
        if let Some(i) = i { tree[at].files.push(i); }
    }
    // clusters: bitmap, letter table, folders, files
    let mut next = 2u32;
    let mut take = |bytes: u64| -> Result<(u32, u32), String> {
        let n = bytes.div_ceil(cl); let at = next;
        if at as u64 + n > count + 2 { return Err("The contents do not fit on this stick.".into()) }
        next += n as u32; Ok((at, n as u32))
    };
    let bitmap_len = count.div_ceil(8);
    let bitmap = take(bitmap_len)?;
    let letters = take(UPCASE.len() as u64)?;
    let set_len = |name: &str| (2 + name.encode_utf16().count().div_ceil(15) as u64) * 32;
    for d in 0..tree.len() {
        let mut n: u64 = tree[d].subs.keys().map(|n| set_len(n)).sum::<u64>() + tree[d].files.iter().map(|i| set_len(files[*i].0.rsplit('/').next().unwrap())).sum::<u64>();
        if d == 0 { n += 3 * 32; }
        (tree[d].cluster, tree[d].clusters) = take(n.max(1))?;
    }
    let mut places = HashMap::new();
    let mut first = vec![0u32; files.len()];
    let byte = |c: u32| heap * 512 + (c as u64 - 2) * cl;
    for (i, (path, size)) in files.iter().enumerate() { if *size > 0 { first[i] = take(*size)?.0; places.insert(path.clone(), byte(first[i])); } }

    let mut meta = vec![];
    // folders
    for d in 0..tree.len() {
        let t = &tree[d];
        let mut b = Vec::new();
        if d == 0 {
            let mut e = [0u8; 32]; let l: Vec<u16> = label.encode_utf16().take(11).collect(); e[0] = 0x83; e[1] = l.len() as u8; for (i, c) in l.iter().enumerate() { e[2 + 2 * i..][..2].copy_from_slice(&c.to_le_bytes()); } b.extend(e);
            let mut e = [0u8; 32]; e[0] = 0x81; e[20..24].copy_from_slice(&bitmap.0.to_le_bytes()); e[24..32].copy_from_slice(&bitmap_len.to_le_bytes()); b.extend(e);
            let mut e = [0u8; 32]; e[0] = 0x82; e[4..8].copy_from_slice(&sum32(UPCASE, |_| false).to_le_bytes()); e[20..24].copy_from_slice(&letters.0.to_le_bytes()); e[24..32].copy_from_slice(&(UPCASE.len() as u64).to_le_bytes()); b.extend(e);
        }
        for (n, s) in &t.subs { b.extend(entry(n, true, tree[*s].cluster, tree[*s].clusters as u64 * cl, when, &up)); }
        for i in &t.files { b.extend(entry(files[*i].0.rsplit('/').next().unwrap(), false, first[*i], files[*i].1, when, &up)); }
        b.resize((t.clusters as u64 * cl) as usize, 0);
        meta.push((byte(t.cluster), b));
    }
    // which clusters are in use
    let used = next - 2;
    let mut b = vec![0u8; (bitmap.1 as u64 * cl) as usize];
    for c in 0..used { b[c as usize / 8] |= 1 << (c % 8); }
    meta.push((byte(bitmap.0), b));
    let mut b = UPCASE.to_vec(); b.resize((letters.1 as u64 * cl) as usize, 0); meta.push((byte(letters.0), b));
    // chains, only for what is not marked as "in one piece": the bitmap, the letters and the top folder
    let mut fat = vec![0u8; (fat_len * 512) as usize];
    let mut put = |i: u32, v: u32| fat[i as usize * 4..][..4].copy_from_slice(&v.to_le_bytes());
    put(0, 0xFFFF_FFF8); put(1, 0xFFFF_FFFF);
    for (at, n) in [bitmap, letters, (tree[0].cluster, tree[0].clusters)] { for c in at..at + n { put(c, if c + 1 == at + n { 0xFFFF_FFFF } else { c + 1 }); } }
    meta.push((fat_at * 512, fat));
    // boot region and its copy
    let mut b = vec![0u8; 12 * 512];
    b[..11].copy_from_slice(b"\xEB\x76\x90EXFAT   ");
    b[64..72].copy_from_slice(&(part_start / 512).to_le_bytes()); b[72..80].copy_from_slice(&sectors.to_le_bytes());
    for (at, v) in [(80, fat_at as u32), (84, fat_len as u32), (88, heap as u32), (92, count as u32), (96, tree[0].cluster), (100, serial)] { b[at..at + 4].copy_from_slice(&v.to_le_bytes()); }
    b[105] = 1; b[108] = 9; b[109] = spc.trailing_zeros() as u8; b[110] = 1; b[111] = 0x80; b[112] = (used as u64 * 100 / count) as u8;
    b[120..510].fill(0xF4);
    for s in 0..9 { b[s * 512 + 510] = 0x55; b[s * 512 + 511] = 0xAA; }
    let c = sum32(&b[..11 * 512], |i| i == 106 || i == 107 || i == 112);
    for i in 0..128 { b[11 * 512 + 4 * i..][..4].copy_from_slice(&c.to_le_bytes()); }
    let copy = b.clone(); b.extend(copy);
    meta.push((0, b));
    Ok(Layout { cluster: cl, meta, files: places, free: (count - used as u64) * cl })
}

fn sum32(b: &[u8], skip: impl Fn(usize) -> bool) -> u32 { b.iter().enumerate().filter(|(i, _)| !skip(*i)).fold(0u32, |c, (_, x)| c.rotate_right(1).wrapping_add(*x as u32)) }

fn upcase_table() -> Vec<u16> {
    let mut t = Vec::with_capacity(65536);
    let mut w = UPCASE.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
    while let Some(v) = w.next() { if v == 0xFFFF { let n = w.next().unwrap_or(0); for _ in 0..n { t.push(t.len() as u16); } } else { t.push(v) } }
    while t.len() < 65536 { t.push(t.len() as u16); }
    t
}

/// The records for one file or folder.
fn entry(name: &str, dir: bool, cluster: u32, len: u64, when: u32, up: &[u16]) -> Vec<u8> {
    let n: Vec<u16> = name.encode_utf16().collect();
    let names = n.len().div_ceil(15);
    let mut b = vec![0u8; (2 + names) * 32];
    b[0] = 0x85; b[1] = 1 + names as u8; b[4] = if dir { 0x10 } else { 0x20 };
    for at in [8, 12, 16] { b[at..at + 4].copy_from_slice(&when.to_le_bytes()); }
    b[22..25].fill(0x80); // the times are UTC
    let hash = n.iter().flat_map(|c| up[*c as usize].to_le_bytes()).fold(0u16, |h, x| h.rotate_right(1).wrapping_add(x as u16));
    let s = &mut b[32..64];
    s[0] = 0xC0; s[1] = if len > 0 { 3 } else { 1 }; s[3] = n.len() as u8; s[4..6].copy_from_slice(&hash.to_le_bytes());
    s[8..16].copy_from_slice(&len.to_le_bytes()); s[20..24].copy_from_slice(&cluster.to_le_bytes()); s[24..32].copy_from_slice(&len.to_le_bytes());
    for (k, part) in n.chunks(15).enumerate() { let e = &mut b[64 + 32 * k..][..32]; e[0] = 0xC1; for (i, c) in part.iter().enumerate() { e[2 + 2 * i..][..2].copy_from_slice(&c.to_le_bytes()); } }
    let sum = b.iter().enumerate().filter(|(i, _)| *i != 2 && *i != 3).fold(0u16, |c, (_, x)| c.rotate_right(1).wrapping_add(*x as u16));
    b[2..4].copy_from_slice(&sum.to_le_bytes());
    b
}

/// Seconds since 1970 as an exFAT time (2 second steps, from 1980).
pub fn stamp(unix: u64) -> u32 {
    let (days, s) = ((unix / 86400) as i64, unix % 86400);
    let z = days + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 }); let y = yoe + era * 400 + i64::from(m <= 2);
    ((y.clamp(1980, 2107) - 1980) as u32) << 25 | (m as u32) << 21 | (d as u32) << 16 | (s / 3600) as u32 * 2048 | (s / 60 % 60) as u32 * 32 | (s % 60 / 2) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_values() {
        assert_eq!(UPCASE.len(), 5836); assert_eq!(sum32(UPCASE, |_| false), 0xE619_D30D); // both from the specification
        let u = upcase_table(); assert_eq!((u[b'a' as usize], u[b'1' as usize], u[0xE9], u[0xFF]), (b'A' as u16, b'1' as u16, 0xC9, 0x178));
        assert_eq!(stamp(1_766_534_400), 45 << 25 | 12 << 21 | 24 << 16); // 24 December 2025
    }
    #[test]
    fn refuses_what_cannot_work() {
        let f = |n: &str, s| vec![(n.to_string(), s)];
        assert!(lay_out(1 << 20, 1 << 30, 1, "X", &f("a/b.txt", 5), &[], 0).is_ok());
        for bad in ["a//b", "../x", "a:b", "x/."] { assert!(lay_out(1 << 20, 1 << 30, 1, "X", &f(bad, 5), &[], 0).is_err(), "{bad}"); }
        assert!(lay_out(1 << 20, 1 << 30, 1, "X", &f("a", 2 << 30), &[], 0).is_err());
        assert!(lay_out(1 << 20, 1 << 30, 1, "X", &[("Read.me".into(), 1), ("READ.ME".into(), 1)], &[], 0).is_err());
    }
}
