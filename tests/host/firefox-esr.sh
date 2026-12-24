# Widgets in the Firefox that the booted system has, with real key presses. In a debian:13 container: /r repository, /stick DDayOS folder (read-only), /host ddayos for Linux
export DEBIAN_FRONTEND=noninteractive; command -v firefox-esr >/dev/null || { apt-get update -qq; apt-get install -y -qq --no-install-recommends firefox-esr xvfb xdotool openbox python3 curl procps >/dev/null 2>&1; }
id dday >/dev/null 2>&1 || useradd -m dday; rm -rf /s; mkdir -p /s/apps/linux-x64 /s/models /s/my-files /s/docs; cp /host/ddayos /s/apps/linux-x64/; ln -s /stick/docs/cards /stick/docs/html /s/docs/; chown -R dday /s
python3 -c "
import sys; sys.path.insert(0, '/r/tests/host'); import re; from widget_routes import NET
print('\n'.join('127.0.0.1 ' + re.sub(r'\W+', '-', n) + '.leak.example' for n in NET))" >> /etc/hosts
cat > /tmp/run.sh <<'R'
export DISPLAY=:7 HOME=/home/dday; Xvfb :7 -screen 0 1280x900x24 >/dev/null 2>&1 & sleep 1; openbox >/dev/null 2>&1 &
mkfifo /tmp/in 2>/dev/null; (sleep 300 > /tmp/in) & /s/apps/linux-x64/ddayos nobrowser docs --root /s < /tmp/in > /tmp/out 2>&1 &
for i in $(seq 40); do u=$(grep -o 'http://127[^ ]*' /tmp/out | head -1); [ -n "$u" ] && break; sleep .3; done
MOZ_LOG=nsHostResolver:5 MOZ_LOG_FILE=/tmp/dns firefox-esr --marionette --no-remote --profile $(mktemp -d) about:blank >/dev/null 2>&1 &
python3 /r/tests/host/firefox_esr.py "$u"
R
su dday -c 'bash /tmp/run.sh'; pkill -u dday; true
