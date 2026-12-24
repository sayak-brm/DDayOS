#!/bin/sh
# Runs as root inside the virtual PC. Five USB drives are plugged in; only one may be written.
D=/run/ddaytest; exec >>$D/log.txt 2>&1; mkdir -p /rel /w; mount -o ro /dev/disk/by-label/RELEASE /rel; cp /rel/ddayos-stick /w/; chmod +x /w/ddayos-stick; W=/w/ddayos-stick
ok() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fi; }
dev() { lsblk -dnpo NAME,SERIAL | awk -v s="$1" '$2 == s { print $1; exit }'; }
$W list; good=$(dev GOOD0001); hard=$(dev HARD0001); live=$(lsblk -nro PKNAME "$(readlink -f "$(findmnt -nro SOURCE /run/live/medium)")" | head -1)
ok "finds the good stick" '$W list | grep "^$good " | grep -q "usable$"'
ok "refuses the USB hard disk" '$W list | grep "^$hard " | grep -q "NOT USABLE: This is a USB hard disk"'
ok "refuses twins" '[ "$($W list | grep TWIN | grep -c "NOT USABLE: Two drives")" = 2 ]'
ok "refuses the running system" '$W list | grep "^/dev/$live " | grep -q "NOT USABLE: This drive belongs to the running system"'
ok "does not list the internal disk" '! $W list | grep -q RELEASE'
go() { echo "$2" | $W make --stick "$1" --serial "$2" --base /rel --key /rel/test.pub --only none --no-world --saved 64 --cache /w/c --menu ${3:-grub}; }
sum() { head -c 64M "$1" | sha256sum; }; h1=$(sum "$hard"); t1=$(for x in $(lsblk -dnpo NAME,SERIAL | awk '/TWIN/ { print $1 }'); do sum "$x"; done)
ok "will not write the hard disk" '! go "$hard" HARD0001'; ok "will not write a twin" '! go "$(dev TWIN0001)" TWIN0001'
ok "a wrong serial number is not enough" '! echo GOOD0001 | $W make --stick "$good" --serial GOOD0002 --base /rel --key /rel/test.pub --only none --no-world'
ok "asks before it erases" '! echo no | $W make --stick "$good" --serial GOOD0001 --base /rel --key /rel/test.pub --only none --no-world 2>&1 | tee /w/o | grep -q "^Done"; grep -q "Nothing was written" /w/o'
# the stick is in use by a mounted old partition, as a desktop would do it
mkdir -p /media/old; mount "${good}1" /media/old; echo mine > /media/old/file; (cd /media/old; exec sleep 9999) & sleep 1
ok "a stick in use is refused" '! go "$good" GOOD0001 2>&1 | tee /w/o | grep -q "^Done"; grep -q "in use by another program" /w/o'; ok "and its files are still there" 'grep -q mine /media/old/file'
kill $!; sleep 1
ok "writes the good stick" 'go "$good" GOOD0001 limine'
ok "the old mount is gone" '! mountpoint -q /media/old'; sleep 2; udevadm settle
lsblk -o NAME,SIZE,FSTYPE,LABEL,PARTLABEL,SERIAL "$good"
ok "the system sees the new partitions" '[ "$(lsblk -nro PARTLABEL "$good" | grep -c ddayos)" = 4 ]'
fsck.exfat -n "${good}1"; mkdir -p /new /boot2; ok "data part opens" 'mount -o ro "${good}1" /new'; ok "all files right" '(cd /new && sha256sum --quiet -c SHA256SUMS)'; ok "boot part right" 'mount -o ro "${good}2" /boot2 && (cd /boot2 && sha256sum --quiet -c SHA256SUMS)'
ok "saved area looks empty" '[ -z "$(blkid -p -o value -s TYPE "${good}3")" ]'
ok "the hard disk was not touched" '[ "$h1" = "$(sum "$hard")" ]'; ok "the twins were not touched" '[ "$t1" = "$(for x in $(lsblk -dnpo NAME,SERIAL | awk "/TWIN/ { print \$1 }"); do sum "$x"; done)" ]'
umount /new /boot2; echo "end"; sync; umount $D; systemctl poweroff
