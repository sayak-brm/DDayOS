#!/bin/sh
# Copy the DDayOS folder onto a mounted USB stick on Linux or macOS, then check every file. Formats and deletes nothing.
# usage: sh copy-to-stick.sh FOLDER /path/where/the/stick/is/mounted       The stick must already be exFAT.
set -eu
die() { echo "STOPPED: $1" >&2; exit 1; }
[ $# = 2 ] || die "usage: sh $0 FOLDER MOUNTPOINT"
src=$1; to=${2%/}
[ -f "$src/SHA256SUMS" ] || die "$src is not a finished DDayOS folder"
[ -n "$to" ] && [ -d "$to" ] || die "$2 is not a folder"
[ "$(cd "$to" && pwd -P)" != / ] || die "that is the system disk"
[ "$(df -P "$to" | awk 'NR == 2 { print $1 }')" != "$(df -P / | awk 'NR == 2 { print $1 }')" ] || die "that is the system disk"
if command -v findmnt >/dev/null; then
  findmnt -no FSTYPE --target "$to" | grep -qE 'exfat|fuseblk' || die "the stick is not exFAT"
  d=$(lsblk -no PKNAME "$(findmnt -no SOURCE --target "$to")" | head -1); [ "$(lsblk -dnro TRAN "/dev/$d")" = usb ] || die "that is not on a USB drive"
else diskutil info "$to" | grep -qE 'Protocol: +USB' || die "that is not on a USB drive"; diskutil info "$to" | grep -qi exfat || die "the stick is not exFAT"; fi
for f in "$src"/*; do [ ! -e "$to/$(basename "$f")" ] || die "the stick already has $(basename "$f")"; done
need=$(du -sk "$src" | cut -f1); free=$(df -Pk "$to" | awk 'NR == 2 { print $4 }'); [ "$free" -gt $((need + 200000)) ] || die "not enough space on the stick"
df -h "$to"; printf 'Copy %s GB to %s? Type yes: ' $((need / 1000000)) "$to"; read -r a; [ "$a" = yes ] || die "nothing was written"
cp -R "$src"/. "$to"/; sync; echo "Checking every file..."
cd "$to"; if command -v sha256sum >/dev/null; then sha256sum --quiet -c SHA256SUMS; else shasum -a 256 -c SHA256SUMS | grep -v ': OK$' && die "damaged files"; fi
echo "OK. Eject the stick, plug it in again, open START-HERE.html."
