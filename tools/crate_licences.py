"""Write licences of every Rust library in the host. usage: crate_licences.py HOST_DIR OUT.txt (needs cargo and the downloaded sources)"""
import glob, json, os, subprocess, sys
m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=sys.argv[1], capture_output=True, check=True).stdout); out, seen, missing = [], {}, []
for p in sorted(m["packages"], key=lambda p: p["name"]):
    if p["source"] is None: continue
    d = os.path.dirname(p["manifest_path"]); files = [f for f in glob.glob(d + "/*") if os.path.isfile(f) and os.path.basename(f).upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE"))]; refs = []
    for f in sorted(files):
        t = open(f, encoding="utf8", errors="replace").read().strip(); n = seen.setdefault(t, len(seen) + 1); refs.append(str(n))
    if not files: missing.append(p["name"])
    out.append(f"{p['name']} {p['version']}: {p['license']} (texts: {', '.join(refs) or 'none in the package'})")
open(sys.argv[2], "w", encoding="utf8", newline="\n").write("Rust libraries inside the ddayos program\n\n" + "\n".join(out) + "\n\n" + "\n\n".join(f"===== text {n} =====\n{t}" for t, n in seen.items()) + "\n")
print(len(out), "libraries,", len(seen), "texts, without a text:", missing); print("licences:", sorted({p["license"] or "?" for p in m["packages"]}))
