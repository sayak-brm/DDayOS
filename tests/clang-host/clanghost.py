"""Milestone 0 test host: runs YoWASP clang (a WASI preview 1 program) inside wasmtime.

usage: clanghost.py precompile CORE.wasm OUT.cwasm        time wasmtime's own compile step
       clanghost.py cc CORE.cwasm USR_DIR SRC.c OUT.wasm [clang flags...]
       clanghost.py run PROG.wasm [stdin file]
Only for measuring. The .cwasm here is made by this script on this PC, never taken from elsewhere.
"""
import os, re, shutil, sys, tempfile, time
import wasmtime as w

def config():
    c = w.Config(); c.wasm_exceptions = True
    return c

def call(engine, linker, module, argv, dirs, limit, out, err, stdin=None):
    s = w.Store(engine); s.set_limits(memory_size=limit)
    wasi = w.WasiConfig(); wasi.argv = argv; wasi.stdout_file = out; wasi.stderr_file = err
    if stdin: wasi.stdin_file = stdin
    for host, guest, ro in dirs:
        wasi.preopen_dir(host, guest, fs_mutable=not ro)
    s.set_wasi(wasi)
    inst = linker.instantiate(s, module)
    code = 0
    try: inst.exports(s)["_start"](s)
    except w.ExitTrap as e: code = e.code
    m = inst.exports(s).get("memory")
    return code, (m.data_len(s) if m else 0)

def main():
    a = sys.argv[1:]; t = time.perf_counter()
    lap = lambda n: print(f"  {n}: {time.perf_counter()-t:.2f} s", file=sys.stderr)
    e = w.Engine(config())
    if a[0] == "precompile":
        m = w.Module(e, open(a[1], "rb").read()); lap("wasmtime compile")
        b = m.serialize(); open(a[2], "wb").write(b); lap(f"serialized {len(b)/2**20:.0f} MiB"); return 0
    l = w.Linker(e); l.define_wasi()
    tmp = tempfile.mkdtemp(prefix="ddayos-"); out, err = os.path.join(tmp, "o"), os.path.join(tmp, "e")
    show = lambda p, f: (f.write(open(p, "rb").read().decode("utf8", "replace")[:1 << 20]))
    try:
        if a[0] == "run":
            m = w.Module(e, open(a[1], "rb").read()); lap("compile program")
            code, mem = call(e, l, m, ["prog"], [], 256 << 20, out, err, a[2] if len(a) > 2 else None)
            show(out, sys.stdout); show(err, sys.stderr); lap(f"exit {code}, memory {mem>>20} MiB"); return code
        core, usr, src, dst, *flags = a[1:]
        m = w.Module.deserialize_file(e, core); lap("load compiler")
        work = os.path.join(tmp, "work"); os.mkdir(work); os.mkdir(os.path.join(tmp, "tmp"))
        shutil.copy(src, os.path.join(work, "main.c"))
        dirs = [(usr, "/usr", True), (work, "/work", False), (os.path.join(tmp, "tmp"), "/tmp", False)]
        args = ["clang", *flags, "/work/main.c", "-o", "/work/out.wasm"]
        code, _ = call(e, l, m, ["yowasp-llvm", args[0], "-###", *args[1:]], dirs, 1 << 30, out, err)
        plan = open(err).read()
        cmds = [[x or re.sub(r'\\(["$\\])', r"\1", y) for x, y in re.findall(r' (?:([^ "]+)|"((?:[^"\\$]|\\["\\$])+)")', ln)]
                for ln in plan.splitlines() if ln.startswith(' "')]
        lap(f"plan, {len(cmds)} steps")
        if code or not cmds: print(plan[:8192], file=sys.stderr); return code or 1
        for c in cmds:
            code, mem = call(e, l, m, ["yowasp-llvm", *c], dirs, 2 << 30, out, err)
            show(out, sys.stdout); show(err, sys.stderr); lap(f"{c[0]} exit {code}, memory {mem>>20} MiB")
            if code: return code
        shutil.copy(os.path.join(work, "out.wasm"), dst); return 0
    finally: shutil.rmtree(tmp, ignore_errors=True)
sys.exit(main())
