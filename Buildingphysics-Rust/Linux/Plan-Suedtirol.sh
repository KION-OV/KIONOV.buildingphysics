#!/bin/sh
set -eu
exec sh "$(dirname "$0")/Start.sh" --plan-bz "$@"
