#!/bin/bash
# This script only runs as the anonymous user of a no-network test guest.
set -euo pipefail
test "$HOME" = /run/probe
test "$BP_OFFLINE_TEST" = grat-iso
test "$(id -u)" = 65534
cd "$HOME"
export GSK_RENDERER=cairo LIBGL_ALWAYS_SOFTWARE=1 WLR_RENDERER=pixman WLR_NO_HARDWARE_CURSORS=1
export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 MESA_SHADER_CACHE_DISABLE=true
export XDG_CONFIG_HOME="$HOME/.config" XDG_CACHE_HOME="$HOME/.cache"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
if [[ $1 = shell ]]; then
    echo "BP-GRAT-VERSION $(niri --version)"
    /bin/sh /bp/Start.sh /bp/Haus-am-Hof.kionovbp --de --calculate --export DE --save Ergebnis.kionovbp
    /bin/sh /bp/Start.sh Ergebnis.kionovbp --it --export IT
    test -s DE/Arbeitsbericht-DE.pdf
    test -s IT/Relazione-IT.pdf
    /bin/sh /bp/Start.sh --hygro --save Solver64.kionovbp
    test -s Solver64.kionovbp
    /bin/sh /bp/Start.sh --joint-hygro --save JointHAM.kionovbp --export JointHAM
    test -s JointHAM/Anschlussfeuchte-DE.csv
    /bin/sh /bp/Start.sh --joint-hygro --detail-example --save Details.kionovbp --export Details
    /bin/sh /bp/Start.sh --joint-hygro --balcony-example --it --save Balcony.kionovbp --export Balcony
    /bin/sh /bp/Start.sh --joint-hygro --all-joints-example --save Full.kionovbp --export Full
    /bin/sh /bp/Start.sh Full.kionovbp --it --export FullIT
    /bin/sh /bp/Start.sh --joint-hygro --installation-example --joint-index 72 --save Posed.kionovbp --export Posed
    test "$(wc -l < Posed/Wasserbilanz-DE.csv)" -eq 2
    test -s Full/Anschlussfeuchte-DE.csv
    test -s FullIT/Umidita-nodi-IT.csv
    test -s Details/Anschlussfeuchte-DE.csv
    test -s Balcony/Umidita-nodi-IT.csv
    echo BP-GRAT-SOLVER64
    echo BP-GRAT-PROJECT
    # Keep Grat's installed layout and application rules. Replace autostarts only
    # in this temporary config. No personal session or other application is started.
    sed '/^[[:space:]]*spawn-at-startup/d' /etc/skel/.config/niri/config.kdl > test.kdl
    echo 'spawn-at-startup "/bin/bash" "/bp/desktop.sh" "desktop"' >> test.kdl
    niri validate -c "$HOME/test.kdl"
    dbus-run-session -- cage -d -- niri --config "$HOME/test.kdl" >> log 2>&1 || test -s ok
    test -s ok
    exit 0
fi
test "$1" = desktop
exec >>"$HOME/log" 2>&1
finish() {
    if [[ -n $(printenv NIRI_SOCKET || true) ]]; then
        niri msg action quit --skip-confirmation || true
    fi
}
trap finish EXIT
echo "BP-GRAT-WAYLAND $WAYLAND_DISPLAY"
test -S "$NIRI_SOCKET"
if [ -z "$(printenv DISPLAY || true)" ]; then
    xwayland-satellite :45 &
    export DISPLAY=:45
fi
echo "BP-GRAT-X11 $DISPLAY"
niri msg --json outputs
run_app() {
    local lang="$1" image="$2" active=""
    if test "${3:-}" = full; then
        echo "BP-FULL-WINDOW $lang"
        if test "$lang" = "--it"; then
            /bp/Dettagli-posa.sh &
        else
            /bp/Einbaudetails.sh &
        fi
    elif test -x /bp/Bauteile.sh; then
        echo "BP-ELEMENTS-WINDOW $lang"
        if test "$lang" = "--it"; then
            /bp/Elementi.sh &
        else
            /bp/Bauteile.sh &
        fi
    else
        /bin/sh /bp/Start.sh Ergebnis.kionovbp "$lang" &
    fi
    local app=$!
    for step in $(seq 1 160); do
        kill -0 "$app"
        active="$(niri msg --json windows)"
        if [[ "$active" = *KIONOV.buildingphysics* ]]; then break; fi
        sleep 0.25
    done
    echo "BP-GRAT-WINDOW $lang $active"
    test "$active" != "[]"
    [[ "$active" = *KIONOV.buildingphysics* ]]
    niri msg action maximize-column
    # Mapping an Xwayland window is asynchronous. A blank background is still a
    # valid PNG. Require two fully rendered frames before closing this instance.
    local ready=0 count=0 bytes=0
    for count in $(seq 1 32); do
        sleep 0.8
        kill -0 "$app"
        grim "$image"
        bytes=$(stat --format=%s "$image")
        # Sample the uncompressed RGB output. Flat frames, the shell alone
        # and a mapped but blank window must never count as two app frames.
        grim -t ppm "$HOME/sample.ppm"
        if LC_ALL=C grep -aFq $'\x10\x1b\x2c\x10\x1b\x2c\x10\x1b\x2c' "$HOME/sample.ppm" &&
           LC_ALL=C grep -aFq $'\xf7\xf8\xfa\xf7\xf8\xfa\xf7\xf8\xfa' "$HOME/sample.ppm" &&
           LC_ALL=C grep -aFq $'\xeb\xf1\xf5\xeb\xf1\xf5\xeb\xf1\xf5' "$HOME/sample.ppm"; then
            ready=$((ready+1))
            [ "$ready" -ge 2 ] && break
        else
            ready=0
        fi
    done
    echo "BP-GRAT-FRAME $lang samples=$count bytes=$bytes consecutive=$ready"
    test "$ready" -ge 2
    niri msg --json windows
    niri msg action close-window
    for step in $(seq 1 100); do
        if ! kill -0 "$app" 2>/dev/null; then break; fi
        sleep 0.25
    done
    if kill -0 "$app" 2>/dev/null; then exit 6; fi
    wait "$app"
    echo "BP-GRAT-CLOSED $lang"
}
run_app --de Grat.png
run_app --it Italiano.png
! cmp --silent Grat.png Italiano.png
if test -x /bp/Bauteile.sh; then
    run_app --de Grat.png full
    run_app --it Italiano.png full
    ! cmp --silent Grat.png Italiano.png
fi
if test -f /bp/return-template.xlsm; then
    for lang in de it; do
        if test -f /bp/return-pair-A-source.xlsm; then
            /bin/sh /bp/Start.sh --kh-open-roundtrip-pair \
                /bp/return-pair-A-source.xlsm /bp/return-pair-A-export.xlsx /bp/return-pair-A-returned.xlsm \
                /bp/return-pair-B-source.xlsm /bp/return-pair-B-export.xlsx /bp/return-pair-B-returned.xlsm \
                --kh-template /bp/return-template.xlsm "--$lang" --native-probe "$HOME/Import-$lang.png"
        else
            /bin/sh /bp/Start.sh --kh-open-roundtrip /bp/return-source.xlsm /bp/return-export.xlsx \
                /bp/return-returned.xlsm --kh-template /bp/return-template.xlsm \
                "--$lang" --native-probe "$HOME/Import-$lang.png"
        fi
        test -s "$HOME/Import-$lang.png"
        echo "BP-GRAT-RETURN $lang"
        if test -f /bp/return-companion.json; then
            /bin/sh /bp/Start.sh --kh-open-xlsx /bp/return-export.xlsx /bp/return-companion.json \
                --kh-template /bp/return-template.xlsm "--$lang" --native-probe "$HOME/XLSX-$lang.png"
            test -s "$HOME/XLSX-$lang.png"
            echo "BP-GRAT-XLSX $lang"
        fi
        if test -f /bp/return-second.xlsx; then
            /bin/sh /bp/Start.sh --kh-open-exports /bp/return-export.xlsx /bp/return-second.xlsx \
                --kh-template /bp/return-template.xlsm "--$lang" --native-probe "$HOME/Exporte-$lang.png"
            test -s "$HOME/Exporte-$lang.png"
            echo "BP-GRAT-EXPORTS $lang"
            KIONOV_KH_TEMPLATE=/bp/return-template.xlsm /bin/sh /bp/Start.sh \
                /bp/return-raft.kionovbp --kh-r-a11-example --klimahaus "--$lang" \
                --native-probe "$HOME/Sockel-$lang.png"
            test -s "$HOME/Sockel-$lang.png"
            echo "BP-GRAT-RAFT $lang"
        fi
    done
    if cmp --silent Import-de.png Import-it.png; then exit 8; fi
fi
echo 'OK' > ok
echo BP-GRAT-DESKTOP-OK
