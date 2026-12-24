"""The day of the Debian packages in the live system. It is written in image/snapshot-date, and image/build-live.sh builds from that day only.
usage: snapshot_date.py                      show the date, how old it is, and what Debian has for it
       snapshot_date.py newest               move to the newest day that is complete
       snapshot_date.py 20261224T143313Z     move to this moment (UTC)
       snapshot_date.py --max-age DAYS       only look at the age, without a network, and end with an error if it is older
Move it before every release: security fixes made after this day are not in the image. Afterwards build and test again, and commit the file."""
import datetime, json, os, re, sys, time, urllib.error, urllib.request
FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "image", "snapshot-date"); SITE = "https://snapshot.debian.org"
SUITES = (("debian", "trixie"), ("debian", "trixie-updates"), ("debian-security", "trixie-security"))
def when(stamp):
    if not re.fullmatch(r"\d{8}T\d{6}Z", stamp): sys.exit(f"{stamp!r} is not a date like 20261224T143313Z.")
    return datetime.datetime.strptime(stamp, "%Y%m%dT%H%M%SZ").replace(tzinfo=datetime.timezone.utc)
def get(url):
    for wait in (2, 5, 15, 30, None):   # the server is slow and sometimes busy
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "snapshot-date/1"}), timeout=90) as r: return r.read().decode("utf8", "replace")
        except (urllib.error.URLError, TimeoutError, ConnectionError) as e:
            if wait is None or getattr(e, "code", 500) in (403, 404): sys.exit(f"{url}: {e}")
            time.sleep(wait)
def newest():
    """The newest moment that both archives have already passed: a later one could still change when the other archive catches up."""
    after = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(days=14); last = []
    for a in ("debian", "debian-security"):
        found = json.loads(get(f"{SITE}/mr/timestamp/?archive={a}&after={after:%Y%m%dT%H%M%SZ}"))["result"].get(a)
        if not found: sys.exit(f"snapshot.debian.org shows nothing new for {a} in 14 days.")
        last.append(max(found))
    return min(last)
def show(stamp):
    for archive, suite in SUITES:
        text = get(f"{SITE}/archive/{archive}/{stamp}/dists/{suite}/InRelease"); print(f"  {suite:16} state of " + re.search(r"^Date: (.*)$", text, re.M)[1])
def main():
    old = open(FILE).read().strip(); age = (datetime.datetime.now(datetime.timezone.utc) - when(old)).days
    if sys.argv[1:2] == ["--max-age"] and len(sys.argv) == 3 and sys.argv[2].isdigit():
        if age > int(sys.argv[2]): sys.exit(f"The Debian packages are of {old}, {age} days ago. Newer security fixes would be missing. Run: python tools/snapshot_date.py newest")
        print(f"{old}, {age} days old"); return
    if len(sys.argv) == 1: print(f"{old}, {age} days old"); show(old); return
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"): sys.exit(__doc__)
    last = newest(); new = last if sys.argv[1] == "newest" else sys.argv[1]
    if when(new) > when(last): sys.exit(f"Too new: both archives are complete only up to {last}.")
    show(new)
    with open(FILE, "w", newline="\n") as f: f.write(new + "\n")
    print(f"image/snapshot-date: {old} -> {new}. Now build and test the live system again, then commit the file.")
main()
