# Try write-image.sh against a fake "USB stick" (scsi_debug-free: lsblk is replaced). In a privileged Linux container. /r repository.
cd /tmp; mkdir -p bin; bad=0; ok() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; bad=1; fi; }
head -c 100M /dev/urandom > i.img; sha256sum i.img > i.img.sha256; truncate -s 150M d.img; L=$(losetup -f --show d.img)
cat > bin/lsblk <<'L'
#!/bin/sh
case "$*" in *"TYPE "*) echo "${T_TYPE:-disk}";; *"TRAN "*) echo "${T_TRAN:-usb}";; *"RM "*) echo "${T_RM:-1}";; *"-dnro SERIAL "*) echo "${T_SERIAL:-ABC123}";; *"-nro MOUNTPOINTS "*) echo "${T_MNT}";; *) echo "(list)";; esac
L
chmod +x bin/lsblk; export PATH=/tmp/bin:$PATH; W=/r/tools/write-image.sh; clean() { [ "$(head -c 1M $L | tr -d '\0' | wc -c)" = 0 ]; }
run() { a=$1; shift; echo "$a" | env "$@" sh $W i.img $L ABC123 >o 2>&1; }
run ABC123 T_TRAN=sata; ok "not USB: refused" 'grep -q "not a USB" o && clean'; run ABC123 T_RM=0; ok "not removable: refused" 'grep -q "not removable" o && clean'; run ABC123 T_TYPE=part; ok "partition: refused" 'grep -q partition o && clean'
run ABC123 T_SERIAL=OTHER; ok "other serial: refused" 'grep -q "has serial" o && clean'; run ABC123 T_MNT=/; ok "running system: refused" 'grep -q "running system" o && clean'; run yes A=1; ok "wrong confirmation: refused" 'grep -q "nothing was written" o && clean'
printf x | dd of=i.img bs=1 seek=5000 conv=notrunc status=none; run ABC123 A=1; ok "damaged image: refused" 'grep -q checksum o && clean'; sha256sum i.img > i.img.sha256
run ABC123 A=1; ok "good write, checked" 'grep -q "^OK" o && cmp -s -n 104857600 i.img $L'; [ $bad = 0 ] || cat o; losetup -d $L; [ $bad = 0 ] && echo ALL PASS; exit $bad
