#!/bin/sh
set -eu
exec sh "$(dirname "$0")/Start.sh" --joint-hygro --all-joints-example --de "$@"
