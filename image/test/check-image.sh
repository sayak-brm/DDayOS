#!/bin/bash
# Look into a finished stick image without starting it: day of Debian, package sources, boot menus, start files and their signatures. Changes nothing.
# In a debian:13 container: check-image.sh IMAGE (needs --privileged to open the partition) or check-image.sh FOLDER (the files of the boot partition). /src image folder.
# "PASS" and "FAIL" lines like the boot test. Ends with 1 if anything failed.
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends gdisk mount squashfs-tools grub-common openssl sbsigntool python3-virt-firmware shim-unsigned >/dev/null 2>&1 || { echo "FAIL the test programs could not be installed"; exit 1; }
bad=0; ok() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; bad=1; fi; }
P=$1; [ -e "$P" ] || { echo "FAIL there is no $P"; exit 1; }
if [ -f "$P" ]; then
  s=$(sgdisk -i 2 "$P" | awk '/First sector/ { print $3 }'); n=$(sgdisk -i 2 "$P" | awk '/Partition size/ { print $3 }'); mkdir -p /mnt/b
  mount -t vfat -o "ro,loop,offset=$((s * 512)),sizelimit=$((n * 512))" "$P" /mnt/b || { echo "FAIL the boot partition cannot be opened"; exit 1; }; trap 'umount /mnt/b' EXIT; P=/mnt/b
fi
# one day of Debian
D=$(sed -n 's/^debian-snapshot=\([0-9]\{8\}T[0-9]\{6\}Z\)$/\1/p' "$P/live/debian-snapshot" 2>/dev/null); ok "the day of Debian is written down: ${D:-none}" '[ -n "$D" ]'
[ "$D" = "$(cat /src/snapshot-date)" ] || echo "note: image/snapshot-date now says $(cat /src/snapshot-date), so the image is from another build"
S=$P/live/filesystem.squashfs; ok "the system names the same day" '[ -n "$D" ] && [ "$(unsquashfs -cat "$S" usr/share/ddayos/debian-snapshot 2>/dev/null)" = "debian-snapshot=$D" ]'
rm -rf /tmp/a; unsquashfs -q -n -no-xattrs -d /tmp/a "$S" etc/apt >/dev/null 2>&1; A=/tmp/a/etc/apt
for d in "http://deb.debian.org/debian/ trixie" "http://deb.debian.org/debian/ trixie-updates" "http://security.debian.org/debian-security/ trixie-security"; do ok "normal package source: $d" 'grep -q "^deb $d " $A/sources.list'; done
ok "no snapshot and no switched off check left in apt" '[ -d $A ] && ! grep -rqiE "snapshot|Check-Valid-Until|allow-insecure|trusted=yes" $A'
# menus
G=$P/boot/grub/grub.cfg; L=$P/boot/limine/limine.conf; ok "GRUB can read its menu" 'grub-script-check "$G"'
for m in "Start DDayOS" "Start with saved data" "Safe graphics" "Memory test  (" "Memory test: only with Secure Boot off" "Restart" "Switch off" "Firmware settings"; do ok "GRUB menu: $m" 'grep -qF "menuentry \"$m" "$G"'; done
for m in "Start DDayOS" "Start with saved data" "Safe graphics, processor only" "Memory test"; do ok "Limine menu: $m" 'grep -qxF "/$m" "$L"'; done
ok "Limine: a memory test for UEFI and one for BIOS" '[ "$(sed -n "/^\/Memory test/,\$s/.*if_fw_type: //p" "$L" | sort | xargs)" = "BIOS UEFI" ]'
for f in $(grep -v '^#' "$G" | grep -oE '(linux|initrd|chainloader|source) +/[^ ;]+' | awk '{ print $2 }' | sort -u) $(grep -oE 'boot\(\):/[^ #]+' "$L" | cut -c8- | sort -u); do ok "the menu's file is there: $f" '[ -s "$P$f" ]'; done
for d in EFI/debian EFI/boot EFI/old-pc; do ok "same menu in $d" 'cmp -s "$G" "$P/$d/grub.cfg"'; done
# start files. The certificates come from Debian packages, not from the image
C=/usr/lib/python3/dist-packages/virt/firmware/certs; M11=$C/MicrosoftCorporationUEFICA2011.pem; M23=$C/MicrosoftUEFICA2023.pem; openssl x509 -inform der -in /usr/share/shim/debian-uefi-ca.der -out /tmp/debian.pem
count() { sbverify --list "$1" 2>/dev/null | grep -c '^signature '; }; by() { sbverify --cert "$1" "$2" >/dev/null 2>&1; }
bare() { cp "$1" /tmp/bare.efi; for _ in 1 2 3; do sbattach --remove /tmp/bare.efi >/dev/null 2>&1 || break; done; sha256sum < /tmp/bare.efi; }
N=$P/EFI/boot/bootx64.efi; O=$P/EFI/old-pc/bootx64.efi
ok "normal start file: two signatures, 2011 and 2023" '[ "$(count "$N")" = 2 ] && by $M11 "$N" && by $M23 "$N"'
ok "start file for older PCs: only the signature of 2011" '[ "$(count "$O")" = 1 ] && by $M11 "$O" && ! by $M23 "$O"'
ok "both start files are the same program" '[ -s "$O" ] && [ "$(bare "$N")" = "$(bare "$O")" ]'
for f in EFI/boot/grubx64.efi EFI/old-pc/grubx64.efi live/vmlinuz; do ok "signed by Debian: $f" 'by /tmp/debian.pem "$P/$f"'; done
[ "$(count "$P/live/memtest.efi")" = 0 ] || echo "note: the memory test is signed now. If Microsoft signed it, the sentence in grub.cfg can go"
exit $bad
