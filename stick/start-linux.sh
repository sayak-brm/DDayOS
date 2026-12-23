#!/bin/sh
# Run with:  sh start-linux.sh [docs] [cpu]
exec sh "$(dirname "$0")/apps/shared/start-unix.sh" "$@"
