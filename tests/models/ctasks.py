"""Ask a running llama-server for the 30 C11 tasks, compile the answers with sandboxed clang, run and check them.
usage: ctasks.py BASE_URL CORE.cwasm USR_DIR OUT.json [thinking] [max_tokens]     (BASE_URL "rescore": check saved answers again)
Compiler errors or wrong output go back to the model once, so first-try and second-try passes are both counted."""
import json, os, re, subprocess, sys, tempfile, time, urllib.request
from concurrent.futures import ThreadPoolExecutor
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, here)
from tasks import T
HOST = os.path.join(here, "..", "clang-host", "clanghost.py")
base, core, usr, outp = sys.argv[1:5]; think = "thinking" in sys.argv; maxtok = int(sys.argv[-1]) if sys.argv[-1].isdigit() else 3000
SYS = ("Write one complete single-file C11 program for the task. Use only the C standard library, no threads, no system(). "
       "Read stdin and write stdout. Print only what is asked, no prompts. Answer with one ```c code block.")
def ask(msgs):
    body = {"messages": msgs, "max_tokens": maxtok, "temperature": 0.2, "seed": 1, "chat_template_kwargs": {"enable_thinking": think}}
    r = urllib.request.Request(base + "/v1/chat/completions", json.dumps(body).encode(), {"Content-Type": "application/json"})
    d = json.load(urllib.request.urlopen(r, timeout=1200)); return d["choices"][0]["message"].get("content") or "", d.get("usage", {}), d.get("timings", {})
norm = lambda s: "\n".join(l.rstrip() for l in s.replace("\r", "").strip("\n").split("\n")).rstrip()
def check(text, ref, inputs):
    blocks = re.findall(r"```[a-zA-Z0-9]*\n(.*?)```", text, re.S)
    if not blocks: return "no complete code block in the answer"
    with tempfile.TemporaryDirectory() as d:
        c, w = os.path.join(d, "a.c"), os.path.join(d, "a.wasm"); open(c, "w", encoding="utf8", newline="\n").write(max(blocks, key=len))
        p = subprocess.run([sys.executable, HOST, "cc", core, usr, c, w, "-std=c11", "-O1", "-Wl,-z,stack-size=8388608"], capture_output=True, text=True, encoding="utf8", errors="replace", timeout=60)
        if p.returncode or not os.path.exists(w): return "compile error:\n" + "\n".join(l for l in (p.stdout + p.stderr).split("\n") if not l.startswith("  "))[:3000]
        for i in inputs:
            f = os.path.join(d, "in"); open(f, "wb").write(i.encode())
            try: p = subprocess.run([sys.executable, HOST, "run", w, f], capture_output=True, text=True, encoding="utf8", errors="replace", timeout=10)
            except subprocess.TimeoutExpired: return f"for input {i[:200]!r} the program did not finish in 10 seconds"
            if "wasm trap" in p.stderr: return f"for input {i[:200]!r} the program crashed: " + p.stderr.split("wasm trap:")[-1].strip()[:100]
            if norm(p.stdout) != norm(ref(i)): return f"for input {i[:200]!r} the output was {p.stdout[:300]!r}, expected {ref(i)[:300]!r}"
    return ""
def one(t):
    id, prompt, ref, inputs = t; m = [{"role": "system", "content": SYS}, {"role": "user", "content": prompt}]; errs = []; tok = 0; t0 = time.time(); sp = []
    for _ in range(2):
        try: txt, u, tm = ask(m)
        except Exception as e: errs.append("request failed: " + repr(e)); break
        tok += u.get("completion_tokens", 0); sp.append(tm.get("predicted_per_second"))
        e = check(txt, ref, inputs); errs.append(e)
        if not e: break
        m += [{"role": "assistant", "content": txt}, {"role": "user", "content": "That failed: " + e + "\nGive the full corrected program."}]
    print(id, [bool(not e) for e in errs], tok, "tokens", flush=True)
    return {"id": id, "answers": [x["content"] for x in m if x["role"] == "assistant"] + [txt if sp else ""], "first": errs[0] == "", "second": errs[-1] == "", "errors": errs, "tokens": tok, "seconds": round(time.time()-t0, 1), "tok_s": sp}
def rescore(path):  # check saved answers again without asking the model
    byid = {t[0]: t for t in T}; res = json.load(open(path))
    with ThreadPoolExecutor(6) as ex: v = list(ex.map(lambda r: (check(r["answers"][0], *byid[r["id"]][2:]), check(r["answers"][-1], *byid[r["id"]][2:])), res))
    print(path, "first", sum(not a for a, _ in v), "after fix", sum(not a or not b for a, b in v), "changed:", [(r["id"], a[:80]) for r, (a, _) in zip(res, v) if (not a) != r["first"]])
if __name__ == "__main__" and base == "rescore": rescore(outp)
elif __name__ == "__main__":
    t0 = time.time(); par = int(os.environ.get("PAR", "4"))
    with ThreadPoolExecutor(par) as ex: res = list(ex.map(one, T))
    json.dump(res, open(outp, "w"), indent=1)
    print(f"first try {sum(r['first'] for r in res)}/30, after one fix {sum(r['second'] for r in res)}/30, tokens {sum(r['tokens'] for r in res)}, {time.time()-t0:.0f} s")
    for r in res:
        if not r["first"]: print(" ", r["id"], "fixed" if r["second"] else "FAILED", "|", r["errors"][-2 if r["second"] else -1][:160].replace("\n", " / "))
