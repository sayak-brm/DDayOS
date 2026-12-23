#!/bin/sh
# Write the finished DDayOS image onto a USB stick on Linux. ERASES THE WHOLE STICK.
# usage: sudo sh write-image.sh ddayos.img /dev/sdX SERIAL      Find both with:  lsblk -dpo NAME,SIZE,MODEL,SERIAL,TRAN,RM
set -eu
die() { echo "STOPPED: $1" >&2; exit 1; }
[ $# = 3 ] || die "usage: sudo sh $0 IMAGE /dev/sdX SERIAL"
img=$1; dev=$2; serial=$3
[ "$(id -u)" = 0 ] || die "run this with sudo"
[ -f "$img" ] && [ -f "$img.sha256" ] || die "image or its .sha256 file not found"
[ -b "$dev" ] || die "$dev is not a drive"
[ "$(lsblk -dnro TYPE "$dev")" = disk ] || die "$dev is a partition, not a whole drive"
[ "$(lsblk -dnro TRAN "$dev")" = usb ] || die "$dev is not a USB drive"
[ "$(lsblk -dnro RM "$dev")" = 1 ] || die "$dev is not removable; external hard disks are refused"
real=$(lsblk -dnro SERIAL "$dev"); [ -n "$real" ] && [ "$real" = "$serial" ] || die "$dev has serial '$real', not '$serial'"
if lsblk -nro MOUNTPOINTS "$dev" | grep -qE '^(/|/boot.*|/usr|/home|\[SWAP\])$'; then die "$dev holds the running system"; fi
size=$(stat -c %s "$img"); have=$(blockdev --getsize64 "$dev"); [ "$have" -ge "$size" ] || die "the stick is too small"
[ "$have" -le 322122547200 ] || die "larger than 256 GB; refusing, in case it is not a stick"
echo "Checking the image..."; (cd "$(dirname "$img")" && sha256sum --quiet -c "$(basename "$img").sha256") || die "the image does not match its checksum"
echo; lsblk -po NAME,SIZE,FSTYPE,LABEL,MODEL,SERIAL,MOUNTPOINTS "$dev"; echo
printf 'EVERYTHING ON %s WILL BE ERASED. Type the serial number to go on: ' "$dev"; read -r a; [ "$a" = "$serial" ] || die "that did not match; nothing was written"
[ "$(lsblk -dnro SERIAL "$dev")" = "$serial" ] || die "the drive changed"
lsblk -nrpo NAME,MOUNTPOINTS "$dev" | awk 'NF > 1 { print $1 }' | while read -r p; do umount "$p"; done
dd if="$img" of="$dev" bs=4M oflag=direct conv=fsync status=progress; sync; blockdev --flushbufs "$dev"
echo "Reading it back..."; cmp -n "$size" "$img" "$dev" || die "the stick returned different data; try another stick or port"
partprobe "$dev" 2>/dev/null || true; echo "OK: DDayOS is on $dev and every byte was checked."
