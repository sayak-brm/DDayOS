# Build the DDayOS live system in a privileged debian:13 container. /src this folder, /out results.
set -e; export DEBIAN_FRONTEND=noninteractive
apt-get update -qq; apt-get install -y -qq live-build xorriso squashfs-tools dosfstools mtools >/dev/null
mkdir -p /b && cd /b; rm -rf config; [ ! -d chroot ] || lb clean --chroot --binary >/dev/null 2>&1   # keeps downloaded packages when run again
lb config --distribution trixie --architectures amd64 --archive-areas "main non-free-firmware" --binary-images iso-hybrid --bootloaders grub-efi --uefi-secure-boot enable --debian-installer none --apt-recommends false --memtest none --firmware-chroot true --compression xz --chroot-squashfs-compression-type xz --image-name ddayos --iso-volume DDAYOS-LIVE --iso-application DDayOS --bootappend-live "boot=live components"
mkdir -p config/includes.chroot/etc/cryptsetup-initramfs; echo CRYPTSETUP=y > config/includes.chroot/etc/cryptsetup-initramfs/conf-hook   # saved data is opened during boot
sed "/^#/d" /src/packages.list > config/package-lists/ddayos.list.chroot
mkdir -p config/includes.chroot; cp -r /src/files/. config/includes.chroot/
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
# nothing on this system may write to internal disks or keep logs on the stick by itself
systemctl mask swap.target hibernate.target suspend-then-hibernate.target hybrid-sleep.target apt-daily.timer apt-daily-upgrade.timer man-db.timer fstrim.timer smartmontools.service || true
systemctl disable smartmontools.service || true
mkdir -p /etc/systemd/journald.conf.d /etc/systemd/coredump.conf.d; printf '[Journal]\nStorage=volatile\nRuntimeMaxUse=32M\n' > /etc/systemd/journald.conf.d/ddayos.conf
echo 'kernel.core_pattern=|/bin/false' > /etc/sysctl.d/60-ddayos.conf
# the look: our colours on LXQt's own dark theme, our window frames, our shell
cp -r /usr/share/lxqt/themes/dark /usr/share/lxqt/themes/ddayos; rm -f /usr/share/lxqt/themes/ddayos/preview*
printf '\n#LXQtPanel { background: #161f1b; border-top: 1px solid #2d3933; color: #e8efea; }\n#BackgroundWidget { background: #161f1b; }\n' >> /usr/share/lxqt/themes/ddayos/lxqt-panel.qss
sed '0,/<name>/ s|<name>[^<]*</name>|<name>DDayOS</name>|' /etc/xdg/openbox/rc.xml > /etc/skel/.config/openbox/rc.xml   # only the first name: the rest are fonts
grep -q '<name>DDayOS</name>' /etc/skel/.config/openbox/rc.xml
echo '. /usr/share/ddayos/shell.sh' >> /etc/skel/.bashrc; chmod +x /etc/skel/Desktop/*.desktop
printf 'DDayOS on Debian 13. Log in as dday.\n\n' > /etc/issue; : > /etc/motd
grep -v '^#' /usr/share/ddayos/runtimes.txt | cut -d'|' -f2 | while read -r p; do command -v "$p" >/dev/null || { echo "runtime $p is missing"; exit 1; }; done
for d in $(sed -n 's/.*=//p' /etc/xdg/mimeapps.list | sort -u); do [ -e /usr/share/applications/$d ] || { echo "no $d"; exit 1; }; done
rm -f /etc/lightdm/lightdm.conf.d/*; mkdir -p /etc/lightdm/lightdm.conf.d; printf '[Seat:*]\nautologin-user=dday\nautologin-session=lxqt\nuser-session=lxqt\n' > /etc/lightdm/lightdm.conf.d/50-ddayos.conf
H
lb build > /out/lb.log 2>&1 || { tail -30 /out/lb.log; exit 1; }
# hand out the pieces for the stick: everything the boot partition holds
rm -rf /out/esp; mkdir -p /out/esp; xorriso -osirrox on -indev ddayos-amd64.hybrid.iso -extract /EFI /out/esp/EFI -extract /live /out/esp/live 2>/dev/null; chmod -R u+w /out/esp
chroot chroot sh -c 'lsinitramfs /boot/initrd.img-*' 2>/dev/null | grep -c cryptsetup || true
cp binary/live/*.packages /out/ 2>/dev/null || cp chroot.packages.live /out/packages.txt
# for tools/licence_bundle.py: which source each package was built from, and whether it brings its licence
cp chroot/var/lib/dpkg/status /out/packages.status; (cd chroot/usr/share/doc; ls -d */copyright) > /out/copyright.list
ls -lR /out/esp | head -40; du -sm /out/esp
