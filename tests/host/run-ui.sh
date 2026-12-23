#!/bin/sh
# usage: run-ui.sh PYTHON URL SHOT_DIR LOG   (starts the fake service, runs ui.py, shows what the service saw)
here=$(dirname "$0"); "$1" "$here/fake_service.py" 18900 >"$4" 2>&1 & f=$!; sleep 1
"$1" "$here/ui.py" "$2" "$3" 18900; r=$?; echo "service saw:"; cat "$4"; kill $f; exit $r
