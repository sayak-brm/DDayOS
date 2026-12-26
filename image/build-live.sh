# Build the DDayOS live system in a privileged debian:13 container. /src this folder, /out results.
set -e; export DEBIAN_FRONTEND=noninteractive
# Everything in the image comes from one day of Debian: /src/snapshot-date, moved with tools/snapshot_date.py. Only the tools of this container are of today.
T=$(cat /src/snapshot-date); case $T in [0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]T[0-9][0-9][0-9][0-9][0-9][0-9]Z) ;; *) echo "image/snapshot-date holds no date like 20261224T143313Z"; exit 1;; esac
S=https://snapshot.debian.org/archive; SOURCE_DATE_EPOCH=$(date -u -d "${T:0:8} ${T:9:2}:${T:11:2}:${T:13:2}" +%s); export SOURCE_DATE_EPOCH
apt-get update -qq; apt-get install -y -qq live-build debootstrap xorriso squashfs-tools dosfstools mtools wget ca-certificates sbsigntool >/dev/null
# The snapshot server is slow and sometimes busy. live-build and debootstrap use wget and give up early; live-build then even leaves out the firmware without a word.
printf 'tries = 20\nwaitretry = 30\ntimeout = 60\nretry_connrefused = on\nretry_on_http_error = 429,500,502,503,504\n' > /root/.wgetrc
for r in debian/$T/dists/trixie debian/$T/dists/trixie-updates debian-security/$T/dists/trixie-security; do wget -q -O /dev/null $S/$r/InRelease || { echo "snapshot.debian.org does not answer for $r. Try again later."; exit 1; }; done
echo "Debian of $T"; dpkg-query -W live-build debootstrap
# The second start file, for older PCs whose firmware cannot read two signatures and says "Invalid signature detected" (Debian bugs 1138983 and 1142417).
# Debian's source package of the shim holds the same program with only Microsoft's signature of 2011. apt checks the package, sbverify the signature.
OLD=/tmp/old-pc; rm -rf $OLD; mkdir -p $OLD; for r in "debian/$T/ trixie" "debian/$T/ trixie-updates" "debian-security/$T/ trixie-security"; do
  echo "deb-src [check-valid-until=no signed-by=/usr/share/keyrings/debian-archive-keyring.pgp] $S/$r main"; done > /etc/apt/sources.list.d/ddayos-snapshot.list
apt-get update -qq -o Acquire::Retries=15; (cd $OLD && apt-get source -qq --download-only -o Acquire::Retries=15 shim-signed 2>/dev/null && tar xf shim-signed_*.tar.* --strip-components 1)
signed_once() { [ "$(sbverify --list "$1" 2>/dev/null | grep -c '^signature ')" = 1 ] && sbverify --cert $OLD/0001-MicCorUEFCA2011_2011-06-27.crt "$1" >/dev/null 2>&1; }
signed_once $OLD/shimx64.efi.signed.MS-2011 || { echo "Debian's shim with the single signature of 2011 is not what it was. Look at the source package shim-signed of $T before going on."; exit 1; }
mkdir -p /b && cd /b; rm -rf config
if [ -d chroot ] || [ -d cache ]; then   # run again: keep downloaded packages, but never those of another day
  if [ "$(cat snapshot-date 2>/dev/null)" = "$T" ]; then lb clean --chroot --binary >/dev/null 2>&1; else lb clean --purge >/dev/null 2>&1; fi
fi
echo "$T" > snapshot-date
# --mirror-binary is what the finished system gets: the normal Debian addresses. The package lists are left out, "apt update" fetches fresh ones.
lb config --mirror-bootstrap $S/debian/$T/ --mirror-chroot $S/debian/$T/ --mirror-chroot-security $S/debian-security/$T/ \
  --mirror-binary http://deb.debian.org/debian/ --mirror-binary-security http://security.debian.org/debian-security/ --apt-indices false \
  --debootstrap-options "--include=ca-certificates" --apt-options "--yes -o Acquire::Retries=15 -o Acquire::https::Timeout=60" \
  --distribution trixie --architectures amd64 --archive-areas "main non-free-firmware" --binary-images iso-hybrid --bootloaders grub-efi --uefi-secure-boot enable --debian-installer none --apt-recommends false --memtest none --firmware-chroot true --compression xz --chroot-squashfs-compression-type xz --image-name ddayos --iso-volume DDAYOS-LIVE --iso-application DDayOS --bootappend-live "boot=live components"
mkdir -p config/includes.chroot/etc/cryptsetup-initramfs; echo CRYPTSETUP=y > config/includes.chroot/etc/cryptsetup-initramfs/conf-hook   # saved data is opened during boot
# The lists of an old day have run out by design. This file is only there while the snapshot is the only source: live-build takes it away
# before it writes the normal addresses. Signatures are always checked.
mkdir -p config/archives; echo 'Acquire::Check-Valid-Until "false";' > config/archives/snapshot.conf.chroot
sed "/^#/d" /src/packages.list > config/package-lists/ddayos.list.chroot
mkdir -p config/includes.chroot; cp -r /src/files/. config/includes.chroot/
mkdir -p config/includes.chroot/usr/share/ddayos; echo "debian-snapshot=$T" > config/includes.chroot/usr/share/ddayos/debian-snapshot
chmod 755 config/includes.chroot/usr/local/bin/* config/includes.chroot/usr/local/sbin/*; chmod 440 config/includes.chroot/etc/sudoers.d/*
# dpkg waits for the disk after every file, which only matters if the power fails: skip that while building
mkdir -p config/includes.chroot_before_packages/etc/dpkg/dpkg.cfg.d; echo force-unsafe-io > config/includes.chroot_before_packages/etc/dpkg/dpkg.cfg.d/ddayos-build
mkdir -p config/hooks/normal; cat > config/hooks/normal/9000-ddayos.hook.chroot <<'H'
#!/bin/sh
set -e
rm -f /etc/dpkg/dpkg.cfg.d/ddayos-build
# firmware for old or rare hardware that we may not pass on: docs/LICENCES.md, "Firmware"
for p in firmware-zd1211 dahdi-firmware-nonfree bluez-firmware firmware-ipw2x00 firmware-ivtv; do if dpkg -s $p >/dev/null 2>&1; then dpkg --purge $p; fi; done
[ "$(ls /boot/vmlinuz-* | wc -l)" = 1 ] && ls /boot/vmlinuz-*+deb13-amd64 || { echo "exactly one normal kernel is expected"; ls /boot; exit 1; }
T=$(sed 's/.*=//' /usr/share/ddayos/debian-snapshot)
! grep -rhE '^(deb|URIs)' /etc/apt/sources.list /etc/apt/sources.list.d | grep -v "https://snapshot.debian.org/archive/debian[a-z-]*/$T/" || { echo "a package source is not the snapshot of $T"; exit 1; }
dpkg -s firmware-iwlwifi firmware-realtek firmware-amd-graphics >/dev/null || { echo "firmware is missing: the snapshot server did not answer"; exit 1; }
# nothing on this system may write to internal disks or keep logs on the stick by itself
systemctl mask swap.target hibernate.target suspend-then-hibernate.target hybrid-sleep.target apt-daily.timer apt-daily-upgrade.timer man-db.timer fstrim.timer smartmontools.service || true
systemctl disable smartmontools.service || true
mkdir -p /etc/systemd/journald.conf.d /etc/systemd/coredump.conf.d; printf '[Journal]\nStorage=volatile\nRuntimeMaxUse=32M\n' > /etc/systemd/journald.conf.d/ddayos.conf
echo 'kernel.core_pattern=|/bin/false' > /etc/sysctl.d/60-ddayos.conf
# the look: our colours on LXQt's own dark theme, our window frames, our shell
cp -r /usr/share/lxqt/themes/dark /usr/share/lxqt/themes/ddayos; rm -f /usr/share/lxqt/themes/ddayos/preview*
printf '\n#LXQtPanel { background: #161f1b; border-top: 1px solid #2d3933; color: #e8efea; }\n#BackgroundWidget { background: #161f1b; }\n' >> /usr/share/lxqt/themes/ddayos/lxqt-panel.qss
mkdir -p /etc/skel/.config/openbox   # git keeps no empty folder, so it is not in image/files
sed '0,/<name>/ s|<name>[^<]*</name>|<name>DDayOS</name>|' /etc/xdg/openbox/rc.xml > /etc/skel/.config/openbox/rc.xml   # only the first name: the rest are fonts
grep -q '<name>DDayOS</name>' /etc/skel/.config/openbox/rc.xml
echo '. /usr/share/ddayos/shell.sh' >> /etc/skel/.bashrc; chmod +x /etc/skel/Desktop/*.desktop
printf 'DDayOS on Debian 13. Log in as dday.\n\n' > /etc/issue; : > /etc/motd
grep -v '^#' /usr/share/ddayos/runtimes.txt | cut -d'|' -f2 | while read -r p; do command -v "$p" >/dev/null || { echo "runtime $p is missing"; exit 1; }; done
for d in $(sed -n 's/.*=//p' /etc/xdg/mimeapps.list | sort -u); do [ -e /usr/share/applications/$d ] || { echo "no $d"; exit 1; }; done
rm -f /etc/lightdm/lightdm.conf.d/*; mkdir -p /etc/lightdm/lightdm.conf.d; printf '[Seat:*]\nautologin-user=dday\nautologin-session=lxqt\nuser-session=lxqt\n' > /etc/lightdm/lightdm.conf.d/50-ddayos.conf
H
lb build > /out/lb.log 2>&1 || { tail -30 /out/lb.log; exit 1; }
# whoever starts this system must get today's Debian, not the snapshot
F=binary/live/filesystem.squashfs; unsquashfs -cat $F etc/apt/sources.list > /out/sources.list; for d in "debian/ trixie" "debian/ trixie-updates" "debian-security/ trixie-security"; do grep -q "^deb http://[a-z.]*debian.org/$d " /out/sources.list || { echo "no normal package source for $d"; exit 1; }; done
if unsquashfs -d /tmp/apt -no-xattrs $F etc/apt >/dev/null && grep -rlE 'snapshot|Check-Valid-Until' /tmp/apt; then echo "the snapshot is still set up in the finished system"; exit 1; fi; rm -rf /tmp/apt
# hand out the pieces for the stick: everything the boot partition holds
rm -rf /out/esp; mkdir -p /out/esp; xorriso -osirrox on -indev ddayos-amd64.hybrid.iso -extract /EFI /out/esp/EFI -extract /live /out/esp/live 2>/dev/null; chmod -R u+w /out/esp
# Both start files must be the same program: compare them without their signatures. The signed GRUB beside it is a plain copy, and finds the same menu
bare() { cp "$1" /tmp/bare.efi; for n in 1 2 3; do sbattach --remove /tmp/bare.efi >/dev/null 2>&1 || break; done; sha256sum < /tmp/bare.efi; }
E=/out/esp/EFI; [ "$(bare $E/boot/bootx64.efi)" = "$(bare $OLD/shimx64.efi.signed.MS-2011)" ] || { echo "the two start files are different programs"; exit 1; }
mkdir -p $E/old-pc; cp $OLD/shimx64.efi.signed.MS-2011 $E/old-pc/bootx64.efi; cp $E/boot/grubx64.efi $E/old-pc/grubx64.efi
for x in efi bin; do cp "chroot/boot/memtest86+x64.$x" /out/esp/live/memtest.$x; done   # the memory test, for PCs with UEFI and without
echo "debian-snapshot=$T" > /out/esp/live/debian-snapshot   # tools/make_release.py reads it from the image for the list of sources
chroot chroot sh -c 'lsinitramfs /boot/initrd.img-*' 2>/dev/null | grep -c cryptsetup || true
cp binary/live/*.packages /out/ 2>/dev/null || cp chroot.packages.live /out/packages.txt
# for tools/licence_bundle.py: which source each package was built from, and whether it brings its licence
cp chroot/var/lib/dpkg/status /out/packages.status; (cd chroot/usr/share/doc; ls -d */copyright) > /out/copyright.list
ls -lR /out/esp | head -40; du -sm /out/esp
