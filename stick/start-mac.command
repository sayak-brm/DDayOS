#!/bin/sh
# Double-click, or run in Terminal:  sh start-mac.command [docs] [cpu]
exec sh "$(dirname "$0")/apps/shared/start-unix.sh" "$@"
