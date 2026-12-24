"""Is the project ready for a release? The release workflow runs this first; it changes nothing.
usage: check_release.py [RELEASE_JSON ...]      the lists of the releases that are already published
Looks at wizard/release-key.pub, wizard/backup-key.pub, wizard/release-numbers.json and, after a change of the key, wizard/keys.json.
Whether keys.json is really signed with the backup key is checked by  cargo test  in wizard/."""
import base64, json, os, sys
W = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "wizard"); bad = []
def text(n):
    try:
        with open(os.path.join(W, n), encoding="utf8") as f: return f.read()
    except FileNotFoundError: return None
def key(n):
    t = text(n) or ""; k = next((l.strip() for l in t.splitlines() if l.strip() and not l.startswith("untrusted comment")), "")
    if "TEST KEY" in t: bad.append(f"wizard/{n} still holds a test key."); return k
    if not k: bad.append(f"wizard/{n} has no key yet."); return k
    # minisign 2.0 makes another kind of key by default, which the wizard cannot read
    try: good = k.startswith("RW") and len(base64.b64decode(k, validate=True)) == 42
    except ValueError: good = False
    if not good: bad.append(f"wizard/{n} is not an Ed25519 key of minisign: it must start with RW. Make it with  minisign -G -E.")
    return k
def main():
    release, backup = key("release-key.pub"), key("backup-key.pub"); n = json.loads(text("release-numbers.json")); serial, notice = n["serial"], n["notice"]
    if release and release == backup: bad.append("The release key and the backup key are the same.")
    if type(serial) is not int or type(notice) is not int or serial < 1 or notice < 0: sys.exit("::error::wizard/release-numbers.json needs two whole numbers.")
    last = 0
    for p in sys.argv[1:]:
        with open(p, encoding="utf8") as f: last = max(last, json.load(f)["serial"])
    if serial <= last: bad.append(f"The serial in wizard/release-numbers.json is {serial}, but number {last} is already published. Set it to {last + 1}.")
    # a slip of the pen cannot be taken back: wizards remember the highest number they have seen
    if serial > last + 100: bad.append(f"The serial in wizard/release-numbers.json is {serial}, far above the last one, {last}. Set it to {last + 1}.")
    k, sig = text("keys.json"), text("keys.json.minisig")
    if (k is None) != (sig is None): bad.append("wizard/keys.json and wizard/keys.json.minisig belong together, and one is missing.")
    elif k is None:
        if notice: bad.append("wizard/release-numbers.json names a key notice, but wizard/keys.json is missing.")
    else:
        k = json.loads(k)
        if k.get("number") != notice: bad.append(f"wizard/keys.json is number {k.get('number')}, but wizard/release-numbers.json says {notice}.")
        if k.get("release_key") != release: bad.append("wizard/keys.json names another key than wizard/release-key.pub.")
    for b in bad: print(f"::error::{b} See RELEASING.md.")
    if bad: sys.exit(1)
    print(f"Ready: release number {serial}, after {last}. Key notice: {notice or 'none'}.")
main()
