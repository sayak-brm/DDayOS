# In a privileged debian:13 container, no network needed after setup. /stick DDayOS folder (read-only), /host ddayos binary, /t tests
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends curl python3 procps >/dev/null 2>&1; useradd -m dday
mkdir -p /s/apps /s/my-files; cp -r /stick/apps/linux-x64 /stick/apps/shared /s/apps/; cp /host/ddayos /s/apps/linux-x64/; cp /t/../../stick/apps/shared/start-unix.sh /s/apps/shared/; cp /r/stick/start-linux.sh /s/; mkdir -p /s/docs
ln -s /stick/models /s/models; mkdir /s/docs/zim; for z in /stick/docs/zim/zimgit-w*.zim /stick/docs/zim/devdocs_en_c_*.zim; do ln -s $z /s/docs/zim/; done; chown -R dday /s
cat > /run.sh <<'R'
mkfifo /tmp/in; sh /s/start-linux.sh nobrowser cpu < /tmp/in > /tmp/log 2>&1 & exec 9>/tmp/in
for i in $(seq 60); do u=$(grep -o 'http://[^ ]*' /tmp/log); [ -n "$u" ] && break; sleep 1; done; grep -v http /tmp/log
for i in $(seq 900); do s=$(curl -s ${u}api/status); echo "$s" | grep -q '"phase":"ready"' && break; sleep 1; done; echo "model ready after ${i}s"
sleep 20; echo "20 s later alive: kiwix $(pgrep -c kiwix-serve), llama $(pgrep -c llama-server)"
q() { curl -s -m 300 ${u}api/chat -H 'Content-Type: application/json' -d "$1" | grep -oE '"(text|error|note|title)":"[^"]*"' | sed 's/^"[a-z]*":"//;s/"$//' | tr -d '\n' | cut -c1-400; echo; }
q '{"messages":[{"role":"user","content":"Capital of France? One word."}]}'; q '{"messages":[{"role":"user","content":"How long do I boil water to make it safe?"}],"docs":true}'
echo "secret in command lines of others: $(ps -eo args | grep -c "$(echo $u | cut -d/ -f4)" )"
f=$(curl -s ${u}api/status | grep -o '"frame":[0-9]*' | cut -d: -f2); echo "widget frame, IPv4 and IPv6: $(curl -4 -s -o /dev/null -w '%{http_code}' http://localhost:$f/) $(curl -6 -s -o /dev/null -w '%{http_code}' http://localhost:$f/)"
w=$(curl -s ${u}api/widget/save -H 'Content-Type: application/json' -d '{"title":"Test","code":"<p>x"}'); ls -l /s/my-files/widgets; echo "$w; $(curl -s ${u}api/widgets)"
# killed hard: nothing may stay
pkill -9 -x ddayos; sleep 2; echo "left after a hard kill: $(pgrep -c "kiwix-serve|llama-server")"; ls -d /tmp/ddayos-* | wc -l
exec 9>&-; sh /s/start-linux.sh nobrowser docs < /tmp/in > /tmp/log2 2>&1 & exec 9>/tmp/in; sleep 6; echo >&9; sleep 3; echo "left after a normal stop: $(pgrep -c 'kiwix-serve|llama-server|ddayos'), temporary folders: $(ls -d /tmp/ddayos-* 2>/dev/null | wc -l)"
R
su dday -c 'bash /run.sh'
