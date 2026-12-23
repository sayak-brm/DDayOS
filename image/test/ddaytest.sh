#!/bin/sh
# Runs as root in the booted stick, from the DDAYTEST disk. step.txt says which part.
D=/run/ddaytest; S=$(cat $D/step.txt); exec >>$D/log.txt 2>&1; echo "=== step $S, boot $(cut -d' ' -f1 /proc/uptime)s, $(sed -n 's/^MemTotal: *//p' /proc/meminfo)"
ok() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fi; }
ok "Secure Boot on" 'mokutil --sb-state | grep -q enabled'; ok "no swap" '[ "$(wc -l < /proc/swaps)" = 1 ]'; ok "log kept in memory" '[ -z "$(ls -A /var/log/journal 2>/dev/null)" ]'
ok "no failed services" '[ -z "$(systemctl --failed --no-legend)" ]' ; systemctl --failed --no-legend
case $S in
normal)
  for i in $(seq 120); do pgrep -x ddayos >/dev/null && pgrep -u dday firefox >/dev/null && break; sleep 2; done; sleep 15
  ok "DDayOS started by itself" 'pgrep -x ddayos >/dev/null'; ok "library running" 'pgrep -x kiwix-serve >/dev/null'; ok "browser open" 'pgrep -u dday firefox >/dev/null'
  for i in $(seq 200); do pgrep -x llama-server >/dev/null && break; sleep 1; done; ok "model program running" 'pgrep -x llama-server >/dev/null'
  ok "data part mounted safely" 'findmnt -no OPTIONS /media/ddayos | grep -q nosuid && findmnt -no OPTIONS /media/ddayos | grep -q nodev'
  ok "only the stick is mounted" '[ -z "$(findmnt -rno SOURCE | grep ^/dev/sd | grep -v "^$(lsblk -npro NAME /dev/disk/by-label/DDAYTEST)" | grep -vF "$(. /usr/local/sbin/ddayos-lib; live_disk)")" ]'
  ok "home is not saved" '! grep -q persistence /proc/cmdline && [ ! -e /home/dday/marker ]'
  ok "boot part is read-only" 'findmnt -no OPTIONS /run/live/medium | grep -q "^ro"'
  ok "secret address hidden from other users" '! ps -eo args | grep -v grep | grep -qE "127.0.0.1:8789/[0-9a-f]{32}/"'
  ok "sandbox has the second wall" 'runuser -u dday -- bwrap --unshare-all --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib64 /lib64 /usr/bin/true'
  ok "short passphrase refused" '! echo short | ddayos-saved --stdin'; echo "tulip-anchor-velvet-canyon" | ddayos-saved --stdin; ok "saved area made" '[ $? = 0 ]'
  ok "will not overwrite it" '! echo "tulip-anchor-velvet-canyon" | ddayos-saved --stdin';;
save) ok "saved area in use" 'findmnt -rno TARGET,SOURCE | grep -q "persistence\|/dev/mapper"'; findmnt -rno TARGET,SOURCE | grep mapper; ok "marker not there yet" '[ ! -e /home/dday/marker ]'; echo kept > /home/dday/marker; ok "cannot remake it while in use" '! echo "tulip-anchor-velvet-canyon" | ddayos-saved --stdin';;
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
