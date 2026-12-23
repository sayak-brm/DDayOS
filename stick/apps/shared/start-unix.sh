#!/bin/sh
# Linux and macOS launcher (POSIX sh). Started by start-linux.sh and start-mac.command.
# Listens on 127.0.0.1 only, stops only the programs it started, keeps logs in a temporary folder it removes.
root=$(cd "$(dirname "$0")/../.." && pwd) || exit 1
docs_only=; cpu_only=; no_browser=
for a in "$@"; do case "$a" in docs) docs_only=1;; cpu) cpu_only=1;; nobrowser) no_browser=1;; esac; done
os=$(uname -s)
case "$os-$(uname -m)" in
  Linux-x86_64)  plat=linux-x64;;
  Darwin-arm64)  plat=mac-arm64;;
  Darwin-x86_64) plat=mac-x64; docs_only=1; echo "  No chat on Intel Macs yet: documents only.";;
  *) echo "  No programs for this computer ($os $(uname -m)). Open START-HERE.html for the plain documents."; exit 1;;
esac
bin="$root/apps/$plat"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/ddayos-XXXXXX") || exit 1
kiwix=; chat=
cleanup() { trap - EXIT INT TERM HUP; for p in $kiwix $chat; do kill "$p" 2>/dev/null; done; wait 2>/dev/null; rm -rf "$tmp"; exit "${1:-0}"; }
trap 'cleanup 0' INT TERM HUP
trap 'cleanup $?' EXIT

if [ "$os" = Darwin ] && xattr -lr "$bin" 2>/dev/null | grep -q com.apple.quarantine; then
  echo "  macOS marked these programs as downloaded from the internet and will refuse to run them (they are unsigned)."
  printf "  Only continue if you trust where this folder came from. Remove the mark? [y/N] "; read -r r
  case "$r" in [yY]*) xattr -dr com.apple.quarantine "$bin";; *) echo "  Stopped. The plain documents in START-HERE.html still work."; exit 1;; esac
fi
# Many Linux desktops mount sticks so that programs cannot run from them. Then run a temporary copy.
"$bin/kiwix-serve" --version >/dev/null 2>&1 || {
  cp -R "$bin" "$tmp/bin" && chmod +x "$tmp/bin/"* && bin="$tmp/bin"
  "$bin/kiwix-serve" --version >/dev/null 2>&1 || echo "  Programs from this folder do not run on this computer."
}
if [ -f "$bin/ddayos" ]; then   # the full DDayOS program; the rest of this script is the simple version without it
  trap - EXIT INT TERM HUP
  "$bin/ddayos" --root "$root" "$@"; r=$?
  # 126, 127: it could not be run at all. 1: it could not start. Anything else: it ran, so stop here.
  case $r in 1|126|127) ;; *) rm -rf "$tmp"; exit $r;; esac
  trap 'cleanup 0' INT TERM HUP; trap 'cleanup $?' EXIT
  echo "  The main DDayOS program did not work. Starting the simple version instead."
fi
export LD_LIBRARY_PATH="$bin${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

get() { if command -v curl >/dev/null 2>&1; then curl -fs --noproxy '*' -m 2 -o /dev/null "$1"; else wget -q --no-proxy -T 2 -t 1 -O /dev/null "$1"; fi; }
open_url() { [ -n "$no_browser" ] && return; if [ "$os" = Darwin ]; then open "$1"; else xdg-open "$1" >/dev/null 2>&1 & fi; }
used() { if command -v ss >/dev/null 2>&1; then ss -Hltn "sport = :$1" | grep -q .; elif command -v lsof >/dev/null 2>&1; then lsof -nP -iTCP:"$1" -sTCP:LISTEN >/dev/null 2>&1; else return 1; fi; }
port() { p=$1; while used "$p"; do p=$((p + 10)); done; echo "$p"; }
wait_url() { n=0; while [ $n -lt "$3" ]; do get "$1" && return 0; kill -0 "$2" 2>/dev/null || return 1; sleep 1; n=$((n + 1)); done; return 1; }

printf '\n  DDayOS: documents and chat, on this computer only\n\n'
if ls "$root"/docs/zim/*.zim >/dev/null 2>&1; then
  p=$(port 8790)
  (cd "$root/docs" && exec "$bin/kiwix-serve" --address 127.0.0.1 --port "$p" --blockexternal --skipInvalid zim) >"$tmp/docs.log" 2>&1 & kiwix=$!
  if wait_url "http://127.0.0.1:$p/" $kiwix 600; then echo "  Documents:  http://127.0.0.1:$p/"; open_url "http://127.0.0.1:$p/"
  else echo "  The document library did not start. Open START-HERE.html for the plain documents."; tail -5 "$tmp/docs.log"; fi
fi

model=$(ls -Sr "$root"/models/*.gguf 2>/dev/null | head -1)
if [ "$os" = Darwin ]; then ram=$(($(sysctl -n hw.memsize) / 1048576)); else ram=$(($(sed -n 's/^MemTotal: *\([0-9]*\).*/\1/p' /proc/meminfo) / 1024)); fi
if [ -z "$docs_only" ] && [ -n "$model" ] && [ "$ram" -lt 7000 ]; then
  printf '  This computer has %s MB of memory. The chat may be very slow or make it unresponsive.\n  Start the chat anyway? [y/N] ' "$ram"; read -r r
  case "$r" in [yY]*) ;; *) docs_only=1;; esac
fi
if [ -z "$docs_only" ] && [ -n "$model" ]; then
  if [ -z "$cpu_only" ]; then   # a graphics driver can crash or hang, so it is tried first in a separate process
    "$bin/llama-server" --list-devices >"$tmp/gpu.log" 2>&1 & g=$!; n=0
    while kill -0 $g 2>/dev/null && [ $n -lt 10 ]; do sleep 1; n=$((n + 1)); done
    if kill -9 $g 2>/dev/null; then cpu_only=1; fi
    wait $g 2>/dev/null || cpu_only=1
    grep -Eq '^ +(Vulkan|MTL|Metal)[0-9]*:' "$tmp/gpu.log" || cpu_only=1
  fi
  secret=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')   # random address path per session
  for mode in gpu cpu; do
    if [ $mode = gpu ]; then [ -n "$cpu_only" ] && continue; dev=; else dev="--device none"; fi
    p=$(port 8791); base="http://127.0.0.1:$p/$secret"
    echo "  Chat: loading $(basename "$model" .gguf) on the $mode. From a USB stick this can take minutes."
    # shellcheck disable=SC2086
    "$bin/llama-server" -m "$model" --host 127.0.0.1 --port "$p" --api-prefix "/$secret" --cors-origins localhost \
      --offline --no-slots -np 1 -c 8192 --cache-ram 512 --load-mode none --reasoning off $dev >"$tmp/chat.log" 2>&1 & chat=$!
    if wait_url "$base/health" $chat 900; then
      echo "  Chat:       $base/"
      echo "  The chat model can be wrong. Check medical and safety answers in the documents."
      open_url "$base/"; break
    fi
    echo "  The chat did not start on the $mode."; tail -5 "$tmp/chat.log"; kill $chat 2>/dev/null; chat=
  done
fi
if [ -z "$kiwix$chat" ]; then exit 1; fi
printf '\n  Keep this window open. Press Enter here to stop everything.\n\n'
read -r _ || wait
