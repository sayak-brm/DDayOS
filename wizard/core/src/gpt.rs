//! The partition table (GPT), with the same partitions as image/make-stick.sh.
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

#[cfg(test)]
mod tests {
    use super::*;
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
