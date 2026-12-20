#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ "$#" -gt 0 ]; then
    exec sh "$here/Start.sh" "$1" --klimahaus
fi
root="$here/../../../output/KlimaHaus-Jahr"
for study in "$here/Haus-am-Hof.kionovbp" "$root/Haus-am-Hof-Wohnen-Vier.kionovbp"; do
    if [ -f "$study" ]; then
        exec sh "$here/Start.sh" "$study" --klimahaus
    fi
done
if [ -f "$here/../Beispiel/Bauteile.kionovbp" ]; then
    exec sh "$here/Start.sh" "$here/../Beispiel/Bauteile.kionovbp" --klimahaus --kh-residential-example
fi
if [ -f "$root/Haus-am-Hof.kionovbp" ]; then
    exec sh "$here/Start.sh" "$root/Haus-am-Hof.kionovbp" --klimahaus
fi
exec sh "$here/Start.sh" --klimahaus
