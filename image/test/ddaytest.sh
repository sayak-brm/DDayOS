#!/bin/sh
# Runs as root in the booted stick, from the DDAYTEST disk. step.txt says which part.
D=/run/ddaytest; read -r S FIRMWARE MENU < $D/step.txt; exec >>$D/log.txt 2>&1; echo "=== step $S, $FIRMWARE, boot $(cut -d' ' -f1 /proc/uptime)s, $(sed -n 's/^MemTotal: *//p' /proc/meminfo)"
ok() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fi; }
case $FIRMWARE in
secure) ok "Secure Boot on" 'mokutil --sb-state | grep -q enabled'; want=GRUB;; uefi) ok "UEFI, Secure Boot off" '[ -d /sys/firmware/efi ] && ! mokutil --sb-state | grep -q "SecureBoot enabled"'; want=$MENU;; bios) ok "no UEFI" '[ ! -d /sys/firmware/efi ]'; want=$MENU;; esac
grep -q BOOT_IMAGE= /proc/cmdline && got=GRUB || got=limine; [ "$want" = grub ] && want=GRUB; ok "started by $got, expected $want" '[ "$got" = "$want" ]'
echo "kernel lockdown: $(cat /sys/kernel/security/lockdown 2>/dev/null)"
ok "no swap" '[ "$(wc -l < /proc/swaps)" = 1 ]'; ok "log kept in memory" '[ -z "$(ls -A /var/log/journal 2>/dev/null)" ]'
ok "no failed services" '[ -z "$(systemctl --failed --no-legend)" ]' ; systemctl --failed --no-legend
case $S in
menu) echo "kernel line: $(cat /proc/cmdline)";;
normal)
  for i in $(seq 120); do pgrep -x ddayos >/dev/null && pgrep -u dday firefox >/dev/null && break; sleep 2; done; sleep 15
  ok "DDayOS started by itself" 'pgrep -x ddayos >/dev/null'; ok "library running" 'pgrep -x kiwix-serve >/dev/null'; ok "browser open" 'pgrep -u dday firefox >/dev/null'
  for i in $(seq 200); do pgrep -x llama-server >/dev/null && break; sleep 1; done; ok "model program running" 'pgrep -x llama-server >/dev/null'
  ok "data part mounted safely" 'findmnt -no OPTIONS /media/ddayos | grep -q nosuid && findmnt -no OPTIONS /media/ddayos | grep -q nodev'
  ok "only the stick is mounted" '[ -z "$(findmnt -rno SOURCE | grep ^/dev/sd | grep -v "^$(lsblk -npro NAME /dev/disk/by-label/DDAYTEST)" | grep -vF "$(. /usr/local/sbin/ddayos-lib; live_disk)")" ]'
  ok "home is not saved" '! grep -q persistence /proc/cmdline && [ ! -e /home/dday/marker ]'
  ok "boot part is read-only" 'findmnt -no OPTIONS /run/live/medium | grep -q "^ro"'
  ok "secret address hidden from other users" '! ps -eo args | grep -v grep | grep -qE "127.0.0.1:8789/[0-9a-f]{32}/"'
  ok "the day of Debian is known: $(sed 's/.*=//' /usr/share/ddayos/debian-snapshot)" 'grep -qE "^debian-snapshot=[0-9]{8}T[0-9]{6}Z$" /usr/share/ddayos/debian-snapshot && cmp -s /usr/share/ddayos/debian-snapshot /run/live/medium/live/debian-snapshot'
  ok "apt uses the normal Debian addresses" '[ "$(grep -hc "^deb http://\(deb\|security\).debian.org/" /etc/apt/sources.list)" = 3 ] && ! grep -rqiE "snapshot|Check-Valid-Until" /etc/apt'
  ok "memory test and second start file on the stick" 'cd /run/live/medium && [ -s live/memtest.efi ] && [ -s live/memtest.bin ] && [ -s EFI/old-pc/bootx64.efi ] && cmp -s EFI/boot/grubx64.efi EFI/old-pc/grubx64.efi'
  ok "widgets are not kept in this mode" 'pgrep -af ddayos | grep -q -- --widgets=none'
  ok "short passphrase refused" '! echo short | ddayos-saved --stdin'; echo "tulip-anchor-velvet-canyon" | ddayos-saved --stdin; ok "saved area made" '[ $? = 0 ]'
  ok "will not overwrite it" '! echo "tulip-anchor-velvet-canyon" | ddayos-saved --stdin';;
tools) for i in $(seq 90); do [ -e /media/ddayos/manifest.json ] && break; sleep 2; done; Z=/media/ddayos/docs/zim; W=$(mktemp -d); chmod 777 $W; cd $W
  grep -v '^#' /usr/share/ddayos/runtimes.txt > r; while IFS='|' read -r n p m e; do ok "$n is installed" "command -v $p >/dev/null"; for x in $m; do ok "  manual: $x" "ls $Z/devdocs_en_${x}_*.zim >/dev/null 2>&1"; done; done < r
  ok "no manual without its language" '[ "$(ls $Z | grep -c ^devdocs)" = "$(cut -d"|" -f3 r | wc -w)" ]'
  echo '#include <stdio.h>
int main(void){puts("42");}' > a.c; echo '#include <iostream>
int main(){std::cout<<6*7<<std::endl;}' > a.cpp; echo 'print(6*7)' > a.py; cp a.py a.lua; echo 'print 6*7,"\n";' > a.pl; echo 'console.log(6*7)' > a.js; echo 'echo $((6*7))' > a.sh; echo 'puts [expr 6*7]' > a.tcl; echo 'select 6*7;' > a.sql; chmod 644 a.*
  for f in a.c a.cpp a.py a.lua a.pl a.js a.sh a.tcl a.sql; do ok "dday run $f" "runuser -u dday -- dday run $W/$f 2>&1 | grep -q 42"; done
  for t in text/html=firefox-esr application/pdf=qpdfview text/plain=featherpad image/png=lximage-qt video/mp4=mpv; do ok "opens ${t%=*} with ${t#*=}" "[ \"\$(runuser -u dday -- env HOME=/home/dday XDG_CURRENT_DESKTOP=LXQt XDG_CONFIG_DIRS=/etc/xdg xdg-mime query default ${t%=*})\" = ${t#*=}.desktop ]"; done
  ok "emergency card in the terminal" 'runuser -u dday -- dday card bleeding | grep -q -i tourniquet'; ok "tool list" 'dday tools pdf | grep -q qpdf'
  for t in $(grep -oE '\b(mc|ncdu|rg|fdfind|nano|7z|unrar-free|abiword|gnumeric|qpdfview|qalculate-gtk|qpdf|tesseract|mpv|ffmpeg|exiftool|keepassxc|age|nmap|tcpdump|dig|wg|aria2c|iperf3|chirpw|picocom|htop|inxi|nvme|smartctl|ddrescue|testdisk|photorec|foremost|safecopy|extundelete|partclone.info|gparted|fls|restic|par2|dislocker|wimlib-imagex)\b' /usr/share/ddayos/tools.txt | sort -u); do command -v $t >/dev/null || echo "FAIL listed but missing: $t"; done; echo "PASS tool names checked"
  # a second copy, only to ask it for the maps and pages: the first one keeps its address secret
  mkfifo in; chmod 666 in; (sleep 200 > in) & runuser -u dday -- /media/ddayos/apps/linux-x64/ddayos nobrowser docs --root /media/ddayos < in > out 2>&1 & for i in $(seq 60); do u=$(grep -o 'http://127[^ ]*' out | head -1); [ -n "$u" ] && break; sleep 1; done
  ok "maps and guides are offered" 'curl -s ${u}api/status | grep -q "\"guides\":true.*\"maps\":true"'; ok "part of a map" '[ "$(curl -s -r 0-6 ${u}maps/world.pmtiles)" = PMTiles ]'
  ok "map viewer and fonts" 'for f in lib/maplibre-gl.mjs lib/pmtiles.js "lib/fonts/Noto%20Sans%20Regular/0-255.pbf" lib/places.json map.html pages/survival/cards.html pages/guides/army-map-reading.pdf; do curl -sf -o /dev/null "$u$f" || exit 1; done'
  m=$(python3 -c 'import sys; print(*{"%x" % ord(c) for c in open(sys.argv[1], encoding="utf8").read() if ord(c) > 126 and ord(c) not in (0x200c, 0x200d)})' /media/ddayos/docs/html/survival/phrases.js); for c in $m; do [ -n "$(fc-list ":charset=$c" file)" ] || echo "no font has U+$c"; done > missing
  ok "a font for every letter of the phrasebook" '[ "$(echo $m | wc -w)" -gt 400 ] && [ ! -s missing ]'; cat missing
  curl -s -X POST -H "Content-Type: application/json" -d "{}" ${u}api/quit >/dev/null; free -m | head -2;;
look) for i in $(seq 120); do pgrep -u dday firefox >/dev/null && break; sleep 2; done; sleep 25
  me() { runuser -u dday -- env DISPLAY=:0 XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus QT_QPA_PLATFORMTHEME=lxqt HOME=/home/dday "$@" >/dev/null 2>&1; }
  ok "dark is the default" 'grep -q "theme=ddayos" /home/dday/.config/lxqt/lxqt.conf'; pkill -u dday firefox; pkill -u dday qterminal; sleep 12
  me qterminal -e bash -ic 'dday; echo; dday docs; echo; dday card burns; exec bash' & sleep 14; me pcmanfm-qt /media/ddayos & sleep 10; pkill -u dday qterminal; me dday guides & sleep 22;;
save) ok "saved area in use" 'findmnt -rno TARGET,SOURCE | grep -q "persistence\|/dev/mapper"'; findmnt -rno TARGET,SOURCE | grep mapper; ok "marker not there yet" '[ ! -e /home/dday/marker ]'; echo kept > /home/dday/marker; for i in $(seq 60); do pgrep -x ddayos >/dev/null && break; sleep 2; done; ok "widgets are kept in the saved area" 'pgrep -af ddayos | grep -q -- --widgets=/home/dday/'; ok "cannot remake it while in use" '! echo "tulip-anchor-velvet-canyon" | ddayos-saved --stdin';;
again) ok "marker came back" 'grep -q kept /home/dday/marker';;
clean) ok "marker hidden without the passphrase" '[ ! -e /home/dday/marker ]';;
large) ok "no test code in the image" '[ ! -e /usr/local/sbin/ddaytest ]'
  for i in $(seq 1500); do pgrep -f "llama-server -m " >/dev/null && break; sleep 1; done; sleep 2   # the first, short one only looks for a graphics card
  ok "picked the large model" 'pgrep -af llama-server | grep -qi inkling'
  p=$(pgrep -f "llama-server -m " | head -1); for i in $(seq 1800); do port=$(ss -Hltnp 2>/dev/null | grep "pid=$p," | sed 's/.*127.0.0.1:\([0-9]*\).*/\1/' | head -1); [ -n "$port" ] && break; sleep 1; done
  pre=$(tr '\0' '\n' < /proc/$p/environ | sed -n 's/^LLAMA_ARG_API_PREFIX=//p'); for i in $(seq 1800); do curl -sf "http://127.0.0.1:$port$pre/health" >/dev/null && break; sleep 1; done; echo "large model ready ${i}s after start"
  a=$(curl -s -m 900 "http://127.0.0.1:$port$pre/v1/chat/completions" -H 'Content-Type: application/json' -d '{"messages":[{"role":"user","content":"Capital of France? One word."}],"max_tokens":400}'); ok "large model answers" 'echo "$a" | grep -q Paris'
  echo "$a" | grep -oE '"predicted_per_second":[0-9.]*'; echo "free memory: $(sed -n 's/^MemAvailable: *//p' /proc/meminfo)"; ok "not out of memory" '! dmesg | grep -qi "out of memory"';;
cpu) ok "processor only" 'for i in $(seq 90); do pgrep -af llama-server | grep -q -- "--device none" && break; sleep 2; done; pgrep -af llama-server | grep -q -- "--device none"';;
esac
echo "end of $S"; sync; umount $D 2>/dev/null; systemctl poweroff
