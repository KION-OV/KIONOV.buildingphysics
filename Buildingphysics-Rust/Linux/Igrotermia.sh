#!/bin/sh
set -eu
cd "$(dirname "$0")"
exec sh ./Start.sh --moisture --it "$@"
