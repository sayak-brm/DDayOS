"""Test plan, row "Keys": save a made-up key in DDayOS, use it, then search the whole stick, logs, process lists and memory-backed folders for it.
usage: python3 keys.py [DDAYOS_FOLDER] [--changed] [--raw]
  Booted: copy this file to my-files and run  python3 /media/ddayos/my-files/keys.py     Windows, plugged in:  python keys.py F:\\
  --changed  search only files that changed during the test, not all 20 GB of the stick
  --raw      booted only: also read the stick's data partition block by block, which finds deleted files. The stick only, never a disk inside the PC
tests/host/ui.py checks the same key rules through the page in Chrome. This test needs no browser, adds the vault, the passphrase, other spellings of the key and the search."""
import base64, http.server, json, os, re, secrets, shutil, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request

WIN = os.name == "nt"; MIB = 1 << 20
KEY = "sk-MARKER-" + secrets.token_hex(16)                                   # made up, new for every run
PASS = "marker-" + "-".join(secrets.token_hex(3) for _ in range(5))          # the passphrase of the test vault must not stay anywhere either
CONTROL = "sk-CONTROL-" + secrets.token_hex(16)                              # put in plain sight on purpose: a search that misses it proves nothing
fails, lines, not_done = 0, [], []
def ok(name, value, detail=""):
    global fails
    if not value: fails += 1
    lines.append({"text": name, "result": "pass" if value else "fail", "detail": str(detail)}); print(("PASS " if value else "FAIL ") + name + ("   %s" % detail if detail and not value else ""), flush=True)

def spellings(s):
    """The ways a program could have written it: plain, two bytes a letter, hex, and base64 at each of its three positions."""
    b = s.encode(); out = {b, s.encode("utf-16-le"), b.hex().encode(), b.hex().upper().encode()}
    for shift in range(3):
        t = base64.b64encode(b"\0" * shift + b); out.add(t[(shift * 8 + 5) // 6: -4])   # without the letters that depend on the neighbours
    return sorted(out)
WANTED = {"key": spellings(KEY), "passphrase": spellings(PASS)}

def hits(data, wanted=None): return [n for n, w in (wanted or WANTED).items() if any(x in data for x in w)]
def in_stream(read, wanted=None, step=8 * MIB):
    found, tail, n = set(), b"", 0
    while True:
        b = read(step)
        if not b: return found, n
        n += len(b); found.update(hits(tail + b, wanted)); tail = b[-256:]
def in_file(p, wanted=None):
    try:
        with open(p, "rb", buffering=0) as f: return in_stream(f.read, wanted)
    except OSError: return None, 0
def files(top, skip=()):
    for d, dirs, names in os.walk(top, onerror=lambda e: None):
        dirs[:] = [x for x in dirs if os.path.join(d, x) not in skip and not os.path.islink(os.path.join(d, x))]
        for n in names:
            p = os.path.join(d, n)
            try: s = os.lstat(p)
            except OSError: continue
            if (s.st_mode & 0o170000) == 0o100000: yield p, s

def run(*a, root=False, limit=120):
    if root and not WIN and os.geteuid() != 0: a = ("sudo", "-n") + a
    try: r = subprocess.run(a, stdin=subprocess.DEVNULL, capture_output=True, timeout=limit); return r.stdout if r.returncode == 0 or r.stdout else None
    except (OSError, subprocess.TimeoutExpired): return None

def process_list():
    """Command lines, and on Linux also the environment of every process."""
    if WIN: return run("powershell.exe", "-NoProfile", "-Command", "Get-CimInstance Win32_Process | ForEach-Object { $_.CommandLine }")
    return run("sh", "-c", "for p in /proc/[0-9]*; do cat $p/cmdline $p/environ 2>/dev/null; done; true", root=True)

def search_pc(when, since):
    p = process_list()
    if p is None and not WIN: p = run("sh", "-c", "cat /proc/[0-9]*/cmdline /proc/[0-9]*/environ 2>/dev/null; true"); not_done.append("processes of other users")
    ok("%s: not in any command line%s" % (when, "" if WIN else " or environment"), p and not hits(p), hits(p or b"") or "nothing could be read" if not p or hits(p) else "")
    if WIN: tops = [tempfile.gettempdir()]
    else:
        log = run("journalctl", "-b", "--no-pager", "-o", "export", root=True, limit=180)
        if log: ok("%s: not in the system log" % when, not hits(log), hits(log))
        else: not_done.append("system log")
        tops = ["/tmp", "/var/tmp", "/dev/shm", "/var/log", "/run/user", os.path.expanduser("~")]
    seen, bad = 0, []
    for t in tops:
        for f, s in files(t, skip=("/run/user/%s/gvfs" % getattr(os, "getuid", int)(),)):
            if s.st_mtime < since or s.st_size > 512 * MIB: continue
            h, _ = in_file(f); seen += h is not None
            if h: bad.append(os.path.basename(f))
    ok("%s: not in temporary, memory-backed and home folders (%d changed files)" % (when, seen), not bad, bad)

# ---- the made-up service. The key may arrive here and nowhere else
got = []
class Service(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_POST(self):
        b = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}"); a = self.headers.get("Authorization", ""); got.append((self.server.server_port, self.path, a == "Bearer " + KEY))
        if b.get("model") == "elsewhere": self.send_response(302); self.send_header("Location", "http://127.0.0.1:%d/stolen" % other.server_port); self.end_headers(); return
        if b.get("model") == "repeats": self.send_response(401); self.end_headers(); self.wfile.write(json.dumps({"error": {"message": "wrong key " + a}}).encode()); return
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.end_headers(); self.wfile.write(b'data: {"choices":[{"delta":{"content":"Hello from afar"}}]}\n\ndata: [DONE]\n\n')
    do_GET = do_POST
def listen(): s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Service); threading.Thread(target=s.serve_forever, daemon=True).start(); return s

def find_root(args):
    d = os.path.abspath(args[0]) if args else os.path.dirname(os.path.abspath(__file__))
    while not os.path.isdir(os.path.join(d, "apps", "win-x64" if WIN else "linux-x64")):
        if os.path.dirname(d) == d: sys.exit("The DDayOS folder was not found. Give it as the first word.")
        d = os.path.dirname(d)
    return d

def raw_partition(root):
    """The data partition of the stick this system was started from, or nothing."""
    text = lambda *a: (run(*a) or b"").decode().strip()
    part, live = text("findmnt", "-nro", "SOURCE", "-T", root), text("findmnt", "-nro", "SOURCE", "/run/live/medium")
    disk = lambda p: text("lsblk", "-nro", "PKNAME", os.path.realpath(p)) if p.startswith("/dev/") else ""
    return part if disk(part) and disk(part) == disk(live) else None

def main(argv):
    global other
    flags = {a for a in argv if a.startswith("--")}; root = find_root([a for a in argv if not a.startswith("--")])
    if flags - {"--changed", "--raw"}: sys.exit(__doc__)
    exe = os.path.join(root, "apps", "win-x64", "ddayos.exe") if WIN else os.path.join(root, "apps", "linux-x64", "ddayos")
    vault, mine = os.path.join(root, "my-files", "vault.age"), not os.path.exists(os.path.join(root, "my-files", "vault.age"))
    if not mine: print("There is a vault with saved keys on this stick. It is left alone, so saving is not tested here."); not_done.append("saving in the vault")
    work = tempfile.mkdtemp(prefix="keys-test-"); since = time.time() - 2; svc, other = listen(), listen(); base = "http://127.0.0.1:%d/v1" % svc.server_port
    log = open(os.path.join(work, "ddayos.log"), "wb+"); env = dict(os.environ, **({} if WIN else {"LD_LIBRARY_PATH": os.path.dirname(exe)}))
    try: p = subprocess.Popen([exe, "nobrowser", "docs", "--root", root], stdin=subprocess.PIPE, stdout=log, stderr=log, env=env)
    except OSError as e: shutil.rmtree(work, ignore_errors=True); return finish(root, "unknown", "DDayOS did not start (%s). Windows may block it" % (e.strerror or type(e).__name__))
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def api(path, body=None):
        r = urllib.request.Request(url + "api/" + path, None if body is None else json.dumps(body).encode(), {"Content-Type": "application/json"})
        try: return opener.open(r, timeout=120).read().decode()
        except urllib.error.HTTPError as e: return e.read().decode()
    ask = lambda name: api("chat", {"messages": [{"role": "user", "content": "hello"}], "service": name})
    try:
        url = None
        for _ in range(240):
            with open(log.name, "rb") as f: m = re.search(rb"Open: (http://127\S+)", f.read())
            if m: url = m[1].decode(); break
            if p.poll() is not None: return finish(root, "unknown", "DDayOS ended by itself")
            time.sleep(0.5)
        if not url: return finish(root, "unknown", "DDayOS did not show its address")
        # the search itself must work: plant the control value in a file and in a command line
        plain = os.path.join(root, "my-files", "keys-test-control.txt"); control = {"control": spellings(CONTROL)}
        with open(plain, "w") as f: f.write("x" * 9000 + base64.b64encode(b"ab" + CONTROL.encode()).decode())
        q = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)", CONTROL])
        try: ok("control: the search finds a value in a file and in a command line", in_file(plain, control)[0] == {"control"} and hits(process_list() or b"", control) == ["control"])
        finally: q.kill(); q.wait(); os.remove(plain)
        written = [CONTROL.encode(), CONTROL.encode("utf-16-le"), CONTROL.encode().hex().encode(), CONTROL.encode().hex().upper().encode()] + [base64.b64encode(b"q" * i + CONTROL.encode() + b"zz") for i in range(3)]
        ok("control: the search knows %d ways to write a value" % len(written), all(hits(b"." * 50 + w + b".", control) for w in written) and not hits(KEY.encode(), control))

        for name in ("ok", "elsewhere", "repeats"): api("service", {"name": name, "base": base, "model": name, "key": KEY})
        ok("the service gets the key and its answer arrives", "Hello from afar" in ask("ok") and got == [(svc.server_port, "/v1/chat/completions", True)], got)
        ask("elsewhere"); ok("a service cannot send the key on to another address", not [g for g in got if g[0] == other.server_port], got)
        t = ask("repeats"); ok("a service that repeats the key: DDayOS hides it", not hits(t.encode()) and "key hidden" in t, t[-200:].replace(KEY, "THE KEY"))
        ok("the status of DDayOS does not hold the key", not hits(api("status").encode()))
        if mine:
            ok("a weak passphrase is refused and nothing is saved", "error" in json.loads(api("service", {"name": "weak", "base": base, "model": "ok", "key": KEY, "save": True, "pass": "password"})) and not os.path.exists(vault))
            ok("the key is saved in the vault", "error" not in json.loads(api("service", {"name": "kept", "base": base, "model": "ok", "key": KEY, "save": True, "pass": PASS})) and os.path.exists(vault))
            api("vault/lock", {}); n = len(got); t = ask("kept"); ok("locked: the key cannot be used", len(got) == n and "error" in t)
            ok("a wrong passphrase does not open the vault", "error" in json.loads(api("vault/unlock", {"pass": PASS + "x"})))
            api("vault/unlock", {"pass": PASS}); ok("unlocked: the key works again", "Hello from afar" in ask("kept") and got[-1][2])
        search_pc("in use", since)
        p.stdin.write(b"\n"); p.stdin.flush()
        try: p.wait(30); ended = True
        except subprocess.TimeoutExpired: ended = False
        ok("DDayOS stops on Enter", ended); time.sleep(1); search_pc("after closing", since)

        print("     searching the stick...", flush=True); n = size = 0; bad, unread, told = [], [], time.time()
        for f, s in files(root):
            if "--changed" in flags and s.st_mtime < since: continue
            h, k = in_file(f); n += 1; size += k
            if h is None: unread.append(os.path.relpath(f, root))
            elif h: bad.append(os.path.relpath(f, root))
            if time.time() - told > 20: told = time.time(); print("     %.1f GB" % (size / 1e9), flush=True)
        ok("the stick: not in any of %d files, %.2f GB" % (n, size / 1e9), n and not bad and not unread, "found in %s, not readable: %s" % (bad, unread[:5]) if bad or unread else "")
        scope = "whole stick, %d files" % n if "--changed" not in flags else "changed files only"
        if "--changed" in flags: not_done.append("files that did not change")
        if mine: os.remove(vault)
        if "--raw" in flags:
            part = None if WIN else raw_partition(root)
            if not part: not_done.append("deleted files (this is not the stick the system was started from)")
            else:
                run("sync"); d = subprocess.Popen((["sudo", "-n"] if os.geteuid() else []) + ["dd", "if=" + part, "bs=8M", "iflag=direct"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL)
                h, k = in_stream(d.stdout.read); ok("the stick block by block, with deleted files, %.1f GB" % (k / 1e9), k and d.wait() == 0 and not h, h); scope += " and all blocks"
        else: not_done.append("deleted files (--raw)")
        return finish(root, "fail" if fails else "pass", scope)
    finally:
        if p.poll() is None: p.kill(); p.wait()
        log.close(); shutil.rmtree(work, ignore_errors=True)
        if mine and os.path.exists(vault): os.remove(vault)                    # only the vault that this test made

def finish(root, result, scope):
    out = os.path.join(root, "my-files", "reports"); os.makedirs(out, exist_ok=True); made = time.strftime("%Y%m%d-%H%M%S")
    d = {"format": 1, "system": "keys", "made": made, "state": "finished", "on": "Windows" if WIN else "booted DDayOS" if os.path.exists("/run/live/medium") else "Linux", "result": result, "scope": scope, "lines": lines, "not_searched": sorted(set(not_done))}
    text = json.dumps(d, indent=1) + "\n"; assert not hits(text.encode())
    with open(os.path.join(out, "keys-%s.json" % made), "w", encoding="utf-8") as f: f.write(text)
    print("\n%s: %s%s\nWritten to my-files/reports/keys-%s.json" % (result.upper(), scope, ". Not searched: " + ", ".join(d["not_searched"]) if d["not_searched"] else "", made)); return 0 if result == "pass" else 1

if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
