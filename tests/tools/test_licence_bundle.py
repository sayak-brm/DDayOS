"""Tests of tools/licence_bundle.py with small made-up folders. No internet needed. Run: python tests/tools/test_licence_bundle.py"""
import contextlib, io, json, os, re, sys, tempfile, unittest
REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."); sys.path.insert(0, os.path.join(REPO, "tools"))
import licence_bundle as lb
def item(id, dest, licence="MIT", kind="file", **k): return {"id": id, "version": "1", "kind": kind, "dest": dest, "url": f"https://example.org/{id}", "size": 1, "sha256": "0" * 64, "licence": licence, **k}
def rule(id, **k): return {"match": [id], "name": id, "licence": "MIT", "texts": ["MIT.txt"], "attribution": "Somebody", "base-pack": "yes", "share": "yes", **k}
STATUS = """Package: busybox
Status: install ok installed
Architecture: amd64
Section: utils
Version: 1:1.37.0-6+b9

Package: libc6
Status: install ok installed
Architecture: amd64
Section: libs
Source: glibc
Version: 2.41-12

Package: linux-image-6.12-amd64
Status: install ok installed
Architecture: amd64
Section: kernel
Source: linux-signed-amd64 (6.12.1+1)
Version: 6.12.1-1
Built-Using: linux (= 6.12.1-1), dwarves (= 1:1.30-2)

Package: gone
Status: deinstall ok config-files
Architecture: amd64
Version: 1
"""
LOG = """Setting up grub-efi-amd64-unsigned (2.12-9+deb13u4) ...
Setting up grub-efi-amd64-signed (1+2.12+9+deb13u4) ...
Setting up shim-unsigned:amd64 (16.1-2~deb13u1) ...
Setting up shim-signed:amd64 (1.51~1+deb13u1+16.1-2~deb13u1) ...
"""
class Bundle(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = t.name; self.texts = self.write("texts/MIT.txt", "the licence", "") and os.path.join(self.d, "texts")
        self.lock = [item("tool", "apps/tool.bin"), item("book", "docs/zim/book.zim", "UNKNOWN: not stated in the file")]
        self.facts = {"debian_not_to_pass_on": {"firmware-bad": "no source code"}, "parts": [rule("tool"), rule("book", texts=[], share="no", why="many owners", **{"base-pack": "no"}), {"id": "own", "paths": ["README.txt"], **{k: v for k, v in rule("x").items() if k != "match"}}]}
        self.write("README.txt", "hello"); self.write("apps/tool.bin", "x"); self.write("my-files/private.txt", "never look here")
    def write(self, name, text, base="folder"):
        p = os.path.join(self.d, base, *name.split("/")); os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w", encoding="utf8", newline="\n") as f: f.write(text)
        return p
    def live(self, status=STATUS, log=LOG, texts=("busybox", "libc6", "linux-image-6.12-amd64")):
        self.write("packages.status", status, "live"); self.write("lb.log", log, "live"); self.write("copyright.list", "\n".join(t + "/copyright" for t in texts) + "\n", "live"); return os.path.join(self.d, "live")
    def run_it(self, audience="private", live=None, **k): return lb.bundle(os.path.join(self.d, "folder"), audience, live, os.path.join(self.d, "out"), lock=self.lock, facts=self.facts, texts_dir=self.texts, **k)
    def stops(self, audience, live=None):
        with self.assertRaises(SystemExit) as c: self.run_it(audience, live)
        self.assertFalse(os.path.exists(os.path.join(self.d, "out")), "it must write nothing when it stops"); return str(c.exception)
    def read(self, n):
        with open(os.path.join(self.d, "out", n), encoding="utf8") as f: return f.read()

    def test_good_folder(self):
        parts, _, _, note = self.run_it(); self.assertEqual([p["id"] for p in parts], ["tool", "own"]); self.assertEqual(note, [])
        page = self.read("index.html"); self.assertIn("https://example.org/tool", page); self.assertIn('href="MIT.txt"', page); self.assertEqual(self.read("MIT.txt"), "the licence")
        self.assertNotIn("private.txt", page + self.read("index.json")); self.assertFalse(re.search(r'<(script|link|img)|src=', page), "the page must work offline")
    def test_missing_text(self):
        os.remove(os.path.join(self.texts, "MIT.txt"))
        for a in ("private", "base-pack", "share"): self.assertIn("tool: the licence text MIT.txt is missing", self.stops(a))
    def test_empty_text_counts_as_missing(self):
        self.write("MIT.txt", "", "texts"); self.assertIn("MIT.txt is missing", self.stops("share"))
    def test_no_text_named(self):
        self.facts["parts"][0]["texts"] = []; self.run_it(); __import__("shutil").rmtree(os.path.join(self.d, "out")); self.assertIn("tool: no licence text is named", self.stops("share"))
    def test_unknown_licence(self):
        self.write("docs/zim/book.zim", "x"); _, _, _, note = self.run_it(); self.assertEqual(len(note), 1); self.assertIn("book: for your own use only (many owners)", note[0]); __import__("shutil").rmtree(os.path.join(self.d, "out"))
        self.assertIn("book: many owners", self.stops("share")); self.assertIn("book", self.stops("base-pack", self.live()))
    def test_unknown_in_the_manifest_beats_the_rule(self):
        self.write("docs/zim/book.zim", "x"); self.facts["parts"][1].update(share="yes", texts=["MIT.txt"]); self.assertIn("book", self.stops("share"))
    def test_part_without_a_rule(self):
        del self.facts["parts"][0]; self.assertIn("tool: nobody has looked at its licence", self.stops("share"))
    def test_file_not_in_the_manifest(self):
        self.write("apps/extra.bin", "x"); _, _, _, note = self.run_it(); self.assertIn("apps/extra.bin: not in manifest.lock", note[0]); __import__("shutil").rmtree(os.path.join(self.d, "out"))
        self.assertIn("apps/extra.bin: not in manifest.lock", self.stops("share"))
    def test_strange_file_beside_a_download(self):
        self.lock.append(item("kit", "apps/kit", files={"a/b.js": "b.js", "a/fonts/": "fonts/"})); self.facts["parts"].append(rule("kit"))
        for n in ("b.js", "fonts/x.pbf"): self.write("apps/kit/" + n, "x")
        self.run_it("share"); __import__("shutil").rmtree(os.path.join(self.d, "out")); self.write("apps/kit/c.js", "x"); self.assertIn("apps/kit/c.js: not in manifest.lock", self.stops("share"))
    def test_folder_older_than_the_manifest(self):
        self.write("manifest.json", json.dumps({"items": [{"id": "tool", "sha256": "1" * 64}]})); self.assertIn("tool: the folder holds another version", self.stops("share"))
    def test_maps_and_own_programs(self):
        self.facts["parts"] += [rule("map-*"), rule("ddayos-*")]; self.write("docs/maps/world.pmtiles", "x"); self.write("docs/maps/maps.json", "{}"); self.write("apps/ddayos", "x")
        self.write("manifest.json", json.dumps({"maps": [{"id": "world", "file": "world.pmtiles", "licence": "ODbL", "date": "20261201"}], "built_here": [{"id": "ddayos-linux-x64", "dest": "apps/ddayos", "licence": "MIT"}]}))
        self.assertEqual({p["id"] for p in self.run_it("share")[0]}, {"tool", "own", "map-world", "ddayos-linux-x64"})
    def test_names_in_other_letters(self):
        self.facts["parts"][0].update(name="Trinkwasser für Zürich <b>", attribution="日本語 & Ελληνικά"); self.write("docs/水.zim", "x"); self.lock.append(item("wasser-水", "docs/水.zim")); self.facts["parts"].append(rule("wasser-*", texts=["Lizenz für 水.txt"])); self.write("Lizenz für 水.txt", "text", "texts")
        self.run_it("share"); page = self.read("index.html"); self.assertIn("Trinkwasser für Zürich &lt;b&gt;", page); self.assertIn("日本語 &amp; Ελληνικά", page); self.assertIn("Lizenz%20f%C3%BCr%20%E6%B0%B4.txt", page); self.assertIn("wasser-水", self.read("index.json"))
    def test_base_pack(self):
        self.lock.append(item("later", "docs/later.zim")); self.facts["parts"].append(rule("later", why="fetched by the wizard", **{"base-pack": "no"}))
        _, pk, src, _ = self.run_it("base-pack", self.live(), sources_in="Copies are in sources.tar."); md = self.read("SOURCES.md")
        self.assertEqual(len(pk), 3 + 4); self.assertEqual(src[("linux", "6.12.1-1")], ["linux-image-6.12-amd64"])
        for line in ("Copies are in sources.tar.", "[busybox 1:1.37.0-6](https://snapshot.debian.org/package/busybox/1%3A1.37.0-6/)", "[glibc 2.41-12]", "[linux 6.12.1-1]", "[dwarves 1:1.30-2]", "[linux-signed-amd64 6.12.1+1]", "[shim 16.1-2~deb13u1]", "[shim-signed 1.51~1+deb13u1]", "[grub2 2.12-9+deb13u4]", "[grub-efi-amd64-signed 1+2.12+9+deb13u4]"): self.assertIn(line, md)
        j = json.loads(self.read("index.json")); self.assertEqual([o["id"] for o in j["offered"]], ["book", "later"]); self.assertEqual(j["offered"][0]["share"], "no"); self.assertIn(lb.NOTICE, self.read("index.html"))
    def test_base_pack_without_the_live_system(self): self.assertIn("give --live", self.stops("base-pack"))
    def test_firmware_that_may_not_go_out(self):
        s = STATUS + "\nPackage: firmware-bad\nStatus: install ok installed\nArchitecture: all\nSection: non-free-firmware/kernel\nVersion: 1-1\n"
        self.assertIn("Debian package firmware-bad: no source code", self.stops("base-pack", self.live(s, texts=("busybox", "libc6", "linux-image-6.12-amd64", "firmware-bad"))))
    def test_package_without_copyright_file(self): self.assertIn("Debian package libc6: no copyright file", self.stops("base-pack", self.live(texts=("busybox", "linux-image-6.12-amd64"))))
    def test_wrong_architecture(self): self.assertIn("Debian package libc6: unexpected architecture i386", self.stops("base-pack", self.live(STATUS.replace("Architecture: amd64\nSection: libs", "Architecture: i386\nSection: libs"))))
    def test_no_boot_loader_in_the_log(self): self.assertIn("GRUB and shim are not known", self.stops("base-pack", self.live(log="nothing here")))
    def test_plain_list_has_no_sources(self):
        self.write("filesystem.packages", "libc6:amd64\t2.41-12\nbusybox\t1:1.37.0-6+b9\nlibx:i386\t1\n", "plain"); m = self.stops("base-pack", os.path.join(self.d, "plain"))
        self.assertIn("no names of source packages", m); self.assertIn("Debian package libx: unexpected architecture i386", m); self.assertNotIn("libc6: unexpected", m)

class Packages(unittest.TestCase):
    def test_rebuilds(self):
        for v, want in (("1.2-3+b1", "1.2-3"), ("1:2.75-10+deb13u1+b3", "1:2.75-10+deb13u1"), ("2.12-9+deb13u4", "2.12-9+deb13u4"), ("1.0+b2-1", "1.0+b2-1"), ("3+b12", "3")): self.assertEqual(lb.no_rebuild(v), want)
    def test_named_source_version_is_kept(self):
        p = lb.packages("Package: a\nArchitecture: amd64\nSource: b (1.0-1)\nVersion: 2:9-1+b4\n")[0]; self.assertEqual(p["sources"], [("b", "1.0-1")])
    def test_several_sources(self):
        p = lb.packages("Package: age\nArchitecture: amd64\nVersion: 1.2.1-1+b5\nBuilt-Using: golang-1.24 (= 1.24.4-1),\n golang-x (= 1:0.25.0-1)\nStatic-Built-Using: rust-a (= 1.0.2-2), golang-1.24 (= 1.24.4-1)\n")[0]
        self.assertEqual(p["sources"], [("age", "1.2.1-1"), ("golang-1.24", "1.24.4-1"), ("golang-x", "1:0.25.0-1"), ("rust-a", "1.0.2-2")])
    def test_removed_packages_do_not_count(self): self.assertNotIn("gone", [p["package"] for p in lb.packages(STATUS)])
    def test_windows_line_ends(self): self.assertEqual(lb.packages(STATUS.replace("\n", "\r\n")), lb.packages(STATUS))
    def test_damaged_list(self):
        for t in ("libc6\n", "Package: a\nArchitecture: all\n"):
            with self.assertRaises(SystemExit): lb.packages(t)

class Fetch(unittest.TestCase):
    """The internet is replaced by a small dictionary."""
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = t.name; tar = b"the source"; h = lambda b, k: __import__("hashlib").new(k, b).hexdigest(); self.sum = h(tar, "sha256")
        dsc = f"Format: 3.0\nChecksums-Sha256:\n {self.sum} 10 a_1.tar.xz\nFiles:\n x 10 a_1.tar.xz\n".encode()
        info = {h(b, "sha1"): [{"name": n, "size": len(b), "archive_name": "debian"}] for n, b in (("a_1.dsc", dsc), ("a_1.tar.xz", tar))}
        self.web = {"https://snapshot.debian.org/mr/package/a/1%3A1/srcfiles?fileinfo=1": json.dumps({"fileinfo": info, "result": [{"hash": k} for k in info]}).encode(), **{f"https://snapshot.debian.org/file/{h(b, 'sha1')}": b for b in (dsc, tar)}, "https://example.org/k.tgz": b"kit"}
        old = lb.urllib.request.urlopen; self.addCleanup(setattr, lb.urllib.request, "urlopen", old); lb.urllib.request.urlopen = self.open; self.asked = []
    def open(self, q, timeout=0):
        self.asked.append(q.full_url)
        if q.full_url not in self.web: raise lb.urllib.error.HTTPError(q.full_url, 404, "no", {}, None)
        return io.BytesIO(self.web[q.full_url])
    def go(self, src=None, download=False, size=3):
        o = io.StringIO()
        with contextlib.redirect_stdout(o): lb.fetch_sources(self.d, src or {("a", "1:1"): ["x"]}, [{"id": "kit", "sources": [{"name": "k.tgz", "url": "https://example.org/k.tgz", "size": size}]}], download)
        return o.getvalue()
    def test_print_only(self):
        t = self.go(); self.assertIn("1 Debian source packages with 2 files, 1 other files", t); self.assertEqual(os.listdir(self.d), ["sources.json"]); self.assertEqual(len(self.asked), 1); self.go(); self.assertEqual(len(self.asked), 1, "the list is kept")
    def test_download(self):
        self.go(download=True); self.assertEqual(sorted(os.listdir(os.path.join(self.d, "debian", "a_1%3a1"))), ["a_1.dsc", "a_1.tar.xz"]); self.assertEqual(os.listdir(os.path.join(self.d, "other")), ["k.tgz"])
    def test_file_known_under_another_name(self):
        u = next(iter(self.web)); self.web[u] = self.web[u].replace(b'"a_1.tar.xz"', b'"other_9.tar.xz"'); self.go(download=True); self.assertEqual(sorted(os.listdir(os.path.join(self.d, "debian", "a_1%3a1"))), ["a_1.dsc", "a_1.tar.xz"])
    def test_damaged_download(self):
        k = next(u for u in self.web if self.web[u] == b"the source"); self.web[k] = b"something else"
        with self.assertRaises(SystemExit) as c: self.go(download=True)
        self.assertIn("checksum mismatch", str(c.exception))
    def test_dsc_names_another_checksum(self):
        os.makedirs(os.path.join(self.d, "s")); w = lambda n, x: open(os.path.join(self.d, "s", n), "w").write(x) and None
        w("a.tar", "x"); w("a.dsc", "Checksums-Sha256:\n " + "0" * 64 + " 1 a.tar\n")
        with self.assertRaises(SystemExit) as c: lb.check_dsc(os.path.join(self.d, "s"))
        self.assertIn("checksum mismatch: a.tar", str(c.exception))
    def test_source_not_found(self):
        o = io.StringIO()
        with self.assertRaises(SystemExit), contextlib.redirect_stdout(o): lb.fetch_sources(self.d, {("nope", "1"): ["x"]}, [], False)
        self.assertIn("NOT FOUND on snapshot.debian.org: nope 1", o.getvalue())

class Repository(unittest.TestCase):
    """The real lists of this repository belong together."""
    def setUp(self): self.facts = lb.load(os.path.join(REPO, "tools", "licences.json")); self.lock = lb.load(os.path.join(REPO, "manifest.lock"))["items"]
    def test_every_part_has_a_rule(self): self.assertEqual([i["id"] for i in self.lock if not lb.rule_for(self.facts["parts"], i["id"])], [])
    def test_every_text_is_there(self): self.assertEqual(sorted({t for r in self.facts["parts"] for t in r["texts"] if not os.path.isfile(os.path.join(REPO, "stick", "licenses", t))}), [])
    def test_verdicts(self):
        for r in self.facts["parts"]:
            self.assertIn(r["base-pack"], ("yes", "no")); self.assertIn(r["share"], ("yes", "no")); self.assertTrue(r["texts"] or r["share"] == "no", r["name"]); self.assertTrue(r["share"] == "yes" or r.get("why"), r["name"])
    def test_limine_is_the_one_the_image_uses(self):
        v = next(r["version"] for r in self.facts["parts"] if r.get("id") == "limine")
        with open(os.path.join(REPO, "image", "make-stick.sh"), encoding="utf8") as f: self.assertIn(f"/v{v}/limine-binary.tar.xz", f.read())
if __name__ == "__main__": unittest.main()
