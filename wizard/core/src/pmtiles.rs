//! Take part of a remote PMTiles (version 3) map: chosen zooms and boxes. The same method as tools/pmtiles.py, with the
//! difference that everything is planned first, so that the exact size is known before a stick is touched.
//! Format: https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md
use crate::Res;
use crate::fetch::{Net, Tag};
use crate::release::Region;
use flate2::{Compression, read::MultiGzDecoder, write::GzEncoder};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::sync::atomic::AtomicBool;

pub type Box4 = [f64; 4]; // west, south, east, north
#[derive(Clone, Copy)]
struct Row { tile: u64, run: u64, len: u64, at: u64 }

pub struct Plan {
    pub url: String,
    pub tag: Tag,
    /// Header, index and description of the new file.
    pub front: Vec<u8>,
    pub size: u64,
    source_data: u64,
    /// Pieces to read from the source, each with the tiles in it: (source offset in the data, length, tiles from..to).
    pub reads: Vec<(u64, u64, usize, usize)>,
    /// Tiles by source place: source offset, length, place in the new file.
    tiles: Vec<(u64, u64, u64)>,
}

fn first_id(z: u8) -> u64 { ((1u64 << (2 * z)) - 1) / 3 }
fn hilbert(z: u8, mut x: u64, mut y: u64) -> u64 {
    let (mut d, mut s) = (0, (1u64 << z) >> 1);
    while s > 0 {
        let (rx, ry) = (x & s > 0, y & s > 0);
        d += s * s * ((3 * rx as u64) ^ ry as u64);
        if !ry { if rx { x = s - 1 - (x & (s - 1)); y = s - 1 - (y & (s - 1)); } std::mem::swap(&mut x, &mut y); }
        s >>= 1;
    }
    first_id(z) + d
}
/// Sorted, joined ranges of tile numbers, end not included.
fn cover(boxes: Option<&[Box4]>, z0: u8, z1: u8) -> Vec<(u64, u64)> {
    let Some(boxes) = boxes else { return vec![(first_id(z0), first_id(z1 + 1))] };
    let y_of = |lat: f64| (1.0 - lat.clamp(-85.05112878, 85.05112878).to_radians().tan().asinh() / std::f64::consts::PI) / 2.0;
    let rects: Vec<[f64; 4]> = boxes.iter().map(|[w, s, e, n]| [(w + 180.0) / 360.0, y_of(*n), (e + 180.0) / 360.0, y_of(*s)]).collect();
    fn walk(z: u8, x: u64, y: u64, rs: &[[f64; 4]], z0: u8, z1: u8, out: &mut Vec<(u64, u64)>) {
        let k = 1.0 / (1u64 << z) as f64;
        let (a, b, c, d) = (x as f64 * k, y as f64 * k, (x + 1) as f64 * k, (y + 1) as f64 * k);
        let rs: Vec<[f64; 4]> = rs.iter().filter(|r| r[0] < c && r[2] > a && r[1] < d && r[3] > b).copied().collect();
        if rs.is_empty() { return }
        if rs.iter().any(|r| r[0] <= a && r[2] >= c && r[1] <= b && r[3] >= d) {
            for q in z.max(z0)..=z1 { let n = 1u64 << (2 * (q - z)); let h = (hilbert(z, x, y) - first_id(z)) * n; out.push((first_id(q) + h, first_id(q) + h + n)); }
            return
        }
        if z >= z0 { let h = hilbert(z, x, y); out.push((h, h + 1)); }
        if z < z1 { for i in 0..4 { walk(z + 1, 2 * x + (i & 1), 2 * y + (i >> 1), &rs, z0, z1, out); } }
    }
    let mut out = vec![];
    walk(0, 0, 0, &rects, z0, z1, &mut out);
    out.sort_unstable();
    let mut j: Vec<(u64, u64)> = vec![];
    for (a, b) in out { match j.last_mut() { Some(l) if a <= l.1 => l.1 = l.1.max(b), _ => j.push((a, b)) } }
    j
}

/// A region of the list, as boxes: runs of half-degree cells, joined where they line up.
pub fn boxes(r: &Region) -> Vec<Box4> {
    let mut rows: Vec<(i32, &Vec<i32>)> = r.cells.iter().filter_map(|(y, v)| Some((y.parse().ok()?, v))).collect();
    rows.sort();
    let (mut out, mut live): (Vec<Box4>, HashMap<(i32, i32), usize>) = (vec![], HashMap::new());
    for (y, v) in rows {
        let mut now = HashMap::new();
        for c in v.chunks_exact(2) {
            let (a, b) = (c[0], c[1]);
            let i = match live.get(&(a, b)) { Some(i) if out[*i][3] == y as f64 / 2.0 => { out[*i][3] = y as f64 / 2.0 + 0.5; *i } _ => { out.push([a as f64 / 2.0, y as f64 / 2.0, b as f64 / 2.0 + 0.5, y as f64 / 2.0 + 0.5]); out.len() - 1 } };
            now.insert((a, b), i);
        }
        live = now;
    }
    out
}

fn varints(b: &[u8]) -> impl Iterator<Item = u64> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || { let (mut v, mut s) = (0u64, 0); loop { let c = *b.get(i)?; i += 1; v |= ((c & 127) as u64).checked_shl(s)?; if c < 128 { return Some(v) } s += 7; } })
}
fn gunzip(b: &[u8]) -> Res<Vec<u8>> { let mut o = vec![]; MultiGzDecoder::new(b).take(256 << 20).read_to_end(&mut o).map_err(|_| "The map source is damaged.")?; Ok(o) }
fn directory(b: &[u8]) -> Res<Vec<Row>> {
    let b = gunzip(b)?;
    let mut i = varints(&b);
    let mut next = || i.next().ok_or_else(|| "The map source has a damaged index.".to_string());
    let n = next()? as usize;
    if n > 50_000_000 { return Err("The map source has a damaged index.".into()) }
    let (mut t, mut v) = (0u64, Vec::with_capacity(n));
    for _ in 0..n { t += next()?; v.push(Row { tile: t, run: 0, len: 0, at: 0 }); }
    for r in &mut v { r.run = next()?; }
    for r in &mut v { r.len = next()?; }
    let mut end = 0;
    for (k, r) in v.iter_mut().enumerate() { let o = next()?; r.at = if o == 0 && k > 0 { end } else { o.checked_sub(1).ok_or("The map source has a damaged index.")? }; end = r.at + r.len; }
    Ok(v)
}
fn pack(rows: &[Row]) -> Vec<u8> {
    let mut o = vec![];
    let mut put = |mut v: u64| { while v > 127 { o.push(v as u8 & 127 | 128); v >>= 7; } o.push(v as u8); };
    put(rows.len() as u64);
    let mut t = 0; for r in rows { put(r.tile - t); t = r.tile; }
    for r in rows { put(r.run) } for r in rows { put(r.len) }
    let mut end = None; for r in rows { put(if end == Some(r.at) { 0 } else { r.at + 1 }); end = Some(r.at + r.len); }
    let mut e = GzEncoder::new(vec![], Compression::best()); let _ = e.write_all(&o); e.finish().unwrap_or_default()
}
/// Neighbouring pieces as single reads.
fn joined(p: impl Iterator<Item = (u64, u64)>, gap: u64, most: u64) -> Vec<(u64, u64)> {
    let mut o: Vec<(u64, u64)> = vec![];
    for (a, n) in p { match o.last_mut() { Some(l) if a <= l.0 + l.1 + gap && a + n - l.0 <= most => l.1 = l.1.max(a + n - l.0), _ => o.push((a, n)) } }
    o
}
/// Many reads at once, in order.
pub fn many(reads: &[(u64, u64)], read: impl Fn(u64, u64) -> Res<Vec<u8>> + Sync) -> Res<Vec<Vec<u8>>> {
    use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::SeqCst}};
    let (next, fault) = (AtomicUsize::new(0), Mutex::new(None));
    let out: Vec<Mutex<Vec<u8>>> = reads.iter().map(|_| Mutex::new(vec![])).collect();
    std::thread::scope(|s| for _ in 0..8.min(reads.len()) { s.spawn(|| loop {
        let i = next.fetch_add(1, SeqCst); if i >= reads.len() || fault.lock().unwrap().is_some() { break }
        match read(reads[i].0, reads[i].1) { Ok(b) => *out[i].lock().unwrap() = b, Err(e) => { fault.lock().unwrap().get_or_insert(e); break } }
    }); });
    if let Some(e) = fault.into_inner().unwrap() { return Err(e) }
    Ok(out.into_iter().map(|m| m.into_inner().unwrap()).collect())
}

pub fn plan(net: &Net, url: &str, area: Option<&[Box4]>, z0: u8, z1: u8, stop: &AtomicBool) -> Res<Plan> {
    let tag = Tag::default();
    let h = net.range(url, 0, 16384, Some(&tag), stop)?;
    if &h[..8] != b"PMTiles\x03" || h[96] != 1 || h[97] != 2 { return Err("The map source has a form this wizard does not know.".into()) }
    let f: Vec<u64> = h[8..96].chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
    let want = cover(area, z0, z1);
    let hits = |a: u64, b: u64| { let i = want.partition_point(|w| w.1 <= a); want[i..].iter().take_while(move |w| w.0 < b).map(move |w| (w.0.max(a), w.1.min(b))) };
    let mut todo = directory(h.get(f[0] as usize..(f[0] + f[1]) as usize).ok_or("The map source has a damaged index.")?)?;
    let (mut rows, mut level): (Vec<Row>, u8) = (vec![], 0);
    loop {
        let mut leaves = vec![];
        for (k, r) in todo.iter().enumerate() {
            if r.run > 0 { rows.extend(hits(r.tile, r.tile + r.run).map(|(a, b)| Row { tile: a, run: b - a, ..*r })); }
            else if hits(r.tile, todo.get(k + 1).map_or(u64::MAX, |n| n.tile)).next().is_some() { leaves.push((r.at, r.len)); }
        }
        if leaves.is_empty() { break }
        level += 1; if level > 4 { return Err("The map source has a damaged index.".into()) }
        leaves.sort_unstable();
        let reads = joined(leaves.iter().copied(), 1 << 16, 4 << 20);
        let got = many(&reads, |a, n| net.range(url, f[4] + a, n, Some(&tag), stop))?;
        todo = vec![];
        for (o, n) in leaves { let i = reads.partition_point(|r| r.0 <= o) - 1; let at = (o - reads[i].0) as usize; todo.extend(directory(&got[i][at..at + n as usize])?); }
        todo.sort_unstable_by_key(|r| r.tile);
    }
    rows.sort_unstable_by_key(|r| r.tile);
    if rows.is_empty() { return Err("There are no map tiles in this region.".into()) }
    let meta = net.range(url, f[2], f[3].max(1), Some(&tag), stop)?;
    // each content once, in the order of the tiles
    let (mut place, mut at): (BTreeMap<u64, (u64, u64)>, u64) = (BTreeMap::new(), 0);
    let ours: Vec<Row> = rows.iter().map(|r| { let p = place.entry(r.at).or_insert_with(|| { at += r.len; (at - r.len, r.len) }).0; Row { at: p, ..*r } }).collect();
    let (mut k, mut leaves, mut root) = (4096, vec![], pack(&ours));
    while root.len() > 16257 {
        leaves.clear();
        let mut top = vec![];
        for c in ours.chunks(k) { let b = pack(c); top.push(Row { tile: c[0].tile, run: 0, len: b.len() as u64, at: leaves.len() as u64 }); leaves.extend(b); }
        root = pack(&top); k *= 2;
    }
    let b = area.map_or([-180.0, -85.051129, 180.0, 85.051129], |a| a.iter().fold([180.0f64, 90.0, -180.0, -90.0], |b, x| [b[0].min(x[0]), b[1].min(x[1]), b[2].max(x[2]), b[3].max(x[3])]));
    let e7 = |v: f64| ((v * 1e7).round() as i32).to_le_bytes();
    let (o_meta, o_leaf) = (127 + root.len() as u64, 127 + root.len() as u64 + meta.len() as u64);
    let o_data = o_leaf + leaves.len() as u64;
    let mut front = b"PMTiles\x03".to_vec();
    for v in [127, root.len() as u64, o_meta, meta.len() as u64, o_leaf, leaves.len() as u64, o_data, at, ours.iter().map(|r| r.run).sum(), ours.len() as u64, place.len() as u64] { front.extend(v.to_le_bytes()); }
    front.extend([1, 2, h[98], h[99], z0, z1]);
    for v in b { front.extend(e7(v)); }
    front.push(z0); front.extend(e7((b[0] + b[2]) / 2.0)); front.extend(e7((b[1] + b[3]) / 2.0));
    debug_assert_eq!(front.len(), 127);
    front.extend(root); front.extend(meta); front.extend(leaves);
    let tiles: Vec<(u64, u64, u64)> = place.iter().map(|(s, (p, n))| (*s, *n, o_data + p)).collect();
    let mut i = 0;
    let reads = joined(tiles.iter().map(|t| (t.0, t.1)), 1 << 15, 8 << 20).into_iter().map(|(a, n)| { let from = i; while i < tiles.len() && tiles[i].0 < a + n { i += 1; } (a, n, from, i) }).collect();
    Ok(Plan { url: url.into(), tag, size: o_data + at, front, source_data: f[6], reads, tiles })
}

impl Plan {
    /// Read one piece and hand out what belongs in the new file: place and bytes, neighbours joined.
    pub fn fetch(&self, net: &Net, i: usize, stop: &AtomicBool) -> Res<Vec<(u64, Vec<u8>)>> {
        let (a, n, from, to) = self.reads[i];
        let b = net.range(&self.url, self.source_data + a, n, Some(&self.tag), stop)?;
        let mut t: Vec<&(u64, u64, u64)> = self.tiles[from..to].iter().collect();
        t.sort_unstable_by_key(|t| t.2);
        let mut out: Vec<(u64, Vec<u8>)> = vec![];
        for (s, n, p) in t {
            let d = &b[(s - a) as usize..(s - a + n) as usize];
            if d.first() != Some(&0x1f) { return Err("The map source sent something that is not a map tile.".into()) }
            match out.last_mut() { Some(l) if l.0 + l.1.len() as u64 == *p => l.1.extend(d), _ => out.push((*p, d.to_vec())) }
        }
        Ok(out)
    }
}

/// The newest build that is there: today or one of the nine days before.
pub fn newest(net: &Net, address: &str, today: u64, stop: &AtomicBool) -> Res<String> {
    for back in 0..10 {
        let d = date(today - back);
        if !net.refused(&address.replace("{date}", &d), stop) { return Ok(d) }
        if stop.load(std::sync::atomic::Ordering::SeqCst) { return Err(crate::fetch::STOPPED.into()) }
    }
    Err("No recent map build was found. Leave the maps out, or try again tomorrow.".into())
}
/// Days since 1970 as YYYYMMDD.
pub fn date(days: u64) -> String { let s = crate::exfat::stamp(days * 86400); format!("{:04}{:02}{:02}", (s >> 25) + 1980, s >> 21 & 15, s >> 16 & 31) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tile_numbers() {
        assert_eq!([(0, 0, 0), (1, 0, 0), (1, 0, 1), (1, 1, 1), (1, 1, 0), (2, 0, 0)].map(|(z, x, y)| hilbert(z, x, y)), [0, 1, 2, 3, 4, 5]);
        let b = [[70.0, 10.0, 75.5, 20.0], [74.0, 18.0, 80.0, 22.0]];
        let got: std::collections::BTreeSet<u64> = cover(Some(&b), 3, 7).into_iter().flat_map(|(a, b)| a..b).collect();
        let lat = |z: u8, v: u64| (std::f64::consts::PI * (1.0 - 2.0 * v as f64 / (1u64 << z) as f64)).sinh().atan().to_degrees();
        let mut want = std::collections::BTreeSet::new();
        for z in 3..8u8 { let n = 1u64 << z; for x in 0..n { for y in 0..n { let lon = |x: u64| x as f64 / n as f64 * 360.0 - 180.0; if b.iter().any(|[w, s, e, t]| *w < lon(x + 1) && *e > lon(x) && *s < lat(z, y) && *t > lat(z, y + 1)) { want.insert(hilbert(z, x, y)); } } } }
        assert_eq!(got, want);
        assert_eq!(date(20_811), "20261224");
    }
    #[test]
    fn index_there_and_back() { let r: Vec<Row> = (0..5000).map(|i| Row { tile: i * 3, run: 1 + i % 2, len: 10 + i % 7, at: if i % 5 == 0 { 0 } else { i * 20 } }).collect(); let b = directory(&pack(&r)).unwrap(); assert!(r.iter().zip(&b).all(|(a, b)| (a.tile, a.run, a.len, a.at) == (b.tile, b.run, b.len, b.at))); }
}
