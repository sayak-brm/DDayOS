//! The whole world a sandboxed program sees: WASI preview 1 calls answered from memory.
//! There is no code here that opens a real file, a socket or an environment variable.
use std::collections::BTreeMap;
use std::sync::Arc;
use wasmtime::{Caller, Extern, Linker, StoreLimits, StoreLimitsBuilder};

pub const MAX_OUTPUT: usize = 1 << 20;
pub const MAX_BYTES: usize = 64 << 20;
pub const MAX_NODES: usize = 1000;

type Errno = i32;
const OK: Errno = 0;
const ACCES: Errno = 2;
const BADF: Errno = 8;
const EXIST: Errno = 20;
const FBIG: Errno = 22;
const INVAL: Errno = 28;
const ISDIR: Errno = 31;
const MFILE: Errno = 33;
const NOENT: Errno = 44;
const NOSPC: Errno = 51;
const NOSYS: Errno = 52;
const NOTDIR: Errno = 54;
const NOTEMPTY: Errno = 55;
const ROFS: Errno = 69;
const SPIPE: Errno = 70;
const NOTCAPABLE: Errno = 76;

#[derive(Clone)]
enum Data { Dir(BTreeMap<String, usize>), Fixed(Arc<[u8]>), File(Vec<u8>) }
#[derive(Clone)]
struct Node { data: Data, writable: bool, linked: bool }

/// Files in memory. Read-only trees share their contents.
#[derive(Clone)]
pub struct Fs { nodes: Vec<Node>, used: usize, made: usize, pub limit: usize }

#[derive(Clone)]
enum Fd { Closed, In { pos: usize }, Out(usize), Node { node: usize, root: Option<String>, pos: u64, append: bool, write: bool } }

/// Why a program was ended by us rather than by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stop { Exit(i32), TooMuchOutput }
impl std::fmt::Display for Stop { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{self:?}") } }
impl std::error::Error for Stop {}

pub struct Ctx { pub fs: Fs, fds: Vec<Fd>, args: Vec<Vec<u8>>, stdin: Vec<u8>, pub out: [Vec<u8>; 2], pub limits: StoreLimits, start: std::time::Instant }

impl Fs {
    pub fn new(limit: usize) -> Fs { Fs { nodes: vec![Node { data: Data::Dir(BTreeMap::new()), writable: false, linked: true }], used: 0, made: 0, limit } }
    /// Put a file or folder at an absolute path. Host side only; not counted against the program's quota.
    pub fn put(&mut self, path: &str, contents: Option<Arc<[u8]>>, writable: bool) -> Option<usize> {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        if parts.contains(&"..") { return None }
        let mut at = 0;
        for (i, p) in parts.iter().enumerate() {
            let last = i + 1 == parts.len();
            let next = match &self.nodes[at].data { Data::Dir(d) => d.get(*p).copied(), _ => return None };
            at = match next {
                Some(n) if !last || contents.is_none() => n,
                Some(_) => return None,
                None => {
                    let data = match (&contents, last) { (Some(c), true) => if writable { Data::File(c.to_vec()) } else { Data::Fixed(c.clone()) }, _ => Data::Dir(BTreeMap::new()) };
                    self.nodes.push(Node { data, writable, linked: true });
                    let n = self.nodes.len() - 1;
                    if let Data::Dir(d) = &mut self.nodes[at].data { d.insert(p.to_string(), n); }
                    n
                }
            };
        }
        Some(at)
    }
    /// Files below a folder: (path, contents).
    pub fn list(&self, path: &str) -> Vec<(String, Vec<u8>)> {
        let mut at = 0;
        for p in path.split('/').filter(|p| !p.is_empty()) { match &self.nodes[at].data { Data::Dir(d) => match d.get(p) { Some(n) => at = *n, None => return vec![] }, _ => return vec![] } }
        let (mut out, mut todo) = (vec![], vec![(String::new(), at)]);
        while let Some((name, n)) = todo.pop() {
            match &self.nodes[n].data {
                Data::Dir(d) => for (k, v) in d { todo.push((if name.is_empty() { k.clone() } else { format!("{name}/{k}") }, *v)) },
                Data::File(v) => out.push((name, v.clone())),
                Data::Fixed(v) => out.push((name, v.to_vec())),
            }
        }
        out.sort();
        out
    }
    fn size(&self, n: usize) -> u64 { match &self.nodes[n].data { Data::Dir(_) => 0, Data::Fixed(v) => v.len() as u64, Data::File(v) => v.len() as u64 } }
    fn bytes(&self, n: usize) -> Result<&[u8], Errno> { match &self.nodes[n].data { Data::Dir(_) => Err(ISDIR), Data::Fixed(v) => Ok(v), Data::File(v) => Ok(v) } }

    /// Walk a path from a folder. ".." may not climb above that folder. Returns the parent folder, last name and node if it exists.
    fn walk(&self, base: usize, path: &str) -> Result<(usize, String, Option<usize>), Errno> {
        if path.starts_with('/') { return Err(NOTCAPABLE) }
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        let mut stack = vec![base];
        for (i, p) in parts.iter().enumerate() {
            if *p == ".." { stack.pop(); if stack.is_empty() { return Err(NOTCAPABLE) } continue }
            let at = *stack.last().unwrap();
            let Data::Dir(d) = &self.nodes[at].data else { return Err(NOTDIR) };
            let found = d.get(*p).copied();
            if i + 1 == parts.len() {
                if path.ends_with('/') && found.is_some_and(|n| !matches!(self.nodes[n].data, Data::Dir(_))) { return Err(NOTDIR) }
                return Ok((at, p.to_string(), found))
            }
            stack.push(found.ok_or(NOENT)?);
        }
        let n = *stack.last().unwrap();
        Ok((n, String::new(), Some(n))) // the folder itself
    }
    fn room(&mut self, more: usize) -> Result<(), Errno> { if self.used.saturating_add(more) > self.limit { Err(NOSPC) } else { self.used += more; Ok(()) } }
    fn create(&mut self, parent: usize, name: &str, data: Data) -> Result<usize, Errno> {
        if name.is_empty() { return Err(EXIST) }
        if name.len() > 255 { return Err(INVAL) }
        if !self.nodes[parent].writable { return Err(ROFS) }
        if !self.nodes[parent].linked { return Err(NOENT) }
        if self.made >= MAX_NODES { return Err(NOSPC) } // counts every file ever made, so make-and-delete loops end too
        self.made += 1;
        self.nodes.push(Node { data, writable: true, linked: true });
        let n = self.nodes.len() - 1;
        let Data::Dir(d) = &mut self.nodes[parent].data else { return Err(NOTDIR) };
        d.insert(name.into(), n);
        Ok(n)
    }
    fn resize(&mut self, n: usize, len: u64) -> Result<(), Errno> {
        if !self.nodes[n].writable { return Err(ROFS) }
        let len = usize::try_from(len).map_err(|_| FBIG)?;
        let old = self.size(n) as usize;
        if len > old { self.room(len - old)?; } else { self.used = self.used.saturating_sub(old - len); }
        match &mut self.nodes[n].data { Data::File(v) => { v.resize(len, 0); if len < old { v.shrink_to_fit(); } Ok(()) } _ => Err(ISDIR) }
    }
    fn write(&mut self, n: usize, pos: u64, b: &[u8]) -> Result<(), Errno> {
        let end = pos.checked_add(b.len() as u64).ok_or(FBIG)?;
        if end > self.size(n) { self.resize(n, end)?; } else if !self.nodes[n].writable { return Err(ROFS) }
        match &mut self.nodes[n].data { Data::File(v) => { v[pos as usize..end as usize].copy_from_slice(b); Ok(()) } _ => Err(ISDIR) }
    }
    fn unlink(&mut self, parent: usize, name: &str) -> Result<(), Errno> {
        if !self.nodes[parent].writable { return Err(ROFS) }
        let Data::Dir(d) = &mut self.nodes[parent].data else { return Err(NOTDIR) };
        let n = d.remove(name).ok_or(NOENT)?;
        self.nodes[n].linked = false; // an open file keeps working; its space stays counted
        Ok(())
    }
    fn inside(&self, top: usize, n: usize) -> bool { top == n || matches!(&self.nodes[top].data, Data::Dir(d) if d.values().any(|c| self.inside(*c, n))) }
}

impl Ctx {
    /// `roots` are the folders the program may see, by absolute path.
    pub fn new(mut fs: Fs, roots: &[&str], args: &[&str], stdin: Vec<u8>, memory: usize) -> Ctx {
        let mut fds = vec![Fd::In { pos: 0 }, Fd::Out(0), Fd::Out(1)];
        for r in roots { if let Some(n) = fs.put(r, None, false) { fds.push(Fd::Node { node: n, root: Some(r.to_string()), pos: 0, append: false, write: false }) } }
        Ctx { fs, fds, args: args.iter().map(|a| a.as_bytes().to_vec()).collect(), stdin, out: [vec![], vec![]], start: std::time::Instant::now(),
            limits: StoreLimitsBuilder::new().memory_size(memory).table_elements(200_000).instances(1).memories(1).tables(4).build() }
    }
    fn node(&self, fd: i32) -> Result<usize, Errno> { match self.fds.get(fd as usize) { Some(Fd::Node { node, .. }) => Ok(*node), Some(Fd::Closed) | None => Err(BADF), _ => Err(NOTDIR) } }
    fn walk(&self, fd: i32, p: &str) -> Result<(usize, String, Option<usize>), Errno> { self.fs.walk(self.node(fd)?, p) }
    fn write(&mut self, fd: i32, at: Option<u64>, b: &[u8]) -> Result<Result<(), Errno>, Stop> {
        Ok(match self.fds.get_mut(fd as usize) {
            Some(Fd::Out(i)) => {
                let i = *i;
                let room = MAX_OUTPUT - self.out[0].len() - self.out[1].len();
                self.out[i].extend_from_slice(&b[..b.len().min(room)]);
                if b.len() > room { return Err(Stop::TooMuchOutput) }
                Ok(())
            }
            Some(Fd::Node { node, pos, append, write, .. }) => {
                if !*write { return Ok(Err(BADF)) }
                let p = at.unwrap_or(if *append { self.fs.size(*node) } else { *pos });
                let r = self.fs.write(*node, p, b);
                if r.is_ok() && at.is_none() { *pos = p + b.len() as u64 }
                r
            }
            _ => Err(BADF),
        })
    }
    fn read(&mut self, fd: i32, at: Option<u64>, max: usize) -> Result<Vec<u8>, Errno> {
        match self.fds.get_mut(fd as usize) {
            Some(Fd::In { pos }) => { let r = &self.stdin[*pos..self.stdin.len().min(pos.saturating_add(max))]; *pos += r.len(); Ok(r.to_vec()) }
            Some(Fd::Node { node, pos, .. }) => {
                let b = self.fs.bytes(*node)?;
                let p = (at.unwrap_or(*pos)).min(b.len() as u64) as usize;
                let r = b[p..b.len().min(p.saturating_add(max))].to_vec();
                if at.is_none() { *pos += r.len() as u64 }
                Ok(r)
            }
            _ => Err(BADF),
        }
    }
}

// ---- access to the program's memory; every address is checked
type C<'a> = Caller<'a, Ctx>;
fn mem<'a>(c: &'a mut C<'_>) -> Result<(&'a mut [u8], &'a mut Ctx), Errno> {
    match c.get_export("memory") { Some(Extern::Memory(m)) => Ok(m.data_and_store_mut(c)), _ => Err(INVAL) }
}
fn span(m: &[u8], p: i32, n: u32) -> Result<std::ops::Range<usize>, Errno> {
    let a = p as u32 as usize;
    let e = a.checked_add(n as usize).ok_or(INVAL)?;
    if e > m.len() { Err(INVAL) } else { Ok(a..e) }
}
fn put(m: &mut [u8], p: i32, b: &[u8]) -> Result<(), Errno> { let r = span(m, p, b.len() as u32)?; m[r].copy_from_slice(b); Ok(()) }
fn get32(m: &[u8], p: i32) -> Result<u32, Errno> { Ok(u32::from_le_bytes(m[span(m, p, 4)?].try_into().unwrap())) }
fn text(m: &[u8], p: i32, n: i32) -> Result<String, Errno> {
    let r = span(m, p, n as u32)?;
    if r.len() > 4096 { return Err(INVAL) }
    let s = std::str::from_utf8(&m[r]).map_err(|_| INVAL)?;
    if s.contains('\0') { Err(INVAL) } else { Ok(s.into()) }
}
fn vecs(m: &[u8], p: i32, n: i32) -> Result<Vec<std::ops::Range<usize>>, Errno> {
    if !(0..=1024).contains(&n) { return Err(INVAL) }
    (0..n).map(|i| { let q = (p as u32).checked_add(i as u32 * 8).ok_or(INVAL)? as i32; let (a, l) = (get32(m, q)?, get32(m, (q as u32).checked_add(4).ok_or(INVAL)? as i32)?); span(m, a as i32, l) }).collect()
}
#[track_caller]
fn code(r: Result<(), Errno>) -> i32 {
    #[cfg(test)]
    if let Err(e) = r { if std::env::var_os("DDAYOS_TRACE").is_some() { eprintln!("wasi line {} gave {e}", std::panic::Location::caller().line()) } }
    match r { Ok(()) => OK, Err(e) => e }
}
fn stat(fs: &Fs, n: usize) -> [u8; 64] {
    let mut b = [0u8; 64];
    b[0..8].copy_from_slice(&1u64.to_le_bytes());
    b[8..16].copy_from_slice(&(n as u64 + 1).to_le_bytes());
    b[16] = if matches!(fs.nodes[n].data, Data::Dir(_)) { 3 } else { 4 };
    b[24..32].copy_from_slice(&1u64.to_le_bytes());
    b[32..40].copy_from_slice(&fs.size(n).to_le_bytes());
    b
}

fn write_vecs(mut c: C<'_>, fd: i32, at: Option<u64>, p: i32, n: i32, done: i32) -> wasmtime::Result<i32> {
    let r = (|| { let (m, ctx) = mem(&mut c)?; let mut total = 0u32; let mut at = at;
        span(m, done, 4)?;
        for v in vecs(m, p, n)? {
            let len = v.len();
            match ctx.write(fd, at, &m[v]) { Err(stop) => return Ok(Err(stop)), Ok(Err(e)) => { if total > 0 { break } return Err(e) } Ok(Ok(())) => {} }
            total = total.saturating_add(len as u32);
            if let Some(a) = &mut at { *a += len as u64 }
        }
        put(m, done, &total.to_le_bytes())?; Ok(Ok(())) })();
    match r { Ok(Ok(())) => Ok(OK), Ok(Err(stop)) => Err(stop.into()), Err(e) => Ok(e) }
}
fn read_vecs(mut c: C<'_>, fd: i32, at: Option<u64>, p: i32, n: i32, done: i32) -> i32 {
    code((|| { let (m, ctx) = mem(&mut c)?; let mut total = 0u32; let mut at = at;
        for v in vecs(m, p, n)? {
            let b = ctx.read(fd, at, v.len())?;
            m[v.start..v.start + b.len()].copy_from_slice(&b);
            total = total.saturating_add(b.len() as u32);
            if let Some(a) = &mut at { *a += b.len() as u64 }
            if b.len() < v.len() { break }
        }
        put(m, done, &total.to_le_bytes()) })())
}

pub fn link(l: &mut Linker<Ctx>) -> wasmtime::Result<()> {
    const W: &str = "wasi_snapshot_preview1";
    l.func_wrap(W, "args_sizes_get", |mut c: C<'_>, n: i32, s: i32| code((|| { let (m, x) = mem(&mut c)?; let t: usize = x.args.iter().map(|a| a.len() + 1).sum(); put(m, n, &(x.args.len() as u32).to_le_bytes())?; put(m, s, &(t as u32).to_le_bytes()) })()))?;
    l.func_wrap(W, "args_get", |mut c: C<'_>, v: i32, b: i32| code((|| { let (m, x) = mem(&mut c)?; let mut at = b as u32;
        for (i, a) in x.args.iter().enumerate() { put(m, (v as u32).wrapping_add(i as u32 * 4) as i32, &at.to_le_bytes())?; put(m, at as i32, a)?; put(m, at.wrapping_add(a.len() as u32) as i32, &[0])?; at = at.checked_add(a.len() as u32 + 1).ok_or(INVAL)?; } Ok(()) })()))?;
    l.func_wrap(W, "environ_sizes_get", |mut c: C<'_>, n: i32, s: i32| code((|| { let (m, _) = mem(&mut c)?; put(m, n, &[0; 4])?; put(m, s, &[0; 4]) })()))?;
    l.func_wrap(W, "environ_get", |_: i32, _: i32| OK)?;
    l.func_wrap(W, "clock_res_get", |mut c: C<'_>, _: i32, p: i32| code((|| put(mem(&mut c)?.0, p, &1_000_000u64.to_le_bytes()))()))?;
    l.func_wrap(W, "clock_time_get", |mut c: C<'_>, id: i32, _: i64, p: i32| code((|| { let (m, x) = mem(&mut c)?;
        // Rounded to a millisecond: a precise clock is only useful for attacks here.
        let ms = match id { 0 => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()), 1..=3 => x.start.elapsed().as_millis(), _ => return Err(INVAL) };
        put(m, p, &((ms as u64).wrapping_mul(1_000_000)).to_le_bytes()) })()))?;
    l.func_wrap(W, "random_get", |mut c: C<'_>, p: i32, n: i32| code((|| { let (m, _) = mem(&mut c)?; let r = span(m, p, n as u32)?; getrandom::fill(&mut m[r]).map_err(|_| INVAL) })()))?;
    l.func_wrap(W, "sched_yield", || OK)?;
    l.func_wrap(W, "proc_exit", |code: i32| -> wasmtime::Result<()> { Err(Stop::Exit(code).into()) })?;
    l.func_wrap(W, "proc_raise", |_: i32| NOSYS)?;
    l.func_wrap(W, "fd_write", |c: C<'_>, fd: i32, p: i32, n: i32, d: i32| write_vecs(c, fd, None, p, n, d))?;
    l.func_wrap(W, "fd_pwrite", |c: C<'_>, fd: i32, p: i32, n: i32, at: i64, d: i32| write_vecs(c, fd, Some(at as u64), p, n, d))?;
    l.func_wrap(W, "fd_read", |c: C<'_>, fd: i32, p: i32, n: i32, d: i32| read_vecs(c, fd, None, p, n, d))?;
    l.func_wrap(W, "fd_pread", |c: C<'_>, fd: i32, p: i32, n: i32, at: i64, d: i32| read_vecs(c, fd, Some(at as u64), p, n, d))?;
    l.func_wrap(W, "fd_close", |mut c: C<'_>, fd: i32| match c.data_mut().fds.get_mut(fd as usize) { Some(Fd::Closed) | None => BADF, Some(f) => { *f = Fd::Closed; OK } })?;
    l.func_wrap(W, "fd_renumber", |mut c: C<'_>, a: i32, b: i32| { let f = &mut c.data_mut().fds; let (a, b) = (a as usize, b as usize); if a >= f.len() || b >= f.len() || matches!(f[a], Fd::Closed) || matches!(f[b], Fd::Closed) { return BADF } if a != b { f[b] = std::mem::replace(&mut f[a], Fd::Closed); } OK })?;
    l.func_wrap(W, "fd_seek", |mut c: C<'_>, fd: i32, off: i64, how: i32, p: i32| code((|| { let (m, x) = mem(&mut c)?; let size = x.node(fd).map(|n| x.fs.size(n)).map_err(|e| if e == NOTDIR { SPIPE } else { e })?;
        let Some(Fd::Node { pos, .. }) = x.fds.get_mut(fd as usize) else { return Err(BADF) };
        let base = match how { 0 => 0, 1 => *pos, 2 => size, _ => return Err(INVAL) };
        let to = base.checked_add_signed(off).ok_or(INVAL)?; span(m, p, 8)?; *pos = to; put(m, p, &to.to_le_bytes()) })()))?;
    l.func_wrap(W, "fd_tell", |mut c: C<'_>, fd: i32, p: i32| code((|| { let (m, x) = mem(&mut c)?; match x.fds.get(fd as usize) { Some(Fd::Node { pos, .. }) => put(m, p, &pos.to_le_bytes()), Some(Fd::Closed) | None => Err(BADF), _ => Err(SPIPE) } })()))?;
    l.func_wrap(W, "fd_fdstat_get", |mut c: C<'_>, fd: i32, p: i32| code((|| { let (m, x) = mem(&mut c)?; let mut b = [0u8; 24];
        let (kind, flags) = match x.fds.get(fd as usize) { Some(Fd::Closed) | None => return Err(BADF), Some(Fd::Node { node, append, .. }) => (if matches!(x.fs.nodes[*node].data, Data::Dir(_)) { 3 } else { 4 }, *append as u16), _ => (2, 0) };
        b[0] = kind; b[2..4].copy_from_slice(&flags.to_le_bytes()); b[8..24].fill(0xff);
        if kind == 2 { b[8..24].copy_from_slice(&[(0x1ffffffu64 & !0x24).to_le_bytes(), [0; 8]].concat()); } // a terminal cannot seek or tell
        put(m, p, &b) })()))?;
    l.func_wrap(W, "fd_fdstat_set_flags", |mut c: C<'_>, fd: i32, f: i32| match c.data_mut().fds.get_mut(fd as usize) { Some(Fd::Node { append, .. }) => { *append = f & 1 != 0; OK } Some(Fd::Closed) | None => BADF, _ => OK })?;
    l.func_wrap(W, "fd_fdstat_set_rights", |_: i32, _: i64, _: i64| OK)?;
    l.func_wrap(W, "fd_filestat_get", |mut c: C<'_>, fd: i32, p: i32| code((|| { let (m, x) = mem(&mut c)?; let s = match x.fds.get(fd as usize) { Some(Fd::Closed) | None => return Err(BADF), Some(Fd::Node { node, .. }) => stat(&x.fs, *node), _ => { let mut b = [0; 64]; b[16] = 2; b } }; put(m, p, &s) })()))?;
    l.func_wrap(W, "fd_filestat_set_size", |mut c: C<'_>, fd: i32, n: i64| code((|| { let x = c.data_mut(); if !matches!(x.fds.get(fd as usize), Some(Fd::Node { write: true, .. })) { return Err(BADF) } let node = x.node(fd)?; x.fs.resize(node, n as u64) })()))?;
    l.func_wrap(W, "fd_filestat_set_times", |_: i32, _: i64, _: i64, _: i32| OK)?;
    l.func_wrap(W, "path_filestat_set_times", |_: i32, _: i32, _: i32, _: i32, _: i64, _: i64, _: i32| OK)?;
    l.func_wrap(W, "fd_advise", |_: i32, _: i64, _: i64, _: i32| OK)?;
    l.func_wrap(W, "fd_allocate", |_: i32, _: i64, _: i64| NOSYS)?;
    l.func_wrap(W, "fd_sync", |_: i32| OK)?;
    l.func_wrap(W, "fd_datasync", |_: i32| OK)?;
    l.func_wrap(W, "fd_prestat_get", |mut c: C<'_>, fd: i32, p: i32| code((|| { let (m, x) = mem(&mut c)?; match x.fds.get(fd as usize) { Some(Fd::Node { root: Some(r), .. }) => { let mut b = [0u8; 8]; b[4..].copy_from_slice(&(r.len() as u32).to_le_bytes()); put(m, p, &b) } _ => Err(BADF) } })()))?;
    l.func_wrap(W, "fd_prestat_dir_name", |mut c: C<'_>, fd: i32, p: i32, n: i32| code((|| { let (m, x) = mem(&mut c)?; match x.fds.get(fd as usize) { Some(Fd::Node { root: Some(r), .. }) if n as u32 as usize >= r.len() => put(m, p, r.as_bytes()), _ => Err(BADF) } })()))?;
    l.func_wrap(W, "fd_readdir", |mut c: C<'_>, fd: i32, p: i32, n: i32, cookie: i64, done: i32| code((|| { let (m, x) = mem(&mut c)?; let node = x.node(fd)?;
        let Data::Dir(d) = &x.fs.nodes[node].data else { return Err(NOTDIR) };
        let out = span(m, p, n as u32)?; let mut b: Vec<u8> = vec![];
        for (i, (name, t)) in d.iter().enumerate().skip(usize::try_from(cookie).map_err(|_| INVAL)?) {
            if b.len() >= out.len() { break }
            b.extend((i as u64 + 1).to_le_bytes()); b.extend((*t as u64 + 1).to_le_bytes()); b.extend((name.len() as u32).to_le_bytes());
            b.extend([if matches!(x.fs.nodes[*t].data, Data::Dir(_)) { 3 } else { 4 }, 0, 0, 0]); b.extend(name.as_bytes());
        }
        b.truncate(out.len()); m[out.start..out.start + b.len()].copy_from_slice(&b); put(m, done, &(b.len() as u32).to_le_bytes()) })()))?;
    l.func_wrap(W, "path_open", |mut c: C<'_>, fd: i32, _: i32, p: i32, n: i32, how: i32, rights: i64, _: i64, flags: i32, res: i32| code((|| { let (m, x) = mem(&mut c)?;
        span(m, res, 4)?;
        let path = text(m, p, n)?; let (parent, name, found) = x.walk(fd, &path)?;
        let (creat, dir, excl, trunc) = (how & 1 != 0, how & 2 != 0, how & 4 != 0, how & 8 != 0);
        let write = rights & (1 << 6 | 1 << 22) != 0; // fd_write, fd_filestat_set_size
        let slot = x.fds.iter().skip(3).position(|f| matches!(f, Fd::Closed)).map(|i| i + 3).unwrap_or(x.fds.len());
        if slot >= 256 { return Err(MFILE) }
        let node = match found {
            Some(_) if creat && excl => return Err(EXIST),
            Some(t) => {
                let is_dir = matches!(x.fs.nodes[t].data, Data::Dir(_));
                if dir && !is_dir { return Err(NOTDIR) }
                if is_dir && (trunc || (write && !dir && rights & (1 << 14) == 0)) { return Err(ISDIR) }
                if !is_dir && (write || trunc) && !x.fs.nodes[t].writable { return Err(ROFS) }
                if trunc { x.fs.resize(t, 0)?; }
                t
            }
            None if creat && !dir => x.fs.create(parent, &name, Data::File(vec![]))?,
            None => return Err(NOENT),
        };
        let is_file = !matches!(x.fs.nodes[node].data, Data::Dir(_));
        let f = Fd::Node { node, root: None, pos: 0, append: flags & 1 != 0, write: write && is_file };
        if slot == x.fds.len() { x.fds.push(f) } else { x.fds[slot] = f }
        put(m, res, &(slot as u32).to_le_bytes()) })()))?;
    l.func_wrap(W, "path_filestat_get", |mut c: C<'_>, fd: i32, _: i32, p: i32, n: i32, out: i32| code((|| { let (m, x) = mem(&mut c)?; let path = text(m, p, n)?; let t = x.walk(fd, &path)?.2.ok_or(NOENT)?; put(m, out, &stat(&x.fs, t)) })()))?;
    l.func_wrap(W, "path_create_directory", |mut c: C<'_>, fd: i32, p: i32, n: i32| code((|| { let (m, x) = mem(&mut c)?; let path = text(m, p, n)?; let (parent, name, found) = x.walk(fd, &path)?; if found.is_some() { return Err(EXIST) } x.fs.create(parent, &name, Data::Dir(BTreeMap::new())).map(|_| ()) })()))?;
    l.func_wrap(W, "path_unlink_file", |mut c: C<'_>, fd: i32, p: i32, n: i32| code((|| { let (m, x) = mem(&mut c)?; let path = text(m, p, n)?; let (parent, name, found) = x.walk(fd, &path)?; let t = found.ok_or(NOENT)?; if matches!(x.fs.nodes[t].data, Data::Dir(_)) { return Err(ISDIR) } x.fs.unlink(parent, &name) })()))?;
    l.func_wrap(W, "path_remove_directory", |mut c: C<'_>, fd: i32, p: i32, n: i32| code((|| { let (m, x) = mem(&mut c)?; let path = text(m, p, n)?; let (parent, name, found) = x.walk(fd, &path)?; if name.is_empty() { return Err(ACCES) }
        match &x.fs.nodes[found.ok_or(NOENT)?].data { Data::Dir(d) if d.is_empty() => {} Data::Dir(_) => return Err(NOTEMPTY), _ => return Err(NOTDIR) } x.fs.unlink(parent, &name) })()))?;
    l.func_wrap(W, "path_rename", |mut c: C<'_>, fd: i32, p: i32, n: i32, fd2: i32, p2: i32, n2: i32| code((|| { let (m, x) = mem(&mut c)?; let (a, b) = (text(m, p, n)?, text(m, p2, n2)?);
        let (from, name, t) = x.walk(fd, &a)?; let (to, name2, old) = x.walk(fd2, &b)?; let t = t.ok_or(NOENT)?;
        if name.is_empty() || name2.is_empty() { return Err(ACCES) }
        if !x.fs.nodes[from].writable || !x.fs.nodes[to].writable { return Err(ROFS) }
        if old == Some(t) { return Ok(()) }
        if name2.len() > 255 || x.fs.inside(t, to) { return Err(INVAL) }
        let dir = matches!(x.fs.nodes[t].data, Data::Dir(_));
        if let Some(o) = old { match (&x.fs.nodes[o].data, dir) { (Data::Dir(d), true) if d.is_empty() => {} (Data::Dir(_), true) => return Err(NOTEMPTY), (Data::Dir(_), false) => return Err(ISDIR), (_, true) => return Err(NOTDIR), _ => {} } x.fs.unlink(to, &name2)?; }
        if let Data::Dir(d) = &mut x.fs.nodes[from].data { d.remove(&name); }
        if let Data::Dir(d) = &mut x.fs.nodes[to].data { d.insert(name2, t); }
        Ok(()) })()))?;
    // No links at all: nothing to follow, nothing to escape through.
    l.func_wrap(W, "path_link", |_: i32, _: i32, _: i32, _: i32, _: i32, _: i32, _: i32| NOSYS)?;
    l.func_wrap(W, "path_symlink", |_: i32, _: i32, _: i32, _: i32, _: i32| NOSYS)?;
    l.func_wrap(W, "path_readlink", |mut c: C<'_>, fd: i32, p: i32, n: i32, _: i32, _: i32, _: i32| code((|| { let (m, x) = mem(&mut c)?; let path = text(m, p, n)?; x.walk(fd, &path)?.2.ok_or(NOENT)?; Err(INVAL) })()))?;
    // Waiting: only clocks. The parent ends the whole process at its deadline.
    l.func_wrap(W, "poll_oneoff", |mut c: C<'_>, p: i32, out: i32, n: i32, done: i32| { let r = (|| { let (m, _) = mem(&mut c)?;
            if !(1..=64).contains(&n) { return Err(INVAL) }
            let (mut wait, mut ev, mut first) = (None::<u64>, vec![], 0);
            for i in 0..n { let s = m[span(m, (p as u32).checked_add(i as u32 * 48).ok_or(INVAL)? as i32, 48)?].to_vec(); let mut e = [0u8; 32]; e[..8].copy_from_slice(&s[..8]); e[10] = s[8];
                if s[8] == 0 { let t = u64::from_le_bytes(s[24..32].try_into().unwrap()); if s[40] & 1 != 0 { e[8] = NOSYS as u8 } else { if wait.is_none_or(|w| t < w) { wait = Some(t); first = i as usize } } }
                ev.push((s[8], e)); }
            let ready: Vec<_> = if ev.iter().any(|(k, _)| *k != 0) { wait = None; ev.into_iter().filter(|(k, _)| *k != 0).collect() } else { ev.into_iter().skip(first).take(1).collect() };
            Ok((wait, ready)) })();
        match r { Err(e) => e, Ok((wait, ready)) => { if let Some(w) = wait { std::thread::sleep(std::time::Duration::from_nanos(w.min(3_600_000_000_000))) }
            code((|| { let (m, _) = mem(&mut c)?; for (i, (_, e)) in ready.iter().enumerate() { put(m, (out as u32).checked_add(i as u32 * 32).ok_or(INVAL)? as i32, e)?; } put(m, done, &(ready.len() as u32).to_le_bytes()) })()) } } })?;
    l.func_wrap(W, "sock_accept", |_: i32, _: i32, _: i32| NOSYS)?;
    l.func_wrap(W, "sock_recv", |_: i32, _: i32, _: i32, _: i32, _: i32, _: i32| NOSYS)?;
    l.func_wrap(W, "sock_send", |_: i32, _: i32, _: i32, _: i32, _: i32| NOSYS)?;
    l.func_wrap(W, "sock_shutdown", |_: i32, _: i32| NOSYS)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fs() -> Fs { let mut f = Fs::new(100); f.put("/in/a.txt", Some(b"hello"[..].into()), false); f.put("/work", None, true); f }
    #[test]
    fn paths_stay_inside() {
        let f = fs();
        let work = f.walk(0, "work").unwrap().2.unwrap();
        for p in ["../in/a.txt", "..", "a/../../in", "/in/a.txt", "/", "./../work"] { assert_eq!(f.walk(work, p).unwrap_err(), if p == "a/../../in" { NOENT } else { NOTCAPABLE }, "{p}") }
        assert!(f.walk(0, "in/../in/a.txt").unwrap().2.is_some());
        assert_eq!(f.walk(0, "in/a.txt/x").unwrap_err(), NOTDIR);
    }
    #[test]
    fn quota_and_read_only() {
        let mut f = fs();
        let (work, a) = (f.walk(0, "work").unwrap().2.unwrap(), f.walk(0, "in/a.txt").unwrap().2.unwrap());
        assert_eq!(f.write(a, 0, b"x"), Err(ROFS));
        assert_eq!(f.write(a, 9, b"x"), Err(ROFS));
        let inn = f.walk(0, "in").unwrap().2.unwrap();
        assert_eq!(f.create(inn, "b", Data::File(vec![])).unwrap_err(), ROFS);
        assert_eq!(f.unlink(inn, "a.txt"), Err(ROFS));
        let n = f.create(work, "b", Data::File(vec![])).unwrap();
        f.write(n, 0, &[1; 60]).unwrap();
        assert_eq!(f.write(n, 60, &[1; 41]), Err(NOSPC));
        assert_eq!(f.write(n, u64::MAX, b"xx"), Err(FBIG));
        assert_eq!(f.write(n, 1 << 40, b"x"), Err(NOSPC));
        f.resize(n, 10).unwrap();
        f.write(n, 10, &[2; 90]).unwrap();
        for i in 0..2000 { if f.create(work, &format!("f{i}"), Data::File(vec![])).is_err() { assert_eq!(i, MAX_NODES - 1); return } }
        panic!("no limit on files");
    }
}
