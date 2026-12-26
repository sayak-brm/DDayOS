# Widgets in Chromium with a real mouse and real keys: may a person use a widget, and does a false word for a press help it?
# In a debian:13 container: /r repository, /stick DDayOS folder (read-only), /host ddayos for Linux
export DEBIAN_FRONTEND=noninteractive; command -v chromium >/dev/null || { apt-get update -qq; apt-get install -y -qq --no-install-recommends chromium xvfb xdotool openbox python3 python3-pip curl procps >/dev/null 2>&1; }
python3 -c "import playwright" 2>/dev/null || pip install --break-system-packages -q playwright 2>/dev/null
id dday >/dev/null 2>&1 || useradd -m dday; rm -rf /m; mkdir -p /m/apps/linux-x64 /m/models /m/my-files /m/docs; cp /host/ddayos /m/apps/linux-x64/; ln -s /stick/docs/cards /stick/docs/html /m/docs/; chown -R dday /m
cat > /tmp/mouse.sh <<'R'
export DISPLAY=:9 HOME=/home/dday; Xvfb :9 -screen 0 1280x900x24 >/dev/null 2>&1 & sleep 1; openbox >/dev/null 2>&1 &
rm -f /tmp/min; mkfifo /tmp/min; (sleep 200 > /tmp/min) & /m/apps/linux-x64/ddayos nobrowser docs --root /m < /tmp/min > /tmp/mout 2>&1 & d=$!
for i in $(seq 40); do u=$(grep -o 'http://127[^ ]*' /tmp/mout | head -1); [ -n "$u" ] && break; sleep .3; done
chromium --no-sandbox --no-first-run --remote-debugging-port=9333 --user-data-dir=$(mktemp -d) --window-position=0,0 --window-size=1240,860 "$u" >/dev/null 2>&1 & c=$!
for i in $(seq 40); do curl -s http://127.0.0.1:9333/json/version >/dev/null && break; sleep .5; done; sleep 2
python3 /r/tests/host/real_mouse.py; r=$?; kill $c $d; exit $r
R
echo "program $(sha256sum < /host/ddayos)"; su dday -c 'PYTHONDONTWRITEBYTECODE=1 bash /tmp/mouse.sh'
