"""Take part of a remote PMTiles (version 3) map: chosen zooms and boxes. Pure Python, parallel, and it goes on where it stopped.
Format: https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md"""
import bisect, gzip, hashlib, json, math, os, random, struct, threading, time, urllib.error, urllib.request
from concurrent.futures import ThreadPoolExecutor
class Remote:
    def __init__(self, url): self.url, self.tag, self.got = url, None, 0
    def read(self, at, n):
        for t in range(9):
            try:
                q = urllib.request.Request(self.url, headers={"User-Agent": "DDayOS-builder", "Range": f"bytes={at}-{at+n-1}"})
                with urllib.request.urlopen(q, timeout=60) as r:
                    if r.status != 206: raise OSError("the server ignores ranges")
                    tag = r.headers.get("ETag"); self.tag = self.tag or tag
                    if tag != self.tag: raise SystemExit("The map source was replaced while reading it. Run this again.")
                    b = r.read()
                if len(b) == n: self.got += n; return b
            except urllib.error.HTTPError as e:
                if e.code in (401, 403, 404, 410): raise SystemExit(f"The map source is gone or refuses ({e.code}): {self.url}")
            except OSError: pass
            time.sleep(min(30, 2 ** t) + random.random())
        raise SystemExit(f"The map source stopped answering: {self.url}. Run this again to go on from here.")
def first_id(z): return ((1 << 2 * z) - 1) // 3
def hilbert(z, x, y):
    d, s = 0, (1 << z) >> 1
    while s:
        rx, ry = (x & s) > 0, (y & s) > 0; d += s * s * ((3 * rx) ^ ry)
        if not ry:
            if rx: x, y = s - 1 - (x & (s - 1)), s - 1 - (y & (s - 1))
            x, y = y, x
        s >>= 1
    return first_id(z) + d
def cover(boxes, z0, z1):
    """Sorted, joined ranges of tile numbers, end not included, for zooms z0..z1 over the boxes (None: everywhere)."""
    if boxes is None: return [(first_id(z0), first_id(z1 + 1))]
    def y_of(lat): r = math.radians(max(-85.05112878, min(85.05112878, lat))); return (1 - math.asinh(math.tan(r)) / math.pi) / 2
    rect = [((w + 180) / 360, y_of(n), (e + 180) / 360, y_of(s)) for w, s, e, n in boxes]; out = []
    def walk(z, x, y, rs):
        k = 1 / (1 << z); a, b, c, d = x * k, y * k, (x + 1) * k, (y + 1) * k
        rs = [r for r in rs if r[0] < c and r[2] > a and r[1] < d and r[3] > b]
        if not rs: return
        if any(r[0] <= a and r[2] >= c and r[1] <= b and r[3] >= d for r in rs):   # all below is inside: one run of numbers at every zoom
            for q in range(max(z, z0), z1 + 1): n = 1 << 2 * (q - z); h = (hilbert(z, x, y) - first_id(z)) * n; out.append((first_id(q) + h, first_id(q) + h + n))
            return
        if z >= z0: h = hilbert(z, x, y); out.append((h, h + 1))
        if z < z1:
            for i in range(4): walk(z + 1, 2 * x + (i & 1), 2 * y + (i >> 1), rs)
    walk(0, 0, 0, rect); out.sort(); j = []
    for a, b in out:
        if j and a <= j[-1][1]: j[-1] = (j[-1][0], max(b, j[-1][1]))
        else: j.append((a, b))
    return j
def varints(b):
    v = s = 0
    for c in b:
        v |= (c & 127) << s
        if c & 128: s += 7
        else: yield v; v = s = 0
def directory(b):
    i = varints(gzip.decompress(b)); n = next(i); ids, t = [], 0
    for _ in range(n): t += next(i); ids.append(t)
    runs = [next(i) for _ in range(n)]; lens = [next(i) for _ in range(n)]; offs = []
    for k in range(n): o = next(i); offs.append(offs[-1] + lens[k - 1] if o == 0 and k else o - 1)
    return list(zip(ids, runs, lens, offs))
def pack(rows):
    o = bytearray()
    def put(v):
        while v > 127: o.append(v & 127 | 128); v >>= 7
        o.append(v)
    put(len(rows)); t = 0
    for r in rows: put(r[0] - t); t = r[0]
    for r in rows: put(r[1])
    for r in rows: put(r[2])
    end = None
    for r in rows: put(0 if r[3] == end else r[3] + 1); end = r[3] + r[2]
    return gzip.compress(bytes(o), 9, mtime=0)
def joined(parts, gap, most):
    """Neighbouring (offset, length) pieces as single reads."""
    o = []
    for a, n in parts:
        if o and a - (o[-1][0] + o[-1][1]) <= gap and a + n - o[-1][0] <= most: o[-1][1] = max(o[-1][1], a + n - o[-1][0])
        else: o.append([a, n])
    return o
def plan(src, boxes, z0, z1, jobs=8):
    """What to fetch: header, metadata, rows (tile, run, length, offset in the source)."""
    h = src.read(0, 16384)
    if h[:8] != b"PMTiles\x03": raise SystemExit("This is not a PMTiles 3 map.")
    f = struct.unpack("<11Q", h[8:96])   # root, meta, leaves, data as (offset, length), then three counts
    if h[96] != 1 or h[97] != 2: raise SystemExit("This map is packed in a way this tool does not know.")
    want = cover(boxes, z0, z1); starts = [a for a, _ in want]
    def hits(a, b):
        i = max(0, bisect.bisect_right(starts, a) - 1)
        while i < len(want) and want[i][0] < b:
            lo, hi = max(a, want[i][0]), min(b, want[i][1])
            if lo < hi: yield lo, hi
            i += 1
    todo, rows, last = directory(h[f[0]:f[0] + f[1]]), [], first_id(z1 + 1)
    while True:
        leaves = []
        for k, (t, run, n, o) in enumerate(todo):
            if run: rows += [(a, b - a, n, o) for a, b in hits(t, t + run)]
            elif next(hits(t, todo[k + 1][0] if k + 1 < len(todo) and todo[k + 1][0] > t else max(last, t + 1)), None): leaves.append((o, n))
        if not leaves: break
        reads = joined(sorted(leaves), 1 << 16, 4 << 20)
        with ThreadPoolExecutor(jobs) as ex: got = list(ex.map(lambda r: src.read(f[4] + r[0], r[1]), reads))
        at = [r[0] for r in reads]; todo = []
        for o, n in sorted(leaves): i = bisect.bisect_right(at, o) - 1; todo += directory(got[i][o - at[i]:o - at[i] + n])
        todo.sort()
    rows.sort(); return h, f, rows
def size_of(rows): return sum(n for o, n in {(o, n) for _, _, n, o in rows})
def extract(url, out, boxes, z0, z1, jobs=8, note=print):
    src = Remote(url); h, f, rows = plan(src, boxes, z0, z1, jobs); meta = src.read(f[2], f[3])
    if not rows: raise SystemExit("There are no map tiles in this region.")
    new, at = {}, 0   # source offset -> place in our file, each content once, in the order of the tiles
    for _, _, n, o in rows:
        if o not in new: new[o] = (at, n); at += n
    ours = [(t, r, n, new[o][0]) for t, r, n, o in rows]; k = 4096; leaves, root = b"", pack(ours)
    while len(root) > 16257:
        leaves, top = b"", []
        for i in range(0, len(ours), k): b = pack(ours[i:i + k]); top.append((ours[i][0], 0, len(b), len(leaves))); leaves += b
        root = pack(top); k *= 2
    b = [min(x[0] for x in boxes), min(x[1] for x in boxes), max(x[2] for x in boxes), max(x[3] for x in boxes)] if boxes else [-180, -85.051129, 180, 85.051129]
    o_meta = 127 + len(root); o_leaf = o_meta + len(meta); o_data = o_leaf + len(leaves); e7 = lambda v: round(v * 1e7)
    head = b"PMTiles\x03" + struct.pack("<11Q", 127, len(root), o_meta, len(meta), o_leaf, len(leaves), o_data, at, sum(r[1] for r in ours), len(ours), len(new)) + bytes([1, 2, h[98], h[99], z0, z1]) \
        + struct.pack("<4i", *map(e7, b)) + bytes([z0]) + struct.pack("<2i", e7((b[0] + b[2]) / 2), e7((b[1] + b[3]) / 2))
    assert len(head) == 127
    pieces = sorted((o, n) for o, (_, n) in new.items()); reads = joined(pieces, 1 << 15, 8 << 20); starts = [p[0] for p in pieces]; front = head + root + meta + leaves
    log = out + ".done"; me = hashlib.sha256(front + (src.tag or url).encode()).hexdigest(); done = set()
    if os.path.exists(log) and os.path.exists(out):
        l = open(log).read().split()
        if l and l[0] == me: done = set(map(int, l[1:]))
    if not done: open(out, "wb").close(); open(log, "w").write(me + "\n")
    lock, t0, count = threading.Lock(), time.time(), [len(done)]
    with open(out, "r+b") as w, open(log, "a") as g:
        w.truncate(o_data + at)
        def get(i):
            a, n = reads[i]; b = src.read(f[6] + a, n); j = bisect.bisect_left(starts, a); parts = []
            while j < len(pieces) and pieces[j][0] < a + n: o, m = pieces[j]; parts.append((new[o][0], b[o - a:o - a + m])); j += 1
            parts.sort(); runs = []   # write neighbours in one go
            for p, d in parts:
                if runs and runs[-1][0] + len(runs[-1][1]) == p: runs[-1][1] += d
                else: runs.append([p, bytearray(d)])
            with lock:
                for p, d in runs: w.seek(o_data + p); w.write(d)
                w.flush(); g.write(f"{i}\n"); g.flush(); count[0] += 1
                if count[0] % 25 == 0 or count[0] == len(reads): note(f"  {count[0]} of {len(reads)} parts, {src.got / 1e6 / (time.time() - t0):.1f} MB/s", flush=True)
        with ThreadPoolExecutor(jobs) as ex: list(ex.map(get, [i for i in range(len(reads)) if i not in done]))
        w.seek(0); w.write(front); w.flush(); os.fsync(w.fileno())   # the front goes last: an unfinished file is not a map
    check(out); os.remove(log)
def check(path, samples=4000):
    """Read a finished map back: structure, sizes, and a spread of tiles unpacked."""
    size = os.path.getsize(path)
    with open(path, "rb") as w:
        h = w.read(127); f = struct.unpack("<11Q", h[8:96])
        def part(a, n): w.seek(a); return w.read(n)
        if h[:8] != b"PMTiles\x03" or f[6] + f[7] != size: raise SystemExit(f"{path} is not complete.")
        rows = []
        for r in directory(part(f[0], f[1])): rows += [r] if r[1] else directory(part(f[4] + r[3], r[2]))
        if len(rows) != f[9] or any(a[0] + a[1] > b[0] for a, b in zip(rows, rows[1:])) or max(r[3] + r[2] for r in rows) != f[7]: raise SystemExit(f"{path} has a damaged index.")
        for r in rows if len(rows) <= samples else random.sample(rows, samples):
            try: gzip.decompress(part(f[6] + r[3], r[2]))
            except Exception: raise SystemExit(f"{path} has a damaged tile.")
