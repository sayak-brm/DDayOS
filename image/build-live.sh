# Build the DDayOS live system in a privileged debian:13 container. /src this folder, /out results.
set -e; export DEBIAN_FRONTEND=noninteractive
apt-get update -qq; apt-get install -y -qq live-build xorriso squashfs-tools dosfstools mtools >/dev/null
mkdir -p /b && cd /b; rm -rf config; [ ! -d chroot ] || lb clean --chroot --binary >/dev/null 2>&1   # keeps downloaded packages when run again
lb config --distribution trixie --architectures amd64 --archive-areas "main non-free-firmware" --binary-images iso-hybrid --bootloaders grub-efi --uefi-secure-boot enable --debian-installer none --apt-recommends false --memtest none --firmware-chroot true --compression xz --chroot-squashfs-compression-type xz --image-name ddayos --iso-volume DDAYOS-LIVE --iso-application DDayOS --bootappend-live "boot=live components"
mkdir -p config/includes.chroot/etc/cryptsetup-initramfs; echo CRYPTSETUP=y > config/includes.chroot/etc/cryptsetup-initramfs/conf-hook   # saved data is opened during boot
cp /src/packages.list config/package-lists/ddayos.list.chroot
mkdir -p config/includes.chroot; cp -r /src/files/. config/includes.chroot/
chmod 755 config/includes.chroot/usr/local/bin/* config/includes.chroot/usr/local/sbin/*; chmod 440 config/includes.chroot/etc/sudoers.d/*
mkdir -p config/hooks/normal; cat > config/hooks/normal/9000-ddayos.hook.chroot <<'H'
#!/bin/sh
set -e
# nothing on this system may write to internal disks or keep logs on the stick by itself
systemctl mask swap.target hibernate.target suspend-then-hibernate.target hybrid-sleep.target apt-daily.timer apt-daily-upgrade.timer man-db.timer fstrim.timer smartmontools.service || true
systemctl disable smartmontools.service || true
mkdir -p /etc/systemd/journald.conf.d /etc/systemd/coredump.conf.d; printf '[Journal]\nStorage=volatile\nRuntimeMaxUse=32M\n' > /etc/systemd/journald.conf.d/ddayos.conf
echo 'kernel.core_pattern=|/bin/false' > /etc/sysctl.d/60-ddayos.conf
rm -f /etc/lightdm/lightdm.conf.d/*; mkdir -p /etc/lightdm/lightdm.conf.d; printf '[Seat:*]\nautologin-user=dday\nautologin-session=lxqt\nuser-session=lxqt\n' > /etc/lightdm/lightdm.conf.d/50-ddayos.conf
H
lb build > /out/lb.log 2>&1 || { tail -30 /out/lb.log; exit 1; }
# hand out the pieces for the stick: everything the boot partition holds
rm -rf /out/esp; mkdir -p /out/esp; xorriso -osirrox on -indev ddayos-amd64.hybrid.iso -extract /EFI /out/esp/EFI -extract /live /out/esp/live 2>/dev/null; chmod -R u+w /out/esp
chroot chroot sh -c 'lsinitramfs /boot/initrd.img-*' 2>/dev/null | grep -c cryptsetup || true
cp binary/live/*.packages /out/ 2>/dev/null || cp chroot.packages.live /out/packages.txt; ls -lR /out/esp | head -40; du -sm /out/esp
