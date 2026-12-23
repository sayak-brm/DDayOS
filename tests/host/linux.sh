# In a privileged debian:13 container, no network needed after setup. /stick DDayOS folder (read-only), /host ddayos binary, /t tests, /clang compiler files
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends curl python3 procps bubblewrap >/dev/null 2>&1; useradd -m dday
mkdir -p /s/apps /s/my-files; cp -r /stick/apps/linux-x64 /stick/apps/shared /s/apps/; cp /host/ddayos /s/apps/linux-x64/; cp /t/../../stick/apps/shared/start-unix.sh /s/apps/shared/; cp /r/stick/start-linux.sh /s/; mkdir -p /s/apps/shared/clang /s/docs; cp /clang/llvm.core.wasm /clang/llvm-resources.tar /s/apps/shared/clang/
ln -s /stick/models /s/models; mkdir /s/docs/zim; for z in /stick/docs/zim/zimgit-w*.zim /stick/docs/zim/devdocs_en_c_*.zim; do ln -s $z /s/docs/zim/; done; chown -R dday /s; echo SECRET-MARKER-42 > /home/dday/secret.txt; chmod 644 /home/dday/secret.txt; chmod 755 /home/dday
cat > /run.sh <<'R'
mkfifo /tmp/in; sh /s/start-linux.sh nobrowser cpu < /tmp/in > /tmp/log 2>&1 & exec 9>/tmp/in
for i in $(seq 60); do u=$(grep -o 'http://[^ ]*' /tmp/log); [ -n "$u" ] && break; sleep 1; done; grep -v http /tmp/log
for i in $(seq 900); do s=$(curl -s ${u}api/status); echo "$s" | grep -q '"phase":"ready"' && break; sleep 1; done; echo "model ready after ${i}s"
sleep 20; echo "20 s later alive: kiwix $(pgrep -c kiwix-serve), llama $(pgrep -c llama-server)"
q() { curl -s -m 300 ${u}api/chat -H 'Content-Type: application/json' -d "$1" | grep -oE '"(text|error|note|title)":"[^"]*"' | sed 's/^"[a-z]*":"//;s/"$//' | tr -d '\n' | cut -c1-400; echo; }
q '{"messages":[{"role":"user","content":"Capital of France? One word."}]}'; q '{"messages":[{"role":"user","content":"How long do I boil water to make it safe?"}],"docs":true}'
echo "secret in command lines of others: $(ps -eo args | grep -c "$(echo $u | cut -d/ -f4)" )"
python3 /t/sandbox_probes.py $u /s/apps/linux-x64/ddayos /home/dday/secret.txt | grep -E 'FAIL|ALL PASS'
curl -s ${u}api/run -H 'Content-Type: application/json' -d '{"source":"int main(void){for(;;){}}","seconds":8}' >/dev/null & sleep 4; echo "worker inside bubblewrap: $(pgrep -af bwrap | grep -c -- --worker)"; wait $!
# killed hard: nothing may stay
pkill -9 -x ddayos; sleep 2; echo "left after a hard kill: $(pgrep -c "kiwix-serve|llama-server|bwrap")"; ls -d /tmp/ddayos-* | wc -l
exec 9>&-; sh /s/start-linux.sh nobrowser docs < /tmp/in > /tmp/log2 2>&1 & exec 9>/tmp/in; sleep 6; echo >&9; sleep 3; echo "left after a normal stop: $(pgrep -c 'kiwix-serve|llama-server|ddayos'), temporary folders: $(ls -d /tmp/ddayos-* 2>/dev/null | wc -l)"
R
su dday -c 'bash /run.sh'
