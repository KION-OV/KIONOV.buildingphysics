#!/bin/bash
# Called only by Offline-Test.py in its throw-away, network-free guest.
set -euo pipefail
test "$PWD" = /run/bp/work
test -e /dev/vdb
test "$(blockdev --getro /dev/vdb)" = 1
test -f /run/bp/m/desktop.sh
echo BP-GRAT-BEGIN
export LC_ALL=C.UTF-8
base=/run/bp
root=$base/root
mkdir -p "$base"/{iso,source,rw,workdir,root}
mount -o ro -t iso9660 /dev/vdb "$base/iso"
test -f "$base/iso/system.sqfs"
# The ISO is a build product. Its squashfs stays read-only even inside the guest.
mount -t squashfs -o ro,loop "$base/iso/system.sqfs" "$base/source"
mount -t overlay overlay -o lowerdir="$base/source",upperdir="$base/rw",workdir="$base/workdir" "$root"
for dir in dev proc sys; do
    mount --rbind "/$dir" "$root/$dir"
    mount --make-rslave "$root/$dir"
done
test -x "$root/usr/bin/niri"
test -x "$root/usr/bin/Xwayland"
test -x "$root/usr/bin/xwayland-satellite"
mkdir -p "$root/run" "$root/tmp/.X11-unix"
chmod 1777 "$root/tmp" "$root/tmp/.X11-unix"
install -d -m 700 -o 65534 -g 65534 "$root/run/probe" "$root/run/probe/session"
mkdir -p "$root/bp"
if test -f "$base/m/package.tar.gz"; then
    tar -xzf "$base/m/package.tar.gz" -C "$root/bp" --strip-components=1
    (cd "$root/bp" && sha256sum --quiet -c Pruefsummen.sha256)
    test -x "$root/bp/KIONOV-buildingphysics"
    test -x "$root/bp/Start.sh"
    test -x "$root/bp/Beispiel.sh"
    test -x "$root/bp/Esempio.sh"
    test -x "$root/bp/Bauteile.sh"
    test -x "$root/bp/Elementi.sh"
    install -m 644 "$base/m/plan.json" "$root/bp/plan.json"
    test -x "$root/bp/Plan-Suedtirol.sh"
    echo BP-GRAT-PACKAGE-OK
else
    install -m 755 ./kionov "$root/bp/KIONOV-buildingphysics"
    install -m 755 "$base/m/start.sh" "$root/bp/Start.sh"
fi
if test -f "$base/m/return-template.xlsm"; then
    install -m 444 "$base/m/return-template.xlsm" "$root/bp/return-template.xlsm"
    if test -f "$base/m/return-pair-A-source.xlsm"; then
        for letter in A B; do
            for role in source.xlsm export.xlsx returned.xlsm; do
                file="return-pair-$letter-$role"
                install -m 444 "$base/m/$file" "$root/bp/$file"
            done
        done
    else
        for file in return-source.xlsm return-export.xlsx return-returned.xlsm; do
            install -m 444 "$base/m/$file" "$root/bp/$file"
        done
    fi
    if test -f "$base/m/return-second.xlsx"; then
        install -m 444 "$base/m/return-second.xlsx" "$root/bp/return-second.xlsx"
        install -m 444 "$base/m/return-raft.kionovbp" "$root/bp/return-raft.kionovbp"
        (cd "$root/bp" && sha256sum return-raft.kionovbp)
    fi
    (cd "$root/bp" && sha256sum return-*.xlsm return-*.xlsx)
    if test -f "$base/m/return-companion.json"; then
        install -m 444 "$base/m/return-companion.json" "$root/bp/return-companion.json"
        (cd "$root/bp" && sha256sum return-companion.json)
    fi
fi
install -m 644 ./input.kionovbp "$root/bp/Haus-am-Hof.kionovbp"
install -m 755 "$base/m/desktop.sh" "$root/bp/desktop.sh"
if ! test -s "$root/etc/machine-id"; then
    tr -d - < /proc/sys/kernel/random/uuid > "$root/etc/machine-id"
fi
guest() {
    local seconds=260
    if test -f "$root/bp/return-template.xlsm"; then seconds=900; fi
    timeout -k 6 "$seconds" chroot --userspec=65534:65534 "$root" /usr/bin/env -i PATH=/usr/local/bin:/usr/bin HOME=/run/probe USER=nobody LOGNAME=nobody XDG_RUNTIME_DIR=/run/probe/session XDG_CURRENT_DESKTOP=niri XDG_SESSION_DESKTOP=grat XDG_SESSION_TYPE=wayland LC_ALL=C.UTF-8 BP_OFFLINE_TEST=grat-iso "$@"
}
if test -f "$root/bp/plan.json"; then
    guest /bin/sh /bp/Plan-Suedtirol.sh /bp/plan.json --it --save /run/probe/import.kionovbp
    python3 - "$root/run/probe/import.kionovbp" <<'PYPLAN'
import sys,json
p=json.load(open(sys.argv[1]))['data']['project']
assert p['site']['region']=='Provincia autonoma di Bolzano' and p['site']['north']==30 and p['cases'][0]['fabric']['uw']==0.93
print("BP-PLAN-BZ-OK")
PYPLAN
    for n in 1 2; do
        python3 - "$root/bp" "$n" <<'PYLIB'
from pathlib import Path
import sys,json
bp=Path(sys.argv[1])
p=json.loads((bp/'plan.json').read_bytes())
lib=json.loads((bp/'Bibliothek/Beispiele.json').read_bytes())
n=int(sys.argv[2])
w=lib["walls"][0]
w["revision"]=n
w["r_db"][3]=47 if n==1 else 39
lib["materials"]["M"]["lambda"]=0.036 if n==1 else 0.048
entry=dict(wall=w,materials=[lib["materials"][k] for k in w["layers"]])
p.update(meta=dict(uid="grat-biblio",project="GRAT",code="LIB"),commit=dict(number=n),
         catalog={str(f["wall"]):entry for f in p["model"]["faces"] if f["to"] is None})
(bp/'Haus.bp-plan.json').write_text(json.dumps(p))
PYLIB
        if test "$n" = 1; then
            guest /bin/sh /bp/Plan-Suedtirol.sh /bp/Haus.bp-plan.json --save /run/probe/v1.kionovbp
        else
            guest /bin/sh /bp/Start.sh /run/probe/v1.kionovbp --save /run/probe/v2.kionovbp
        fi
        python3 - "$root/run/probe/v$n.kionovbp" "$n" <<'PYLIB'
import sys,json
n=int(sys.argv[2])
d=json.load(open(sys.argv[1]))["data"]
assert d["link"]["revision"]==n
for c in d["project"]["cases"]:
    assert c["catalogue"]["wall"]["r_db"][3]==[47,39][n-1]
    assert c["fabric"]["layers"][1]["conductivity"]==[0.036,0.048][n-1]
    assert c["catalogue"]["materials"][3]["alpha"][3]==0.06
    assert c["wall_default"]["catalogue"]==c["catalogue"]
    assert c["wall_default"]["layers"][1]["conductivity"]==c["fabric"]["layers"][1]["conductivity"]
print("BP-LIBRARY-OK",n)
PYLIB
    done
    guest /bin/sh /bp/Bauteile.sh --heat --save /run/probe/types.kionovbp
    guest /bin/sh /bp/Elementi.sh --export /run/probe/it-elements
    test -s "$root/run/probe/it-elements/Elementi-IT.csv"
    test -s "$root/run/probe/it-elements/Dati-acustici-IT.csv"
    test -s "$root/run/probe/it-elements/Strati-IT.csv"
    test -s "$root/run/probe/it-elements/Libreria-elementi.json"
    python3 - "$root/run/probe/types.kionovbp" "$root/bp/Beispiel/Bauteile.kionovbp" <<'PYTYPES'
import sys,json,math
new,reference=[json.load(open(name))["data"] for name in sys.argv[1:]]
def heat(s):return [r["result"]["values"]["h"] for r in s["records"] if r["result"]["method"]=="Heat"]
assert len(heat(new))==len(heat(reference))==2
for i in [0,1]:
    assert math.isclose(heat(new)[i],heat(reference)[i],rel_tol=0,abs_tol=1e-8)
    assert len(new["project"]["cases"][i]["parts"]["assignments"])==60
print("BP-ELEMENTS-SAMPLE-OK", heat(new))
PYTYPES
    for v in 1 2; do
        cp "$root/bp/Beispiel/Plan/Stand-$v.bp-plan.json" "$root/bp/Elements.bp-plan.json"
        if test "$v" = 1; then
            guest /bin/sh /bp/Plan-Suedtirol.sh /bp/Elements.bp-plan.json --heat --save /run/probe/elements-1.kionovbp
        else
            guest /bin/sh /bp/Start.sh /run/probe/elements-1.kionovbp --it --heat --save /run/probe/elements-2.kionovbp
        fi
        python3 - "$root/run/probe/elements-$v.kionovbp" "$root/bp/Elements.bp-plan.json" "$v" <<'PYELEMENTS'
import sys,json,math
study,plan=[json.load(open(p)) for p in sys.argv[1:3]]
d=study["data"]
v=int(sys.argv[3])
assert d["link"]["revision"]==v
assert len(d["records"])==2 and all(r["result"]["method"]=="Heat" for r in d["records"])
assert all(c["parts"]==plan["parts"] for c in d["project"]["cases"])
assert len(plan["parts"]["assignments"])==60
h=d["records"][0]["result"]["values"]
assert math.isclose(h["h"],sum(r["h"] for r in h["components"]),abs_tol=1e-8)
assert plan["parts"]["assignments"]["W-1"]==("AW01@1" if v==1 else "AW03@1")
assert abs(h['h']-[101.62774904574488,102.89712643352533][v-1])<1e-8
print("BP-ELEMENTS-LINK-OK",v,h["u"],h["h"])
PYELEMENTS
    done
fi
guest /bin/bash /bp/desktop.sh shell || {
    echo BP-GRAT-CHECK
    if test -f "$root/run/probe/log"; then tail -85 "$root/run/probe/log"; fi
    if test -f "$root/run/probe/.local/share/KIONOV/buildingphysics/Fehler.txt"; then
        cat "$root/run/probe/.local/share/KIONOV/buildingphysics/Fehler.txt"
    fi
    exit 1
}
test -s "$root/run/probe/ok"
grep -E 'BP-GRAT|BP-ELEMENTS|BP-FULL|BP-RETURN-SCREEN|BP-TWO-RETURNS-SCREEN|BP-PAIRED-SCREEN|BP-EXPORTS-SCREEN' "$root/run/probe/log"
test -f "$root/run/probe/Ergebnis.kionovbp"
cp "$root/run/probe/Ergebnis.kionovbp" grat.kionovbp
cp "$root/run/probe/Solver64.kionovbp" Solver64.kionovbp
cp "$root/run/probe/JointHAM.kionovbp" JointHAM.kionovbp
cp "$root/run/probe/Full.kionovbp" Full.kionovbp
cp "$root/run/probe/Details.kionovbp" Details.kionovbp
cp "$root/run/probe/Balcony.kionovbp" Balcony.kionovbp
modprobe virtio_console || true
send_picture() {
    local label=$1 file=$2 name port
    test -s "$file"
    for name in /sys/class/virtio-ports/*/name; do
        if [ -f "$name" ] && [ "$(cat "$name")" = "$label" ]; then
            port=/dev/$(basename "$(dirname "$name")")
            test -c "$port"
            cat "$file" > "$port"
            echo "BP-GRAT-IMAGE $label $(sha256sum "$file" | cut -d' ' -f1)"
            return 0
        fi
    done
    return 1
}
send_picture bp.grat "$root/run/probe/Grat.png"
send_picture bp.italiano "$root/run/probe/Italiano.png"
if test -f "$root/bp/return-template.xlsm"; then
    (cd "$root/bp" && sha256sum return-*.xlsm return-*.xlsx)
    for lang in de it; do
        send_picture "bp.kh$lang" "$root/run/probe/Import-$lang.png"
        if test -f "$root/bp/return-companion.json"; then
            send_picture "bp.pair$lang" "$root/run/probe/XLSX-$lang.png"
        fi
        if test -f "$root/bp/return-second.xlsx"; then
            send_picture "bp.exports$lang" "$root/run/probe/Exporte-$lang.png"
            send_picture "bp.raft$lang" "$root/run/probe/Sockel-$lang.png"
        fi
    done
    if test -f "$root/bp/return-raft.kionovbp"; then
        (cd "$root/bp" && sha256sum return-raft.kionovbp)
    fi
    if test -f "$root/bp/return-companion.json"; then
        (cd "$root/bp" && sha256sum return-companion.json)
    fi
fi
echo BP-GRAT-OK
