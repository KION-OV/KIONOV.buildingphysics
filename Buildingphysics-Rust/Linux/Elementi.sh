#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -f ./Beispiel/Bauteile.kionovbp ]; then sample=./Beispiel/Bauteile.kionovbp; else sample=../Beispiel/Bauteile.kionovbp; fi
exec sh ./Start.sh "$sample" --components --it "$@"
