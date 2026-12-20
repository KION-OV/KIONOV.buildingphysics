"""Offline test runner. Creates its own throw-away Arch base overlay only.
No connection, port forwarding or file sharing with a running Grat machine.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import time
import io
import textwrap
import tarfile
import tomllib
from pathlib import PurePosixPath

PROJECT = Path(__file__).resolve().parents[1]
CACHE = Path.home() / "AppData" / "Local" / "Grat"
QEMU = CACHE / "QEMU"
REFERENCE = CACHE / "VM" / "arch.qcow2"
PIN = "5f4797b16fa8a3eb8a0fcb1bb14ba779e5f229122a23c605715ad43a4d57f361"
sys.path.insert(0,str(PROJECT.parents[1] / "tmp" / "vm" / "pylib"))
sys.dont_write_bytecode=True
import pycdlib

def digest(file):
    with file.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def compact_workspace(out):
    """Mark only the brand new, empty test folder for inherited compression."""
    if os.name!="nt":
        raise RuntimeError("--compact-work requires NTFS on Windows")
    import stat
    parent=PROJECT/"Testlaeufe"
    if out.parent!=parent or out.resolve(strict=True)!=out or not out.is_dir() or any(out.iterdir()):
        raise ValueError("Expected the new empty test directory")
    compact=Path(os.environ["SystemRoot"])/"System32"/"compact.exe"
    sp.run([compact,"/C","/Q",out],check=True,creationflags=sp.CREATE_NO_WINDOW)
    if not out.stat().st_file_attributes & stat.FILE_ATTRIBUTE_COMPRESSED:
        raise RuntimeError("NTFS compression unavailable for this test directory")

HOUSE_CHECKS="""for kind in day year; do
    source=/run/bp/m/wohnen-$kind.kionovbp
    sha256sum "$source"
    result=/var/tmp/wohnen-$kind
    project=$result.kionovbp
    ./kionov "$source" --kh-residential-example --save "$project" --it
    ./kionov "$project" --kh-static "$result" --it
    python3 /run/bp/m/cooling.py "$result" --it --home
    if [ "$kind" = year ]; then
        python3 /run/bp/m/house.py "$project" "$result" --year
        python3 /run/bp/m/methods.py "$result" --study "$project" --energy-only
        remodel=/var/tmp/umbau
        ./kionov "$source" --kh-renovation-example --save "$remodel.kionovbp" --de
        ./kionov "$remodel.kionovbp" --kh-plans "$remodel-plans" --de
        ./kionov "$remodel.kionovbp" --kh-static "$remodel-annual" --de
        python3 /run/bp/m/submission.py "$remodel-plans"
        ./kionov "$remodel.kionovbp" --kh-planning-aid "$remodel-aid" --de
        python3 /run/bp/m/planning_aid.py "$remodel-plans" --sources "$remodel-plans/Quellen.json" --compare "$remodel-aid" --axis-stair
        python3 /run/bp/m/phases.py "$remodel-plans" --renovation "$remodel.kionovbp" "$remodel-annual"
    else
        python3 /run/bp/m/house.py "$project" "$result"
        python3 /run/bp/m/balcony.py --preset /var/tmp/aux-fields.json
        ./kionov "$project" --kh-settings /var/tmp/aux-fields.json --kh-static /var/tmp/aux-results --it
        python3 /run/bp/m/balcony.py --compare "$result" /var/tmp/aux-results
        for pair in samone regions corvara accent low; do
            output=/var/tmp/locations-$pair
            python3 /run/bp/m/locality.py "$pair" --preset "$output.json"
            ./kionov "$project" --kh-settings "$output.json" --kh-static "$output" --it
            python3 /run/bp/m/locality.py "$pair" --result "$output"
        done
    fi
    echo "BP-HOUSE-FINISH $kind OK"
done
"""


NATURE_HOUSE_CHECKS="""for kind in day year; do
    source=/run/bp/m/wohnen-$kind.kionovbp
    for mode in nature r vmc; do
        result=/var/tmp/house-$mode-$kind
        if [ "$mode" = vmc ]; then
            ./kionov "$source" --kh-nature-ventilation /run/bp/m/nature-vmc.xlsm --save "$result.kionovbp" --de
        else
            ./kionov "$source" "--kh-$mode-example" --save "$result.kionovbp" --it
        fi
        if [ "$kind" = year ]; then
            ./kionov "$result.kionovbp" --kh-static "$result" --it
            python3 /run/bp/m/house-nature.py "$result.kionovbp" "$mode" "$source" --result "$result"
            python3 /run/bp/m/methods.py "$result" --study "$result.kionovbp" --energy-only
        else
            python3 /run/bp/m/house-nature.py "$result.kionovbp" "$mode" "$source"
        fi
    done
done
"""


def house_assets(assets,record):
    paths={"day":PROJECT/"Beispiel/Bauteile.kionovbp",
           "year":Path(os.environ["KIONOV_KH_RESIDENTIAL_BASE"])}
    record["houses"]={}
    for kind,path in paths.items():
        raw=path.read_bytes()
        data=json.loads(raw)["data"]
        study=data["project"]
        hours=24 if kind=="day" else 8760
        if not (study.get("sample") and study.get("uid")=="DEMO-HUELLE-6"
                and not data.get("link") and study["site"]["city"]=="Bolzano"
                and len(study["weather"]["hours"])==hours
                and [c["name"] for c in study["cases"]]==["A","B"]
                and all(not c.get("kh_static") and not c.get("per_zone") for c in study["cases"])):
            raise ValueError(f"Only the original synthetic residential {kind} input can be used")
        record["houses"][kind]=hashlib.sha256(raw).hexdigest()
        assets.append(("wohnen-"+kind+".kionovbp",raw))
    assets.append(("house.py",(PROJECT/"tests/check_klimahaus_residential_example.py").read_bytes()))
    assets.append(("house-nature.py",(PROJECT/"tests/check_klimahaus_nature_example.py").read_bytes()))
    assets.append(("balcony.py",(PROJECT/"tests/check_klimahaus_balcony.py").read_bytes()))
    assets.append(("cooling.py",(PROJECT/"tests/check_klimahaus_cooling.py").read_bytes()))
    assets.append(("phases.py",(PROJECT/"tests/check_klimahaus_phases.py").read_bytes()))
    assets.append(("locality.py",(PROJECT/"tests/check_klimahaus_locality.py").read_bytes()))
    return paths


NATURE_CHECKS="""for input in nature-vmc.kionovbp nature-vmc.xlsm nature-de.zip nature-it.zip nature-sources.json; do
    sha256sum "/run/bp/m/$input"
done
export KIONOV_KH_AID_DE=/run/bp/m/nature-de.zip
export KIONOV_KH_AID_IT=/run/bp/m/nature-it.zip
# A stored selection alone is insufficient. Verify the fresh guest does not
# publish paste data before the correct local catalogue is available.
./kionov /run/bp/m/nature-vmc.kionovbp --kh-planning-aid /var/tmp/vmc-unverified --de
for v in V01 V02; do
    test -s "/var/tmp/vmc-unverified/$v/Lueftung.csv"
    for col in A E G; do
        test ! -e "/var/tmp/vmc-unverified/$v/Lueftung-${col}2.tsv"
    done
    echo BP-NATURE-MISSING "$v" OK
done
# Same synthetic point and variant as in the fixture, using the normal
# catalogue selection command. Reopen original for the independent checks.
./kionov /run/bp/m/nature-vmc.kionovbp --kh-vmc A 1 /run/bp/m/nature-vmc.xlsm 1 5 1 --save /var/tmp/vmc-control.kionovbp
for lang in de it; do
    out=/var/tmp/nature-$lang
    ./kionov /run/bp/m/nature-vmc.kionovbp --kh-planning-aid "$out" "--$lang"
    python3 /run/bp/m/planning_aid.py "$out" --complete --kit "/run/bp/m/nature-$lang.zip" --sources /run/bp/m/nature-sources.json --nature
done
"""

def nature_assets(assets,record):
    catalog=(PROJECT/"KlimaHaus-Quellen.json").read_bytes()
    sources={s["id"]:s["files"][0]["sha256"] for s in json.loads(catalog)
             if s["id"] in {"1179","1223","1225"}}
    assets.append(("nature-sources.json",catalog))
    hashes={"nature-sources.json":hashlib.sha256(catalog).hexdigest()}
    paths={"nature-sources.json":PROJECT/"KlimaHaus-Quellen.json"}
    for var,filename,ref in (
            ("KIONOV_KH_AID_DE","nature-de.zip","1223"),
            ("KIONOV_KH_AID_IT","nature-it.zip","1225"),
            ("KIONOV_KH_VMC","nature-vmc.xlsm","1179"),
            ("KIONOV_KH_AID_TRIAL","nature-vmc.kionovbp",None)):
        path=Path(os.environ[var])
        if not path.is_file() or path.stat().st_size>64*1024*1024:
            raise ValueError(f"Bad Nature input for {var}")
        raw=path.read_bytes()
        pin=hashlib.sha256(raw).hexdigest()
        if ref and pin!=sources[ref]:
            raise ValueError(f"Expected registered Nature input for {ref}")
        if not ref:
            data=json.loads(raw)["data"]
            study=data["project"]
            if not (study.get("sample") and study.get("uid")=="DEMO-HUELLE-6"
                    and not data.get("link") and not data.get("records") and not data.get("dossiers")
                    and not data.get("joint_runs") and [c["name"] for c in study["cases"]]==["A","B"]
                    and all(c.get("kh_static") and not c["kh_static"].get("reference")
                            for c in study["cases"])):
                raise ValueError("Expected the synthetic Nature-VMC study from the planning aid test")
        hashes[filename]=pin
        paths[filename]=path
        assets.append((filename,raw))
    record["nature"]=hashes
    return paths


def check_nature(body,hashes,paths):
    for name,pin in hashes.items():
        if digest(paths[name])!=pin or body.count(pin+"  /run/bp/m/"+name)!=1:
            raise RuntimeError("Missing or changed Nature input "+name)
    for variant,area in (("V01","3.253900"),("V02","3.523900")):
        if body.count("BP-NATURE-MISSING "+variant+" OK")!=1:
            raise RuntimeError("Missing check without VMC catalogue")
        for lang in ("De","It"):
            marker=f"BP-NATURE-GUIDE {lang} {variant} {area} 205 320 OK"
            if body.count(marker)!=1:
                raise RuntimeError("Missing or repeated "+marker)


def residential_assets(assets, studies):
    for script,source in (("check_klimahaus_residential","residential"),
                          ("joint-balance","joint_balance"),
                          ("detail-print","detail_print"),
                          ("personal-pictures","wb"),
                          ("check_klimahaus_model_amounts","model_amounts"),
                          ("design-details","design_details")):
        assets.append((script+".py",(PROJECT/f"tests/check_klimahaus_{source}.py").read_bytes()))
    for kind,name,path in studies:
        raw=path.read_bytes()
        data=json.loads(raw)["data"]
        study=data["project"]
        if not (study.get("sample") and study.get("uid")=="DEMO-HUELLE-6"
                and not data.get("link") and len(data["records"])==10
                and [c["name"] for c in study["cases"]]==["A","B"]
                and all(c["kh_static"].get("example") and not c["kh_static"].get("reference")
                        and c["kh_static"]["fields"]["Allg. Daten - dati generali!E13"]
                        =="KIONOV Hof "+name+" "+c["name"] for c in study["cases"])):
            raise ValueError("Expected a synthetic residential fixture for "+kind)
        assets.append((kind+".kionovbp",raw))


# The complete and the small run must perform exactly the same dossier checks.
IMPORT_GROUPS=("home","height","nature","r")
EXTRA_COPIES={"cost":"Kosten", "chp":"KWK Solar", "network":"Netz Solar", "electric":"Strom Solar",
              "direct":"R Solar"}
COPY_GROUPS=(*IMPORT_GROUPS,"excel",*EXTRA_COPIES)
IMPORT_CHECKS="""for kind in home height nature r; do
    test -f "/run/bp/m/$kind-export-A.xlsx" || continue
    for v in A B; do
        original="/run/bp/m/$kind-source-$v.xlsm"
        exported="/run/bp/m/$kind-export-$v.xlsx"
        returned="/run/bp/m/$kind-returned-$v.xlsm"
        sha256sum "$original" "$exported" "$returned"
        result=/var/tmp/transfer-$kind-$v
        language=--de
        if [ "$v" = B ]; then language=--it; fi
        ./kionov --kh-check-roundtrip "$original" "$exported" "$returned" "$result" "$language"
        python3 /run/bp/m/check_klimahaus_import_cells.py "$result" --fixture "$kind" --variant "$v"
        if [ "$v" = B ]; then
            python3 /run/bp/m/check_klimahaus_import_checklist.py "$result" --it
        else
            python3 /run/bp/m/check_klimahaus_import_checklist.py "$result"
        fi
        echo "BP-PLANNING-IMPORT $kind $v OK"
    done
done
"""

WORKBOOK_CHECKS="""for kind in @GROUPS@; do
    for v in A B; do
        language=--de
        if [ "$v" = B ]; then language=--it; fi
        for role in source returned; do
            xlsm="/run/bp/m/$kind-$role-$v.xlsm"
            dest="/var/tmp/workbook-$kind-$role-$v"
            sha256sum "$xlsm"
            ./kionov --kh-recalculate-xlsm "$xlsm" "$dest" "$language"
            python3 /run/bp/m/check_klimahaus_workbook.py "$dest" "$xlsm" --template "$KIONOV_KH_TEMPLATE"
            sha256sum "$xlsm"
            echo "BP-DETACHED $kind $v $role OK"
        done
    done
done
"""

COPY_CHECKS="""for kind in @GROUPS@; do
    for v in A B; do
        if [ "$kind" = electric ] && [ "$v" = B ]; then continue; fi
        original="/run/bp/m/$kind-source-$v.xlsm"
        exported="/run/bp/m/$kind-export-$v.xlsx"
        returned="/run/bp/m/$kind-returned-$v.xlsm"
        copy="/run/bp/m/$kind-copy-$v.xlsm"
        target="/var/tmp/check-copy-$kind-$v"
        language=--de
        if [ "$v" = B ]; then language=--it; fi
        sha256sum "$original" "$exported" "$returned" "$copy"
        source_dir="/var/tmp/check-source-$kind-$v"
        ./kionov --kh-check-import-source "$exported" "$source_dir" "$language"
        python3 - "$kind" "$v" "$exported" "$KIONOV_KH_TEMPLATE" "$source_dir/Importquelle.json" <<'PY'
import hashlib, json, sys
from pathlib import Path
kind, v, exported, template, output = sys.argv[1:]
data = json.loads(Path(output).read_bytes())
excel = kind in ("excel", "direct")
assert data["schema"] == "kionov.klimahaus.import-source/1"
assert data["layout"] == ("excel" if excel else "launcher")
assert data["excel_import"] is excel and data["approved"] is False
assert data["project"].endswith(" " + v)
assert "IMPORTA" in data["guidance"]
assert data["direct"] > 0
for role, path in (("export", exported), ("template", template)):
    assert data[role + "_sha256"] == hashlib.sha256(Path(path).read_bytes()).hexdigest()
if not excel:
    assert data["market_rate"] is data["public_use"] is None
if kind in ("r", "nature"):
    assert data["costs"] == 108 and data["solar_area"] is None
if kind == "direct":
    assert data["costs"] == 109 and data["market_rate"] == .039
    assert data["solar_area"] == 95.3296 and data["public_use"] is (v == "A")
    assert data["decoded"] == (5 if v == "A" else 6)
print("BP-SOURCE", kind, v, data["layout"], "OK")
PY
        second="/run/bp/m/$kind-second-$v.xlsx"
        if [ -f "$second" ]; then
            report="/var/tmp/check-exports-$kind-$v"
            sha256sum "$second"
            ./kionov --kh-compare-exports "$exported" "$second" "$report" "$language"
            python3 - "$report" "$exported" "$second" "$v" "$KIONOV_KH_TEMPLATE" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0, "/run/bp/m")
from check_klimahaus_reexport import verify
report, first, second, v, template = sys.argv[1:]
verify(Path(report), Path(first), Path(second), v, Path(template))
PY
            sha256sum "$second"
        fi
        ./kionov --kh-check-return-copy "$original" "$exported" "$returned" "$copy" "$target" "$language"
        test ! -e "$target/Pruefkopie.xlsm"
        python3 /run/bp/m/check_klimahaus_return_copy.py "$target" "$original" "$exported" "$returned" --copy "$copy" --existing
        sha256sum "$copy"
        echo "BP-EXCEL-COPY $kind $v OK"
        record="/run/bp/m/$kind-measure-$v.json"
        if [ -f "$record" ]; then
            check="/var/tmp/check-record-$kind-$v"
            sha256sum "$record"
            ./kionov --kh-review-excel "$original" "$exported" "$returned" "$record" "$check" "$language"
            python3 /run/bp/m/check_klimahaus_measurements.py "$check" "$original" "$exported" "$returned" --source "$record"
            sha256sum "$record"
            echo "BP-EXCEL-REPLAY $kind $v OK"
        fi
        paired="/run/bp/m/$kind-companion-$v.json"
        if [ -f "$paired" ]; then
            local_result="/var/tmp/check-pair-$kind-$v"
            sha256sum "$paired"
            ./kionov --kh-recalculate-xlsx "$exported" "$paired" "$local_result" "$language"
            test ! -e "$local_result/Begleitdatei.json"
            proof=()
            if [ -f "$record" ]; then proof=(--measurement "$record"); fi
            python3 /run/bp/m/check_klimahaus_companion.py "$local_result" "$original" "$exported" "$KIONOV_KH_TEMPLATE" --companion "$paired" "${proof[@]}"
            for role in returned copy; do
                subject="$returned"
                args=("${proof[@]}")
                if [ "$role" = copy ]; then subject="$copy"; args=(--expect-equal); fi
                verification="/var/tmp/check-imported-$kind-$role-$v"
                ./kionov --kh-check-paired-import "$exported" "$paired" "$subject" "$verification" "$language"
                python3 /run/bp/m/check_klimahaus_paired_import.py "$verification" "$exported" "$paired" "$subject" "$KIONOV_KH_TEMPLATE" "${args[@]}"
                echo "BP-PAIR-CHECK $kind $v $role OK"
            done
            live="/run/bp/m/$kind-live-$v.xlsm"
            if [ -f "$live" ]; then
                sha256sum "$live"
                audit="/var/tmp/check-live-$kind-$v"
                pair="/var/tmp/check-live-pair-$kind-$v"
                ./kionov --kh-check-roundtrip "$original" "$exported" "$live" "$audit" "$language"
                ./kionov --kh-check-paired-import "$exported" "$paired" "$live" "$pair" "$language"
                python3 /run/bp/m/check_klimahaus_paired_import.py "$pair" "$exported" "$paired" "$live" "$KIONOV_KH_TEMPLATE" --expect-equal --reference "$audit/Importvergleich.json"
                python3 - "$v" "$audit/Importvergleich.json" <<'PY'
import json, sys
from pathlib import Path
v, path = sys.argv[1:]
result = json.loads(Path(path).read_bytes())["roundtrip"]
assert result["equal"] == 154
assert not any(result[k] for k in ("changed", "different", "empty", "errors", "export_differences",
                                   "cache_differences", "cache_missing"))
costs = result["costs"]
assert costs["original"] == costs["exported_equal"] == 109
assert costs["original_total"] == costs["imported_total"]
assert round(costs["imported_total"], 2) == (123909.86 if v == "A" else 130599.75)
for role in ("received", "import_cache"):
    total = result["cells"][role]["total"]
    assert total["evaluated"] == 811598 and total["same_errors"] == (64469 if v == "A" else 64255)
    assert not any(total[k] for k in ("changed", "missing_formula", "missing_cache", "additional_formula", "engine_errors"))
PY
                sha256sum "$live"
                echo "BP-LIVE-PROJECT $kind $v 154 109 811598 OK"
                record_open="/run/bp/m/$kind-open-$v.json"
                if [ -f "$record_open" ]; then
                    review="/var/tmp/check-open-$kind-$v"
                    sha256sum "$record_open"
                    ./kionov --kh-review-excel "$original" "$exported" "$live" "$record_open" "$review" "$language"
                    python3 /run/bp/m/check_klimahaus_measurements.py "$review" "$original" "$exported" "$live" --source "$record_open" --opened
                    sha256sum "$record_open"
                    echo "BP-OPEN-REPLAY $kind $v 29752 154 OK"
                fi
            fi
            sha256sum "$paired"
            echo "BP-COMPANION $kind $v OK"
            study="/run/bp/m/$kind-study.kionovbp"
            if [ -f "$study" ]; then
                match_dir="/var/tmp/match-pair-$kind-$v"
                sha256sum "$study"
                ./kionov --kh-match-xlsx "$study" "$exported" "$paired" "$match_dir" "$language"
                if [ -f "/run/bp/m/$kind-change-$v.expected" ]; then
                    proof+=(--expect-change)
                fi
                python3 /run/bp/m/check_klimahaus_study_pair.py "$match_dir" "$study" "$original" "$exported" "$KIONOV_KH_TEMPLATE" "$paired" "${proof[@]}"
                sha256sum "$study"
                echo "BP-STUDY-PAIR $kind $v OK"
            fi
        fi
    done
done
base=/run/bp/m/direct-year.kionovbp
if [ -f "$base" ]; then
    sha256sum "$base"
    ./kionov "$base" --kh-r-example --de --save /var/tmp/r-solar.kionovbp
    ./kionov /var/tmp/r-solar.kionovbp --de --save /var/tmp/r-saved.kionovbp \\
        --kh-reference A /run/bp/m/direct-live-A.xlsm --kh-xlsx A /run/bp/m/direct-second-A.xlsx \\
        --kh-reference B /run/bp/m/direct-live-B.xlsm --kh-xlsx B /run/bp/m/direct-second-B.xlsx
    ./kionov /var/tmp/r-saved.kionovbp --de --kh-dossier /var/tmp/r-dossier
    ./kionov --kh-verify-dossier /var/tmp/r-dossier
    python3 /run/bp/m/direct-methods.py /var/tmp/r-dossier --study /var/tmp/r-saved.kionovbp --r-solar --energy-only
    sha256sum "$base"
    echo BP-R-SOLAR-DOSSIER
    ./kionov "$base" --kh-r-a11-example --it --save /var/tmp/r-a11.kionovbp
    a11=()
    verify=()
    if [ -f /run/bp/m/raft-A.xlsm ]; then
        for v in A B; do
            ref="/run/bp/m/raft-$v.xlsm"
            sha256sum "$ref"
            a11+=(--kh-reference "$v" "$ref")
        done
        verify+=(--excel /run/bp/m/raft-A.xlsm /run/bp/m/raft-B.xlsm)
    fi
    raft=/var/tmp/r-a11.kionovbp
    if [ -f /run/bp/m/raft-A.xlsm ]; then
        ./kionov "$raft" --it "${a11[@]}" --save /var/tmp/r-a11-saved.kionovbp
        raft=/var/tmp/r-a11-saved.kionovbp
    fi
    ./kionov "$raft" --it --kh-dossier /var/tmp/r-a11
    ./kionov --kh-verify-dossier /var/tmp/r-a11
    python3 /run/bp/m/raft.py /var/tmp/r-a11 --study "$raft" --fem "${verify[@]}"
    python3 /run/bp/m/cuts.py /var/tmp/r-a11 --study "$raft" --house
    python3 /run/bp/m/thermal.py /var/tmp/r-a11
    if [ -f /run/bp/m/raft-A.xlsm ]; then
        sha256sum /run/bp/m/raft-A.xlsm /run/bp/m/raft-B.xlsm
    fi
    sha256sum "$base"
    if [ -f /run/bp/m/series-writer ]; then
        mkdir /var/tmp/series-app
        cp ./kionov /var/tmp/series-app/kionov
        cp /run/bp/m/series-writer /var/tmp/series-app/KIONOV-PlanWriter
        chmod 700 /var/tmp/series-app/KIONOV-PlanWriter
        sha256sum /run/bp/m/series-writer
        (cd /var/tmp/series-app && sha256sum KIONOV-PlanWriter | tee KIONOV-PlanWriter.sha256)
        plans=/var/tmp/series-app/kionov
        action=--kh-native-plans
        native=(--native)
    else
        plans=./kionov
        action=--kh-work-plans
        native=()
    fi
    for study in solar raft; do
        source=/var/tmp/r-saved.kionovbp
        folder=/var/tmp/r-plans
        profile=()
        if [ "$study" = raft ]; then
            source="$raft"
            folder=/var/tmp/raft-plans
            profile=(--raft)
        fi
        "$plans" "$source" --de "$action" "$folder"
        "$plans" "$source" --it "$action" "${folder}-it"
        python3 -B /run/bp/m/plan_languages.py "$folder" "${folder}-it" "${native[@]}" "${profile[@]}" \\
            --app "$plans" --study "$source"
    done
    if [ -f /run/bp/m/series-writer ]; then
        sha256sum /run/bp/m/series-writer
    fi
fi
"""


def copy_variants(kind):
    return "A" if kind == "electric" else "AB"


def copy_title(kind, v):
    if kind == "excel":
        return f"KIONOV Haus am Hof {v}"
    return f"KIONOV Hof {EXTRA_COPIES[kind]} {v}"


def copy_inputs(kind, live=False):
    """Only accept local synthetic examples with a known export layout and name."""
    from check_klimahaus_export import values as workbook_values
    from check_klimahaus_roundtrip import values as project_values

    output = {}
    excel = kind in ("excel", "direct")
    prefix = "KIONOV_KH_" if kind == "excel" else f"KIONOV_KH_HEAT_{kind.upper()}_"
    for v in copy_variants(kind):
        project = copy_title(kind, v)
        for role, key, ext in (("source", "SOURCE", "xlsm"), ("export", "TRANSFER" if kind == "excel" else "EXPORT", "xlsx"),
                               ("returned", "RETURNED", "xlsm")):
            if live and kind == "direct" and role == "returned":
                key = "LIVE"
            path = Path(os.environ[f"{prefix}{key}_{v}"])
            if not path.is_file() or path.is_symlink() or path.stat().st_size > 64*1024**2:
                raise ValueError(f"Unknown Excel fixture {kind} {role} {v}")
            payload = path.read_bytes()
            if role == "export":
                n, values, errors = workbook_values(io.BytesIO(payload))
                expected_error = {"Daten!B402": "#VALUE!"} if excel else {"Costi-Benefici!B546": "#N/A"}
                if n != (17 if excel else 16) or values.get("Daten!C2") != project or errors != expected_error:
                    raise ValueError(f"Unexpected transfer {kind} {v}")
                if kind == "direct" and (values.get("Daten!E42") is not (v == "A")
                                         or values.get("Costi-Benefici!B26") != 0.039
                                         or values.get("Solaranlage - Impianti solari!C19") != 95.3296):
                    raise ValueError(f"Unexpected ESPORTA file {v}")
                if kind == "excel" and (values.get("Heizanlagen - Riscaldamento!C98") is not False
                              or "Heizanlagen - Riscaldamento!C99" in values):
                    raise ValueError(f"Unexpected electric input {v}")
                if not excel and values.get("Daten!C53") != (1520 if (kind,v)==("network","B") else 262):
                    raise ValueError(f"Unexpected elevation {kind} {v}")
            else:
                general = "Allg. Daten - dati generali!"
                expected = {general+"E13": project, general+"K4": "1.3.7"}
                if kind == "direct":
                    expected.update({"Objektdaten - dati dell'oggetto!J6": v == "A",
                                     "Solaranlage - Impianti solari!J40": 95.3296,
                                     "Daten-Dati!D22": 0.039})
                if kind == "excel":
                    heat = "Heizanlagen - Riscaldamento!"
                    expected[heat+"L197"] = False if role == "source" else None
                    expected[heat+"J198"] = None if role == "source" else False
                cells, formulas = project_values(io.BytesIO(payload), expected)
                if (formulas or cells.keys() != expected.keys()
                        or any(type(cells[k]) is not type(w) or cells[k] != w for k, w in expected.items())):
                    raise ValueError(f"Unexpected project {kind} {role} {v}")
            output[f"{kind}-{role}-{v}.{ext}"] = payload
    return output


def grat_pair_assets(assets, kind):
    """Reuse the checked Windows reference for both sides of one A/B comparison."""
    if kind not in SERIES_CASES or copy_variants(kind) != "AB":
        raise ValueError("Grat needs two checked imports")
    template = Path(os.environ["KIONOV_KH_TEMPLATE"])
    if not template.is_file() or template.is_symlink() or template.stat().st_size > 64*1024**2:
        raise ValueError("Template")
    payload = template.read_bytes()
    pins = {"return-template.xlsm": hashlib.sha256(payload).hexdigest()}
    assets.append(("return-template.xlsm", payload))
    data = []
    proof = series_assets(data, [kind], pins["return-template.xlsm"])
    files = dict(data)
    for letter, case in zip("AB", series_names([kind]), strict=True):
        for role, ext in (("source", "xlsm"), ("export", "xlsx"), ("returned", "xlsm")):
            key = f"{case}-{role}.{ext}"
            target = f"return-pair-{letter}-{role}.{ext}"
            pins[target] = proof["hashes"][key]
            assets.append((target, files[key]))
    return {"case": f"{kind}-AB", "pins": pins, "pair_marker": pair_marker([kind], proof)}


def grat_return_assets(assets, name):
    """Bind the Grat launch to one or two checked synthetic triplets."""
    kind, variant = name.rsplit("-", 1)
    if variant == "AB":
        return grat_pair_assets(assets, kind)
    if kind not in COPY_GROUPS or variant not in tuple(copy_variants(kind)):
        raise ValueError("Missing synthetic case for Grat")
    sys.path.insert(0,str(PROJECT/"tests"))
    from check_klimahaus_heat_exchange import assets as heating_assets
    files=copy_inputs(kind) if kind=="excel" or kind in EXTRA_COPIES else dict(heating_assets(kind))
    hashes={}
    pins={}
    for role, ext in (("export","xlsx"),("source","xlsm"),("returned","xlsm")):
        key=f"{kind}-{role}-{variant}.{ext}"
        payload=files[key]
        target=f"return-{role}.{ext}"
        hashes[key]=hashlib.sha256(payload).hexdigest()
        pins[target]=hashes[key]
        assets.append((target,payload))
    folder=copy_folder(kind,variant)
    report=folder/"Pruefkopie.json"
    if report.is_symlink() or report.stat().st_size>1024**2:
        raise ValueError("Invalid verification report")
    check=digest(report)
    verification_copy(kind,variant,hashes)
    template=Path(os.environ["KIONOV_KH_TEMPLATE"])
    if template.is_symlink() or template.stat().st_size>64*1024**2:
        raise ValueError("Template")
    payload=template.read_bytes()
    pins["return-template.xlsm"]=hashlib.sha256(payload).hexdigest()
    report=report.read_bytes()
    if hashlib.sha256(report).hexdigest()!=check:
        raise ValueError("Grat proof changed")
    proof=json.loads(report)
    if pins["return-template.xlsm"]!=proof["template_sha256"]:
        raise ValueError("Template mismatch")
    assets.append(("return-template.xlsm",payload))
    counts=(proof["fields_before"],proof["usable_results"]-proof["results_before"],
            proof["results_before"],proof["identical_errors"],proof["empty_results"])
    record=dict(case=name,pins=pins,counts=counts)
    if kind == "direct":
        second = verification_second(variant, hashes)
        if second is not None:
            pins["return-second.xlsx"] = hashlib.sha256(second).hexdigest()
            assets.append(("return-second.xlsx", second))
            project = PROJECT / "Beispiel/Bauteile.kionovbp"
            if project.is_symlink() or not project.is_file() or project.stat().st_size > 2 * 1024**2:
                raise ValueError("Invalid F2 example for Grat")
            contents = project.read_bytes()
            # Match the checked, synthetic base used by the app's examples.
            if hashlib.sha256(contents).hexdigest() != "a8707edd56e37ff827c74fec7cb0256f19bc34d156dbe36ba72b3116cde0c004":
                raise ValueError("Different F2 example for Grat")
            pins["return-raft.kionovbp"] = hashlib.sha256(contents).hexdigest()
            assets.append(("return-raft.kionovbp", contents))
    supplement=verification_companion(kind,variant,hashes)
    if supplement is not None:
        payload=json.loads(supplement)
        pins["return-companion.json"]=hashlib.sha256(supplement).hexdigest()
        assets.append(("return-companion.json",supplement))
        record["paired"]=(len(payload["supplements"]),proof["cells_evaluated"],proof["usable_results"],
                          proof["identical_errors"],proof["empty_results"])
    return record


def check_grat_return(out, record, body):
    test=record["grat_return"]
    for file,pin in test["pins"].items():
        if body.splitlines().count(f"{pin}  {file}")!=2:
            raise RuntimeError(f"Different or missing Grat workbook {file}")
    marker = test.get("pair_marker")
    if marker is None:
        marker="BP-RETURN-SCREEN "+test["pins"]["return-export.xlsx"]+" "+" ".join(map(str,test["counts"]))
    paired="paired" in test
    second = test["pins"].get("return-second.xlsx")
    headers = 2 + 2 * int(paired) + 2 * int(bool(second))
    if (body.splitlines().count(marker)!=2 or body.splitlines().count("BP-GRAT-HEADER buildingphysics")!=headers or
            any(body.splitlines().count("BP-GRAT-RETURN "+lang)!=1 for lang in ("de","it"))):
        raise RuntimeError("Missing rendered file comparisons in Grat")
    for lang in ("de","it"):
        img=out/f"Import-{lang}.png"
        if not img.is_file() or img.stat().st_size<25000 or img.read_bytes()[:8]!=b"\x89PNG\r\n\x1a\n":
            raise RuntimeError("Missing or incomplete Grat return screen")
        test[lang]=digest(img)
        if f"BP-GRAT-IMAGE bp.kh{lang} {test[lang]}" not in body.splitlines():
            raise RuntimeError("Grat PNG mismatch")
    if test["de"]==test["it"]:
        raise RuntimeError("Identical return screens")
    if paired:
        extra=test["pins"]["return-companion.json"]
        marker="BP-PAIRED-SCREEN "+test["pins"]["return-export.xlsx"]+" "+extra+" "+" ".join(map(str,test["paired"]))
        if body.splitlines().count(marker)!=2:
            raise RuntimeError("Missing or incomplete paired calculation in Grat")
        for lang in ("de","it"):
            img=out/f"XLSX-{lang}.png"
            if not img.is_file() or img.stat().st_size<25000 or img.read_bytes()[:8]!=b"\x89PNG\r\n\x1a\n":
                raise RuntimeError("Missing Grat XLSX image")
            pin=digest(img)
            if (body.splitlines().count("BP-GRAT-XLSX "+lang)!=1
                    or body.splitlines().count(f"BP-GRAT-IMAGE bp.pair{lang} {pin}")!=1):
                raise RuntimeError("Grat XLSX image mismatch")
            test["xlsx_"+lang]=pin
        if len({test[k] for k in ("de","it","xlsx_de","xlsx_it")})!=4:
            raise RuntimeError("Identical desktop views")
    if second:
        equal = 30489 if test["case"].endswith("-A") else 30722
        first = test["pins"]["return-export.xlsx"]
        marker = f"BP-EXPORTS-SCREEN {first} {second} {equal} 2 0"
        if body.splitlines().count(marker) != 2:
            raise RuntimeError("Missing or incomplete second export comparison in Grat")
        for lang in ("de", "it"):
            img = out / f"Exporte-{lang}.png"
            if not img.is_file() or img.stat().st_size < 25000 or img.read_bytes()[:8] != b"\x89PNG\r\n\x1a\n":
                raise RuntimeError("Missing export comparison image")
            pin = digest(img)
            if (body.splitlines().count("BP-GRAT-EXPORTS " + lang) != 1
                    or body.splitlines().count(f"BP-GRAT-IMAGE bp.exports{lang} {pin}") != 1
                    or pin in test.values()):
                raise RuntimeError("Grat export comparison image mismatch")
            test["exports_" + lang] = pin
            img = out / f"Sockel-{lang}.png"
            if not img.is_file() or img.stat().st_size < 25000 or img.read_bytes()[:8] != b"\x89PNG\r\n\x1a\n":
                raise RuntimeError("Missing Grat F2 annual comparison")
            pin = digest(img)
            if (body.splitlines().count(f"BP-GRAT-RAFT {lang}") != 1
                    or body.splitlines().count(f"BP-GRAT-IMAGE bp.raft{lang} {pin}") != 1
                    or pin in test.values()):
                raise RuntimeError("Grat F2 window mismatch")
            test["raft_" + lang] = pin


def return_screen(kind, variant, pair=False):
    """Use the same isolated X11 probe as the full-year guest test."""
    if kind not in COPY_GROUPS or variant not in tuple(copy_variants(kind)):
        raise ValueError("Missing synthetic case for the return window")
    prefix = "BP_RETURN_PAIR=1 " if pair else ""
    case = SERIES_CASES[kind] if pair else kind
    return f"""BP_TEST_GUEST=isolated-arch {prefix}BP_RETURN_VIEW={case}-{variant} python3 /run/bp/m/display-test.py
modprobe virtio_console || true
for name in /sys/class/virtio-ports/*/name; do
    if [ -f "$name" ] && [ "$(cat "$name")" = 'bp.proof' ]; then
        port=/dev/$(basename "$(dirname "$name")")
        if [ -c "$port" ]; then cat linux-window.png > "$port"; echo BP-PORT; fi
    fi
done
if [ -f "/run/bp/m/{kind}-second-{variant}.xlsx" ]; then
    BP_TEST_GUEST=isolated-arch BP_RETURN_VIEW={kind}-{variant} BP_RETURN_EXPORTS=1 python3 /run/bp/m/display-test.py
    for name in /sys/class/virtio-ports/*/name; do
        if [ -f "$name" ] && [ "$(cat "$name")" = 'bp.exports' ]; then
            port=/dev/$(basename "$(dirname "$name")")
            if [ -c "$port" ]; then cat linux-exports.png > "$port"; echo BP-PORT-EXPORTS; fi
        fi
    done
fi
if [ -f /run/bp/m/direct-year.kionovbp ]; then
    BP_TEST_GUEST=isolated-arch BP_RAFT_VIEW=1 python3 /run/bp/m/display-test.py
    for name in /sys/class/virtio-ports/*/name; do
        if [ -f "$name" ] && [ "$(cat "$name")" = 'bp.raft' ]; then
            port=/dev/$(basename "$(dirname "$name")")
            if [ -c "$port" ]; then cat linux-raft.png > "$port"; echo BP-PORT-RAFT; fi
        fi
    done
fi
"""


def copy_folder(kind, v):
    key = "EXCEL" if kind == "excel" else f"HEAT_{kind.upper()}"
    return Path(os.environ[f"KIONOV_KH_{key}_COPY_{v}"])


def verification_record(kind, v, hashes, opened=False):
    """Send only a checked measurement of this synthetic A/B pair to Arch."""
    key = "EXCEL" if kind == "excel" else f"HEAT_{kind.upper()}"
    mode = "OBSERVED" if opened else "MEASUREMENT"
    schema = "excel-open-comparison" if opened else "excel-comparison"
    role = "live" if opened else "returned"
    value = os.environ.get(f"KIONOV_KH_{key}_{mode}_{v}")
    if value is None:
        return None
    if opened and (kind != "direct" or f"{kind}-live-{v}.xlsm" not in hashes):
        raise ValueError(f"Missing saved project for observation {v}")
    folder = Path(value)
    record, report = folder/"Messwerte.json", folder/"Excelvergleich.json"
    if (folder.is_symlink() or any(not p.is_file() or p.is_symlink() for p in (record, report))
            or record.stat().st_size>24*1024**2 or report.stat().st_size>48*1024**2):
        raise ValueError(f"Unknown record {kind} {v}")
    evidence = json.loads(report.read_bytes())
    payload = record.read_bytes()
    pins = dict(original_sha256=hashes[f"{kind}-source-{v}.xlsm"],
                export_sha256=hashes[f"{kind}-export-{v}.xlsx"],
                import_sha256=hashes[f"{kind}-{role}-{v}.xlsm"],
                record_sha256=hashlib.sha256(payload).hexdigest(),
                template_sha256=digest(Path(os.environ["KIONOV_KH_TEMPLATE"])))
    if opened:
        data = json.loads(payload)
        if (evidence["project"] != copy_title("direct", v) or evidence["layout"] != "excel"
                or data["schema"] != "kionov.klimahaus.excel-open-readings/1"
                or data["window"] != evidence["window"] or data["window"]["checked_inputs"] != 29752
                or data["original"]["sha256"] != pins["original_sha256"]
                or data["imported"]["sha256"] != pins["import_sha256"]
                or evidence["inputs"] != 0 or evidence["equal"] != 154):
            raise ValueError(f"Different open Excel comparison {v}")
    if (evidence["schema"] != "kionov.klimahaus." + schema + "/1" or not evidence["live"]
            or evidence["version"]!="1.3.7" or evidence["results"]!=154
            or evidence["saved_mismatches"] or evidence["calculation_mismatches"]
            or any(evidence[k]!=v for k,v in pins.items())):
        raise ValueError(f"Unverified Excel record {kind} {v}")
    return payload


def verification_companion(kind, v, hashes):
    """Only share a verified input supplement for the selected synthetic export."""
    key = "EXCEL" if kind == "excel" else f"HEAT_{kind.upper()}"
    value = os.environ.get(f"KIONOV_KH_{key}_COMPANION_{v}")
    if not value:
        return None
    folder = Path(value)
    record, report = folder/"Begleitdatei.json", folder/"Nachrechnung.json"
    if (folder.is_symlink() or any(not p.is_file() or p.is_symlink() for p in (record, report))
            or record.stat().st_size>16*1024**2 or report.stat().st_size>48*1024**2):
        raise ValueError(f"Unknown companion {kind} {v}")
    evidence = json.loads(report.read_bytes())
    payload = record.read_bytes()
    data = json.loads(payload)
    pins = dict(original_sha256=hashes[f"{kind}-source-{v}.xlsm"],
                export_sha256=hashes[f"{kind}-export-{v}.xlsx"],
                template_sha256=digest(Path(os.environ["KIONOV_KH_TEMPLATE"])))
    if (evidence["schema"]!="kionov.klimahaus.paired-export/1"
            or data["schema"]!="kionov.klimahaus.companion/1"
            or evidence["companion_sha256"]!=hashlib.sha256(payload).hexdigest()
            or evidence["original_checked"] is not True or evidence["approved"] is not False
            or evidence["version"]!="1.3.7" or len(evidence["readings"])!=154
            or any(evidence[k]!=pin or data[k]!=pin for k,pin in pins.items())):
        raise ValueError(f"Unverified companion {kind} {v}")
    return payload


def verification_study(kind, assets, hashes):
    """Use only the explicitly pinned demo study matching each selected companion."""
    key = "EXCEL" if kind == "excel" else f"HEAT_{kind.upper()}"
    var = f"KIONOV_KH_{key}_PAIR_STUDY"
    path, pin = os.environ.get(var), os.environ.get(var+"_SHA256")
    different = os.environ.get(var+"_DIFFERENT","")
    if different not in ("","A","B","AB") or set(different)-set(copy_variants(kind)):
        raise ValueError(f"Unknown control variant {kind}")
    if not path and not pin and not different:
        return
    if not path or not pin:
        raise ValueError(f"Missing study or SHA-256 for {kind}")
    source = Path(path)
    if (source.suffix.lower()!=".kionovbp" or not source.is_file() or source.is_symlink()
            or source.stat().st_size>64*1024**2):
        raise ValueError(f"Unknown study {kind}")
    payload = source.read_bytes()
    if hashlib.sha256(payload).hexdigest()!=pin.lower():
        raise ValueError(f"Study changed for {kind}")
    data = json.loads(payload)["data"]
    project = data["project"]
    if data.get("link") or project.get("sample") is not True:
        raise ValueError(f"Only unlinked synthetic studies are supported for {kind}")
    from check_klimahaus_study_pair import title
    for v in copy_variants(kind):
        companion = dict(assets).get(f"{kind}-companion-{v}.json")
        if not companion:
            raise ValueError(f"Missing study supplement {kind} {v}")
        expected = json.loads(companion)["project"]
        if [c["name"] for c in project["cases"] if title(project,c)==expected]!=[v]:
            raise ValueError(f"Ambiguous or missing study variant {kind} {v}")
        if v in different:
            name = f"{kind}-change-{v}.expected"
            marker = (expected+"\n").encode("utf-8")
            hashes[name]=hashlib.sha256(marker).hexdigest()
            assets.append((name,marker))
    name = f"{kind}-study.kionovbp"
    hashes[name]=pin.lower()
    assets.append((name,payload))


def verification_copy(kind, v, hashes):
    """Only take the saved XLSM of a successful run on this synthetic triplet."""
    folder = copy_folder(kind, v)
    report = folder/"Pruefkopie.json"
    copy = (Path(os.environ[f"KIONOV_KH_HEAT_DIRECT_CHECKED_{v}"])
            if kind == "direct" else folder/"Pruefkopie.xlsm")
    if (folder.is_symlink() or any(not p.is_file() or p.is_symlink() for p in (copy,report))
            or copy.stat().st_size>64*1024**2 or report.stat().st_size>1024**2):
        raise ValueError(f"Unknown verification files {kind} {v}")
    proof = json.loads(report.read_bytes())
    payload = copy.read_bytes()
    pins = dict(original_sha256=hashes[f"{kind}-source-{v}.xlsm"],
                export_sha256=hashes[f"{kind}-export-{v}.xlsx"],
                import_sha256=hashes[f"{kind}-returned-{v}.xlsm"],
                copy_sha256=hashlib.sha256(payload).hexdigest(),
                template_sha256=digest(Path(os.environ["KIONOV_KH_TEMPLATE"])))
    if kind == "direct":
        # External verification copy from the interactive Excel session.
        # Keep this separate from files saved and reopened by the hidden bridge.
        before = (7,19) if v == "A" else (8,22)
        if (proof["excel_build"] is not None or "reopened" in proof or copy.parent.is_symlink()
                or proof["results_before"] or proof["usable_results"] != 154
                or proof["cells_evaluated"] != 811598 or proof["export_differences"]
                or (proof["fields_before"], proof["cells_before"]) != before):
            raise ValueError(f"Unexpected IMPORTA verification {v}")
    if (proof["schema"]!="kionov.klimahaus.return-copy/1" or proof["version"]!="1.3.7"
            or proof["approved"] is not False or proof["registered"] is not False
            or (kind != "direct" and not proof["excel_build"]) or len(set(pins.values()))!=len(pins)
            or proof.get("layout", "launcher") != ("excel" if kind in ("excel", "direct") else "launcher")
            or ((kind == "excel" or kind in EXTRA_COPIES) and proof["project"] != copy_title(kind, v))
            or proof["signature_verified"] is not False
            or any(proof[key]!=sha for key,sha in pins.items())
            or any(proof[k+"_after"]!=0 for k in ("results","fields","cells"))):
        raise ValueError(f"Unverified Excel file {kind} {v}")
    return payload


def raft_drafts(assets, hashes):
    """Only add a complete pair of pinned, synthetic F2 drafts to the local read-only disk."""
    from check_klimahaus_roundtrip import values
    prefix = "KIONOV_KH_R_A11_"
    keys = [prefix + role + v for role in ("", "SHA256_") for v in "AB"]
    if not any(k in os.environ for k in keys):
        return
    if not all(os.environ.get(k) for k in keys):
        raise ValueError("Both F2 drafts and hashes are required")
    pair = {}
    ground = "calc boden-terr(det)!"
    for v in "AB":
        path = Path(os.environ[prefix + v])
        if (path.is_symlink() or path.parent.is_symlink() or not path.is_file()
                or path.suffix.lower() != ".xlsm" or path.stat().st_size > 64*1024**2):
            raise ValueError("Expected a local F2 draft")
        payload = path.read_bytes()
        pin = hashlib.sha256(payload).hexdigest()
        if pin != os.environ[prefix + "SHA256_" + v].lower() or pin in hashes.values():
            raise ValueError("F2 draft hash mismatch")
        expected = {"Allg. Daten - dati generali!E13": f"KIONOV Hof R A11 {v}",
                    ground+"B14": "BP BP01@1", ground+"K14": 1., ground+"L14": 38.9,
                    "Daten-Dati!D22": .039}
        if v == "B":
            expected.update({ground+"E14": 2., ground+"F14": .08, ground+"G14": .8})
        got, formulas = values(io.BytesIO(payload), expected)
        if formulas or got != expected or any(type(got[k]) is not type(w) for k, w in expected.items()):
            raise ValueError(f"Unknown F2 draft {v}")
        pair[f"raft-{v}.xlsm"] = (payload, pin)
    for name, (payload, pin) in pair.items():
        assets.append((name, payload))
        hashes[name] = pin


def direct_year(assets, hashes):
    """Build the four-person R study from the unchanged public model and its local weather year."""
    key = "KIONOV_KH_HEAT_DIRECT_YEAR"
    if key not in os.environ and key + "_SHA256" not in os.environ:
        return
    if not all(f"direct-{k}-{v}.{ext}" in hashes for v in "AB"
               for k, ext in (("live", "xlsm"), ("second", "xlsx"))):
        raise ValueError("Both saved projects and second exports are required for the year")
    path = Path(os.environ[key])
    if (path.is_symlink() or path.parent.is_symlink() or not path.is_file()
            or path.suffix != ".kionovbp" or path.stat().st_size > 64*1024**2):
        raise ValueError("Expected a synthetic year")
    data = path.read_bytes()
    pin = hashlib.sha256(data).hexdigest()
    if os.environ.get(key + "_SHA256", "").lower() != pin:
        raise ValueError("Unexpected year hash")
    year = json.loads(data)["data"]
    project = year["project"]
    expected = json.loads((PROJECT / "Beispiel/Bauteile.kionovbp").read_bytes())["data"]["project"]
    if (year.get("link") or year.get("dossiers") or year.get("joint_runs")
            or len(project["weather"]["hours"]) != 8760
            or project != dict(expected, weather=project["weather"], weather_site=project["weather_site"])):
        raise ValueError("Only the synthetic component example for Bolzano is allowed")
    hashes["direct-year.kionovbp"] = pin
    assets.append(("direct-year.kionovbp", data))
    assets.append(("direct-methods.py", (PROJECT / "tests/check_klimahaus_methods.py").read_bytes()))
    assets.append(("check_klimahaus_plan_set.py", (PROJECT / "tests/check_klimahaus_plan_set.py").read_bytes()))
    assets.append(("plan_languages.py", (PROJECT / "tests/check_klimahaus_plan_languages.py").read_bytes()))
    assets.append(("raft.py", (PROJECT / "tests/check_klimahaus_r_a11.py").read_bytes()))
    assets.append(("cuts.py", (PROJECT / "tests/check_klimahaus_fem_sections.py").read_bytes()))
    assets.append(("thermal.py", (PROJECT / "tests/check_klimahaus_fem.py").read_bytes()))
    raft_drafts(assets, hashes)
    writer_pin = os.environ.get("KIONOV_KH_PLAN_WRITER_SHA256")
    if writer_pin is not None:
        tool = PROJECT / "Linux/KIONOV-PlanWriter"
        side = tool.with_suffix(".sha256")
        if (tool.is_symlink() or side.is_symlink() or not tool.is_file() or not side.is_file()
                or side.read_text("ascii").split() != [writer_pin.lower(), tool.name]):
            raise ValueError("Check Linux/KIONOV-PlanWriter.sha256")
        raw = tool.read_bytes()
        if hashlib.sha256(raw).hexdigest() != writer_pin.lower():
            raise ValueError("PlanWriter hash mismatch")
        hashes["series-writer"] = writer_pin.lower()
        assets.append(("series-writer", raw))


def verification_second(v, hashes):
    """Allow only the pinned second ESPORTA file of each synthetic R variant."""
    prefix = "KIONOV_KH_HEAT_DIRECT_SECOND_"
    required = [prefix + role + i for role in ("", "SHA256_") for i in "AB"]
    if not any(k in os.environ for k in required):
        return None
    if not all(os.environ.get(k) for k in required):
        raise ValueError("Both second exports and hashes are required")
    path = Path(os.environ[prefix + v])
    if (path.is_symlink() or path.parent.is_symlink() or not path.is_file()
            or path.suffix.lower() != ".xlsx" or path.stat().st_size > 8*1024**2):
        raise ValueError("Unexpected second export")
    payload = path.read_bytes()
    pin = hashlib.sha256(payload).hexdigest()
    if (pin != os.environ[prefix + "SHA256_" + v].lower() or pin in hashes.values()
            or f"direct-export-{v}.xlsx" not in hashes):
        raise ValueError("Second export hash mismatch")
    sys.path.insert(0, str(PROJECT / "tests"))
    from check_klimahaus_reexport import typed
    cells = typed(io.BytesIO(payload))
    if (cells.get("Daten!C2") != ("str", copy_title("direct", v))
            or cells.get("Costi-Benefici!B26") != ("n", 0.039)
            or len(cells) != (30491 if v == "A" else 30724)):
        raise ValueError(f"Unknown second export {v}")
    return payload


def verification_live(v, hashes):
    """Pin each actual signed-project test file to its local Windows comparison."""
    prefix = "KIONOV_KH_HEAT_DIRECT_LIVE_"
    if not any(prefix + item + variant in os.environ for item in ("", "REPORT_") for variant in "AB"):
        return None
    if not all(os.environ.get(prefix + item + variant) for item in ("", "REPORT_") for variant in "AB"):
        raise ValueError("Both saved projects and comparisons are required")
    project = Path(os.environ[prefix + v])
    report = Path(os.environ[prefix + "REPORT_" + v])
    if (any(p.is_symlink() or p.parent.is_symlink() or not p.is_file() for p in (project, report))
            or project.suffix.lower() != ".xlsm" or project.stat().st_size > 64*1024**2
            or report.name != "Importvergleich.json" or report.stat().st_size > 8*1024**2):
        raise ValueError(f"Unknown saved project {v}")
    data = json.loads(report.read_bytes())
    payload = project.read_bytes()
    pin = hashlib.sha256(payload).hexdigest()
    result = data["roundtrip"]
    if (f"direct-companion-{v}.json" not in hashes or pin in hashes.values()
            or data["schema"] != "kionov.klimahaus.import/1" or data["layout"] != "excel"
            or data["project"] != copy_title("direct", v) or data["import_sha256"] != pin
            or data["template_sha256"] != digest(Path(os.environ["KIONOV_KH_TEMPLATE"]))
            or data["export_sha256"] != hashes[f"direct-export-{v}.xlsx"]
            or result["original_sha256"] != hashes[f"direct-source-{v}.xlsm"]
            or result["costs"]["exported_equal"] != 109 or result["equal"] != 154
            or any(result[k] for k in ("changed", "different", "empty", "errors", "export_differences",
                                       "cache_differences", "cache_missing"))
            or any(result["cells"][role]["total"]["changed"] for role in ("received", "import_cache"))):
        raise ValueError(f"Unverified saved project {v}")
    return payload


# Names below correspond to the private Windows --kh-check-roundtrip reports.
SERIES_CASES = {"direct": "ESPORTA", "excel": "Excel", "r": "R", "home": "HOME",
                "height": "HEIGHT", "nature": "NATURE", "cost": "Kosten", "chp": "KWK",
                "network": "Netz", "electric": "Strom"}
SERIES_CHECKS = """echo BP-IMPORT-SERIES
for case_id in @CASES@; do
    original="/run/bp/m/$case_id-source.xlsm"
    exported="/run/bp/m/$case_id-export.xlsx"
    returned="/run/bp/m/$case_id-returned.xlsm"
    ref="/run/bp/m/$case_id-reference.json"
    dest="/var/tmp/series-$case_id"
    language=--de
    case "$case_id" in *-B) language=--it;; esac
    sha256sum "$original" "$exported" "$returned" "$ref"
    if [ -n "$pair_dir" ]; then
        dest="$pair_dir/${case_id##*-}"
    else
        ./kionov --kh-check-roundtrip "$original" "$exported" "$returned" "$dest" "$language"
    fi
    python3 /run/bp/m/check_klimahaus_import_cells.py "$dest"
    python3 /run/bp/m/check_klimahaus_import_series.py "$case_id" "$ref" "$dest"
    sha256sum "$original" "$exported" "$returned" "$ref"
done
"""


def pair_marker(kinds, proof):
    imports = [proof["hashes"][f"{case}-returned.xlsm"] for case in series_names(kinds)]
    return " ".join(["BP-TWO-RETURNS-SCREEN", *imports, *proof["changes"]])


def series_commands(kinds, pair=False):
    cases = series_names(kinds)
    checks = SERIES_CHECKS.replace("@CASES@", " ".join(cases))
    if not pair:
        return "pair_dir=''\n" + checks
    if len(cases) != 2 or len(kinds) != 1 or tuple(copy_variants(kinds[0])) != ("A", "B"):
        raise ValueError("The pair probe requires a single A/B series")
    files = " ".join(f"/run/bp/m/{case}-{role}.{ext}" for case in cases
                     for role, ext in (("source", "xlsm"), ("export", "xlsx"), ("returned", "xlsm")))
    return f"""pair_dir=/var/tmp/return-pair
./kionov --kh-check-roundtrip-pair {files} "$pair_dir" --it
python3 /run/bp/m/check_klimahaus_return_pair.py "$pair_dir" --sources {files}
""" + checks + return_screen(kinds[0], "A", pair=True)


def series_names(kinds):
    return [f"{SERIES_CASES[k]}-{v}" for k in kinds for v in copy_variants(k)]


def series_assets(assets, kinds, template):
    """Include only validated synthetic workbooks and a compact result reference."""
    sys.path.insert(0, str(PROJECT / "tests"))
    from check_klimahaus_heat_exchange import assets as heating_assets
    from check_klimahaus_import_series import marker, reference

    reports = Path(os.environ["KIONOV_KH_SERIES_REPORTS"])
    if not reports.is_dir() or reports.is_symlink():
        raise ValueError("Missing or linked Windows report directory")
    for suffix in ("cells", "import_cells", "import_series"):
        script = f"check_klimahaus_{suffix}.py"
        assets.append((script, (PROJECT / "tests" / script).read_bytes()))
    hashes, expected, changes = {}, [], []
    for kind in kinds:
        files = (dict(heating_assets(kind)) if kind in IMPORT_GROUPS
                 else copy_inputs(kind, live=kind == "direct"))
        for v in copy_variants(kind):
            case = f"{SERIES_CASES[kind]}-{v}"
            report = reports / case / "Importvergleich.json"
            if (not report.is_file() or report.is_symlink() or report.parent.is_symlink()
                    or report.stat().st_size > 8 * 1024**2):
                raise ValueError(f"Unknown Windows report for {case}")
            data = json.loads(report.read_bytes())
            pins = []
            for role, ext in (("source", "xlsm"), ("export", "xlsx"), ("returned", "xlsm")):
                payload = files[f"{kind}-{role}-{v}.{ext}"]
                name = f"{case}-{role}.{ext}"
                assets.append((name, payload))
                hashes[name] = hashlib.sha256(payload).hexdigest()
                pins.append(hashes[name])
            ref = reference(data, pins + [template], direct=kind == "direct")
            name = f"{case}-reference.json"
            payload = json.dumps(ref, allow_nan=False).encode("ascii")
            assets.append((name, payload))
            hashes[name] = hashlib.sha256(payload).hexdigest()
            expected.append(marker(case, ref))
            changes.append(str(data["roundtrip"]["different"]))
    return {"hashes": hashes, "expected": expected, "changes": changes}


def check_series(body, record):
    lines = body.splitlines()
    markers = [line for line in lines if line.startswith("BP-SERIES ")]
    if (lines.count("BP-IMPORT-SERIES") != 1 or markers != record["expected"]
            or not markers or "BP-PLANNING planning OK" in lines
            or sum(line.startswith("BP-IMPORT-CELLS ") for line in lines) != len(markers)):
        raise RuntimeError("Missing or changed cross-platform import check")
    for name, pin in record["hashes"].items():
        if lines.count(f"{pin}  /run/bp/m/{name}") != 2:
            raise RuntimeError(f"Missing or changed input {name}")


def import_assets(assets, kinds, workbooks=(), copies=()):
    """Reuse the synthetic-study and source checks from the full guest suite."""
    if not kinds and not workbooks and not copies:
        return {}
    sys.path.insert(0,str(PROJECT/"tests"))
    from check_klimahaus_heat_exchange import assets as heating_assets
    scripts=["cells"]
    if workbooks or copies:
        scripts.append("saved_cells")
    if workbooks:
        scripts.append("workbook")
    if copies:
        scripts.extend(("return_copy","measurements","companion","study_pair","export_inventory","paired_import"))
        if "direct" in copies:
            scripts.append("reexport")
    if kinds:
        scripts.extend(("import_cells","import_checklist"))
    for script in scripts:
        filename=f"check_klimahaus_{script}.py"
        assets.append((filename,(PROJECT/"tests"/filename).read_bytes()))
    hashes={}
    for kind in dict.fromkeys([*kinds,*workbooks,*copies]):
        source=copy_inputs(kind) if kind=="excel" or kind in EXTRA_COPIES else dict(heating_assets(kind))
        for v in copy_variants(kind):
            for role, ext in (("export","xlsx"),("source","xlsm"),("returned","xlsm")):
                if role=="export" and kind not in kinds and kind not in copies:
                    continue
                name=f"{kind}-{role}-{v}.{ext}"
                payload=source[name]
                assets.append((name,payload))
                hashes[name]=hashlib.sha256(payload).hexdigest()
            if kind in copies:
                name=f"{kind}-copy-{v}.xlsm"
                payload=verification_copy(kind,v,hashes)
                hashes[name]=hashlib.sha256(payload).hexdigest()
                assets.append((name,payload))
                measurement=verification_record(kind,v,hashes)
                if measurement is not None:
                    name=f"{kind}-measure-{v}.json"
                    hashes[name]=hashlib.sha256(measurement).hexdigest()
                    assets.append((name,measurement))
                companion=verification_companion(kind,v,hashes)
                if companion is not None:
                    name=f"{kind}-companion-{v}.json"
                    hashes[name]=hashlib.sha256(companion).hexdigest()
                    assets.append((name,companion))
                if kind == "direct":
                    extra = verification_second(v, hashes)
                    if extra is not None:
                        name = f"direct-second-{v}.xlsx"
                        hashes[name] = hashlib.sha256(extra).hexdigest()
                        assets.append((name, extra))
                    live = verification_live(v, hashes)
                    if live is not None:
                        name = f"direct-live-{v}.xlsm"
                        hashes[name] = hashlib.sha256(live).hexdigest()
                        assets.append((name, live))
                    observed = verification_record(kind, v, hashes, opened=True)
                    if observed is not None:
                        name = f"direct-open-{v}.json"
                        hashes[name] = hashlib.sha256(observed).hexdigest()
                        assets.append((name, observed))
        if kind in copies:
            verification_study(kind,assets,hashes)
            if kind == "direct":
                direct_year(assets, hashes)
    return hashes

def check_plan_exports(body, year, writer):
    """Require both languages, four returnable floors per set and the paired DXF comparison."""
    form = "KPLAN" if writer else "JSON"
    expected = []
    if year:
        heights = (("V01", "008", 329), ("V01", "014", 380), ("V02", "009", 326), ("V02", "015", 380))
        for size, de, it, geometry, labels in ((185, 50019, 49428, 35755, 3058),
                                               (189, 51025, 50434, 36905, 3177)):
            for items in (de, it):
                expected.append(f"BP-WORK-DIRECTORY 8 {size} LINKS OK")
                expected.append(f"BP-WORK-PLANS {form} {size} {items} 4 0 OK")
                for v, code, count in heights:
                    expected.append(f"BP-WORK-HEIGHT {v} KH-09-{code} {count} 2 OK")
                expected.append("BP-WORK-PREVIEWS 4 OK")
            expected.append(f"BP-PLAN-LANGUAGES {size} {geometry} {labels} 125 41 OK")
    tags = ("BP-WORK-DIRECTORY ", "BP-WORK-PLANS ", "BP-WORK-PREVIEWS ", "BP-PLAN-LANGUAGES ", "BP-WORK-HEIGHT ")
    found = [line for line in body.splitlines() if line.startswith(tags)]
    if sorted(found) != sorted(expected):
        raise RuntimeError("Incomplete DE/IT plan set, split-height drawing, floor preview or DXF comparison")


def check_imports(body, hashes, kinds, workbooks=(), copies=()):
    if body.count("BP-COPY ")!=sum(len(copy_variants(k)) for k in copies):
        raise RuntimeError("Missing or repeated verification copy checks")
    for kind in copies:
        for v in copy_variants(kind):
            name=f"{kind}-copy-{v}.xlsm"
            layout="excel" if kind in ("excel","direct") else "launcher"
            if body.splitlines().count(f"BP-SOURCE {kind} {v} {layout} OK")!=1:
                raise RuntimeError(f"Incomplete source check {kind} {v}")
            if (body.count(f"BP-EXCEL-COPY {kind} {v} OK")!=1 or
                    body.count(f"{hashes[name]}  /run/bp/m/{name}")!=2):
                raise RuntimeError(f"Incomplete verification of {name}")
            rec=f"{kind}-measure-{v}.json"
            if rec in hashes and (body.count(f"BP-EXCEL-REPLAY {kind} {v} OK")!=1 or
                                  body.count(f"{hashes[rec]}  /run/bp/m/{rec}")!=2):
                raise RuntimeError(f"Incomplete measurement replay {kind} {v}")
            paired=f"{kind}-companion-{v}.json"
            if paired in hashes and (body.count(f"BP-COMPANION {kind} {v} OK")!=1 or
                                     body.count(f"{hashes[paired]}  /run/bp/m/{paired}")!=2):
                raise RuntimeError(f"Incomplete local calculation {kind} {v}")
            if paired in hashes and any(body.count(f"BP-PAIR-CHECK {kind} {v} {role} OK")!=1
                                        for role in ("returned","copy")):
                raise RuntimeError(f"Incomplete paired import check {kind} {v}")
            live = f"{kind}-live-{v}.xlsm"
            if live in hashes and (body.splitlines().count(f"BP-LIVE-PROJECT {kind} {v} 154 109 811598 OK") != 1
                                   or body.count(f"{hashes[live]}  /run/bp/m/{live}") != 2):
                raise RuntimeError(f"Incomplete saved project check {kind} {v}")
            second = f"{kind}-second-{v}.xlsx"
            if second in hashes:
                total = 30491 if v == "A" else 30724
                marker = f"BP-EXCEL-EXPORTS {v} {total} {total-2} 2 OK"
                if (body.splitlines().count(marker) != 1
                        or body.count(f"{hashes[second]}  /run/bp/m/{second}") != 2):
                    raise RuntimeError(f"Incomplete second export check {kind} {v}")
            observed = f"{kind}-open-{v}.json"
            if observed in hashes and (body.splitlines().count(f"BP-OPEN-REPLAY {kind} {v} 29752 154 OK") != 1
                                       or body.count(f"{hashes[observed]}  /run/bp/m/{observed}") != 2):
                raise RuntimeError(f"Incomplete Excel observation check {kind} {v}")
        study=f"{kind}-study.kionovbp"
        if study in hashes and (body.count(f"{hashes[study]}  /run/bp/m/{study}")!=2*len(copy_variants(kind)) or
                any(body.count(f"BP-STUDY-PAIR {kind} {v} OK")!=1 for v in copy_variants(kind))):
            raise RuntimeError(f"Incomplete study comparison {kind}")
    if body.count("BP-MATCH ")!=sum(len(copy_variants(k)) for k in copies if f"{k}-study.kionovbp" in hashes):
        raise RuntimeError("Missing or repeated study comparisons")
    saved = sum("-live-" in k for k in hashes)
    if body.count("BP-LIVE-PROJECT ") != saved:
        raise RuntimeError("Missing or repeated saved project checks")
    if body.count("BP-PAIRED-IMPORT ") != 2*sum("-companion-" in k for k in hashes) + saved:
        raise RuntimeError("Missing or repeated import checks without the original")
    if body.count("BP-PAIRED ")!=sum("-companion-" in k for k in hashes):
        raise RuntimeError("Missing or repeated XLSX supplement checks")
    if body.count("BP-EXCEL-EXPORTS ") != sum("-second-" in k for k in hashes):
        raise RuntimeError("Missing or repeated export comparisons")
    year = hashes.get("direct-year.kionovbp")
    if body.splitlines().count("BP-R-SOLAR-DOSSIER") != int(bool(year)) or body.count("BP-R-SOLAR ") != 2 * int(bool(year)):
        raise RuntimeError("Missing or repeated annual verification")
    writer = hashes.get("series-writer")
    check_plan_exports(body, year, writer)
    if year:
        if (body.count("BP-FEM-HEIGHT ") != 2
                or any(body.splitlines().count(f"BP-FEM-HEIGHT {v} 2 2 1") != 1 for v in ("V01", "V02"))):
            raise RuntimeError("Missing or repeated split-height sections")
        if writer and (body.splitlines().count(f"{writer}  /run/bp/m/series-writer") != 2
                       or body.splitlines().count(f"{writer}  KIONOV-PlanWriter") != 1):
            raise RuntimeError("Different CAD writer in Arch")
        if body.splitlines().count(f"{year}  /run/bp/m/direct-year.kionovbp") != 3:
            raise RuntimeError("Annual project changed")
        if body.count("BP-R-A11 ") != 2 or body.count("BP-R-A11-EXCEL ") != 2 * int("raft-A.xlsm" in hashes):
            raise RuntimeError("Missing or repeated F2 scenario")
        if body.count("BP-FEM-SECTIONS ") != 2 or body.count("BP-FEM V") != 2:
            raise RuntimeError("Missing or repeated F2 section audit")
        for v, fields, metrics in (("A", 1049, 2334), ("B", 1301, 2341)):
            if (body.count(f"BP-FEM-SECTIONS {v} 14 ") != 1
                    or body.count("BP-FEM V0" + ("1 " if v == "A" else "2 ")) != 1):
                raise RuntimeError("Missing roof or split-height positions in the F2 model")
            if body.splitlines().count(f"BP-R-A11 {v} {fields} 122 12 38.90 OK") != 1:
                raise RuntimeError("F2 balance mismatch")
            draft = hashes.get(f"raft-{v}.xlsm")
            if draft:
                if (body.splitlines().count(f"BP-R-A11-EXCEL {v} {draft} {metrics} 811598 OK") != 1
                        or body.splitlines().count(f"{draft}  /run/bp/m/raft-{v}.xlsm") != 2):
                    raise RuntimeError("F2 draft or Excel results changed")
        for v in "AB":
            saved = hashes[f"direct-live-{v}.xlsm"]
            second = hashes[f"direct-second-{v}.xlsx"]
            marker = f"BP-R-SOLAR {v} {saved} {second} 4 8760 811598 OK"
            if body.splitlines().count(marker) != 1:
                raise RuntimeError(f"Unverified annual dossier {v}")
    observed_count = sum("-open-" in k for k in hashes)
    if body.count("BP-OPEN-REPLAY ") != observed_count:
        raise RuntimeError("Missing or repeated open-workbook observations")
    if body.count("BP-MEASURE ") != sum("-measure-" in k for k in hashes) + observed_count:
        raise RuntimeError("Missing or repeated measurement checks")
    if body.count("BP-XLSM ")!=4*len(workbooks):
        raise RuntimeError("Missing or repeated workbook checks")
    for kind in workbooks:
        for v in "AB":
            for role in ("source","returned"):
                name=f"{kind}-{role}-{v}.xlsm"
                if (body.count(f"BP-DETACHED {kind} {v} {role} OK")!=1 or
                        body.count(f"{hashes[name]}  /run/bp/m/{name}") < 2):
                    raise RuntimeError(f"Incomplete recalculation of {name}")
    if any(f"{sha}  /run/bp/m/{name}" not in body for name,sha in hashes.items()):
        raise RuntimeError("Different source workbook in Arch")
    for kind in kinds:
        for v in "AB":
            if (body.count(f"BP-PLANNING-IMPORT {kind} {v} OK")!=1 or
                    body.count(f"BP-IMPORT-CELLS {kind} {v} ")!=1):
                raise RuntimeError(f"Incomplete import check for {kind} {v}")
    if body.count("BP-IMPORT-CHECKLIST ")!=2*len(kinds):
        raise RuntimeError("Missing import checklists")

WOOD_ZIP="96b81d57e17a798ef7e0c2a0bacab44ca85c98b3894e70f389e0337d4590a7b2"
WOOD_XLSM="c251e181ca5ea8ce8c0c4a58daf74d19377560a6a9c6a3c2e1016dfa45a7280f"

def wood_assets(assets, record, studies):
    path=Path(os.environ["KIONOV_KH_LOCAL_WOOD"])
    tool=Path(os.environ["KIONOV_KH_WOOD"])
    if tool.stat().st_size>1024*1024 or digest(tool) not in (WOOD_ZIP,WOOD_XLSM):
        raise ValueError("Original CO2-Tool Wood 2.0 required")
    record["wood_source"]=digest(tool)
    record["wood_project"]=digest(path)
    studies.append(("wood","Menge",path))
    assets.append(("wood-tool",tool.read_bytes()))
    for name in ("layers","wood"):
        filename=f"check_klimahaus_{name}.py"
        assets.append((filename,(PROJECT/"tests"/filename).read_bytes()))

PLANNING_CHECKS="""for kind in base design planning conservative edge support wood; do
    test -f "/run/bp/m/$kind.kionovbp" || continue
    source=/run/bp/m/$kind.kionovbp
    result=/var/tmp/house-$kind
    if [ "$kind" = wood ]; then
        export KIONOV_KH_WOOD=/run/bp/m/wood-tool
        sha256sum "$source" "$KIONOV_KH_WOOD"
    fi
    ./kionov "$source" --kh-dossier "$result" --it
    ./kionov --kh-verify-dossier "$result"
    if [ "$kind" = conservative ]; then
        python3 /run/bp/m/design-details.py "$source" "$result" --a11
        python3 /run/bp/m/fem.py "$result"
    elif [ "$kind" = edge ]; then
        sha256sum "$source"
        python3 /run/bp/m/design-details.py "$source" "$result" --a11 --flush-against /var/tmp/house-conservative
        ./kionov "$source" --kh-wb /var/tmp/personal-pictures --it
        python3 /run/bp/m/personal-pictures.py "$result/Plaene" /var/tmp/personal-pictures --it --example
        python3 /run/bp/m/fem.py "$result"
    elif [ "$kind" = support ]; then
        sha256sum "$source"
        python3 /run/bp/m/design-details.py "$source" "$result" --a11 --support-against /var/tmp/house-edge
        python3 /run/bp/m/fem.py "$result"
    elif [ "$kind" = wood ]; then
        python3 /run/bp/m/check_klimahaus_layers.py "$source" "$result/Plaene" --timber
        python3 /run/bp/m/check_klimahaus_wood.py "$source" "$result" "$KIONOV_KH_WOOD" --lang it
        unset KIONOV_KH_WOOD
    elif [ "$kind" = planning ]; then
        python3 /run/bp/m/check_klimahaus_model_amounts.py "$source" "$result"
    elif [ "$kind" = design ]; then
        python3 /run/bp/m/check_klimahaus_residential.py "$source" "$result" --design
    else
        python3 /run/bp/m/check_klimahaus_residential.py "$source" "$result"
    fi
    python3 /run/bp/m/joint-balance.py "$result/Berechnung"
    python3 /run/bp/m/methods.py "$result/Berechnung" --study "$source" --energy-only
    python3 /run/bp/m/submission.py "$result/Plaene"
    python3 /run/bp/m/planning_aid.py "$result/Plaene" --sources "$result/Plaene/Quellen.json"
    python3 /run/bp/m/detail-print.py "$result/Plaene"
    echo "BP-PLANNING $kind OK"
done
"""

def planning_archive(assets):
    """Compress validated planning fixtures into an in-memory tar for the read-only ISO."""
    if [name for name, _ in assets[:2]] != ["meta-data", "user-data"]:
        raise ValueError("Missing cloud-init files")
    if len({name for name, _ in assets}) != len(assets):
        raise ValueError("Repeated planning asset")
    if sum(len(data) for _, data in assets) > 950 * 1024**2:
        raise ValueError("Split planning workbooks into smaller groups for --ram-work")
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:gz", compresslevel=2) as bundle:
        for name, data in assets[2:]:
            if (not name or name in (".", "..") or Path(name).name != name
                    or PurePosixPath(name).name != name or "\\" in name):
                raise ValueError("Invalid planning asset name")
            info = tarfile.TarInfo(name)
            info.size = len(data)
            bundle.addfile(info, io.BytesIO(data))
    return buffer.getvalue()


def ram_mount(script):
    # The ISO stays read-only. Keep the unpacked inputs separate from all output.
    anchor = "mount -o ro /dev/sr0 /run/bp/m\ncd /run/bp/work"
    if script.count(anchor) != 1 or script.count("echo BP-BEGIN") != 1:
        raise ValueError("Unknown guest setup")
    script = script.replace("echo BP-BEGIN", """echo BP-BEGIN
mount -t tmpfs -o nodev,nosuid,size=1000m tmpfs /var/tmp
test "$(findmnt -n -o FSTYPE --target /var/tmp)" = tmpfs
chmod 1777 /var/tmp
echo BP-WORK-START "$(df -Pk /var/tmp | tail -1)"
""", 1)
    return script.replace(anchor, """mkdir -p /run/bp/media
mount -o ro /dev/sr0 /run/bp/media
mount -t tmpfs -o nodev,nosuid,noexec,size=1010m tmpfs /run/bp/m
tar xzf /run/bp/media/planning.tgz -C /run/bp/m
mount -o remount,ro,nodev,nosuid,noexec /run/bp/m
cd /run/bp/work""", 1)


def wait_until_done(proc, timeout, work):
    """Stop only this isolated test VM if its drive runs out of headroom."""
    import shutil
    if work is None:
        return proc.wait(timeout=timeout)
    end=time.monotonic()+timeout
    while True:
        if shutil.disk_usage(work).free < 420*1024**2:
            raise OSError("Offline test stopped to protect the remaining disk space")
        try:
            return proc.wait(timeout=min(3,max(0,end-time.monotonic())))
        except sp.TimeoutExpired:
            if time.monotonic() >= end:
                raise


def run(folder, win, grat=False, package=False, climate=False, package_dir=None, compact_work=False, planning_only=False, imports=(), wood=False, edge=False, support=False, residential=False, workbooks=(), nature=False, ram_work=False, copies=(), return_view=None, grat_return=None, copy_only=False, series=(), pair=False):
    if pair and (len(series) != 1 or series[0] not in SERIES_CASES or tuple(copy_variants(series[0])) != ("A", "B")):
        raise ValueError("Use --planning-return-pair with exactly one A/B --planning-series")
    if series and (not planning_only or copy_only or copies or return_view or imports or
                   workbooks or residential or nature or edge or support or wood or
                   len(set(series)) != len(series) or not set(series) <= set(SERIES_CASES)):
        raise ValueError("Use --planning with unique --planning-series groups alone")
    if copy_only and (not planning_only or not copies or imports or workbooks or
                      residential or nature or edge or support or wood):
        raise ValueError("Use --planning-copy-only with --planning and one or more --planning-copy groups only")
    if grat_return and (not grat or package or climate or planning_only):
        raise ValueError("Use --grat-return-window with --grat and the standalone app")
    if ram_work and (not planning_only or imports):
        raise ValueError("Use --ram-work for planning and workbook checks only")
    if copies and (not planning_only or len(set(copies))!=len(copies) or not set(copies)<=set(COPY_GROUPS)):
        raise ValueError("Choose each --planning-copy group only once with --planning")
    if return_view and (not copies or return_view not in tuple(copy_variants(copies[0]))):
        raise ValueError("Use --planning-return-window A or B with a matching first --planning-copy group")
    if workbooks and (not planning_only or len(set(workbooks))!=len(workbooks) or not set(workbooks)<=set(IMPORT_GROUPS)):
        raise ValueError("Choose each --planning-workbook group only once with --planning")
    if nature and not planning_only:
        raise ValueError("--planning-nature requires --planning")
    if residential and not planning_only:
        raise ValueError("--planning-residential requires --planning")
    if support and not edge:
        raise ValueError("--planning-support requires --planning-edge")
    if edge and not planning_only:
        raise ValueError("--planning-edge requires --planning")
    if wood and not planning_only:
        raise ValueError("--planning-wood requires --planning")
    if imports and (not planning_only or len(set(imports))!=len(imports) or not set(imports)<=set(IMPORT_GROUPS)):
        raise ValueError("Choose each --planning-import group only once with --planning")
    if planning_only and (grat or climate or package):
        raise ValueError("--planning is a separate offline check")
    with_work_disk=climate or planning_only
    static_template=os.environ.get("KIONOV_KH_TEMPLATE") if climate else None
    if climate and grat:
        raise ValueError("Use the isolated Arch display for KlimaHaus")
    if package_dir is not None:
        if not package:
            raise ValueError("--package-dir requires --package")
        package_dir = Path(package_dir).resolve(strict=True)
        if not package_dir.is_dir():
            raise ValueError("Invalid package directory")
    if package and not grat:
        raise ValueError("Package window test requires --grat")
    image = Path(os.environ.get("KIONOV_BP_GRAT_IMAGE", PROJECT.parents[1]/"Grat/out/Grat-labseventeen.iso"))
    image_sha = "f260dec4f49073b82d7700f6f34e26868cce6d19206fed1fcf9ebc05444bfb8d"
    if grat and (not image.is_file() or digest(image)!=image_sha):
        raise RuntimeError("The tested, read-only Grat ISO is unavailable or changed")
    if grat and not folder.startswith("Grat-"):
        raise ValueError("Grat test IDs start with Grat-")
    if digest(REFERENCE) != PIN:
        raise RuntimeError("Reference image mismatch")
    linux = PROJECT/"Linux/KIONOV-buildingphysics"
    if not linux.is_file():
        raise FileNotFoundError(linux)
    reader = PROJECT/"Linux/KIONOV-PlanReader"
    include_reader = reader.exists() and not grat and not planning_only
    if include_reader:
        manifest = reader.with_suffix(".sha256")
        if (reader.is_symlink() or not reader.is_file() or
                manifest.read_text("ascii").split() != [digest(reader), reader.name]):
            raise ValueError("Check Linux/KIONOV-PlanReader.sha256")
    probe = PROJECT/"Testlaeufe"/win/"Esempio.kionovbp"
    if not probe.is_file():
        raise FileNotFoundError(probe)
    out = PROJECT/"Testlaeufe"/folder
    out.mkdir(exist_ok=False)
    if compact_work:
        compact_workspace(out)
    os.chdir(out)
    overlay = out/"system.qcow2"
    scratch = out/"climate-work.qcow2"
    seed = out/"test.iso"
    log = out/"console.log"
    cmdlog = out/"boot.log"
    record=dict(arch=PIN,linux=digest(linux),windows_project=digest(probe),folder=folder,start=time.time())
    if compact_work:
        record["ntfs_compression"]=True
    if grat:
        record["grat_iso"] = image_sha
        record["grat_iso_name"] = image.name
        record["kind"] = "Read-only Grat userspace, headless Wayland, isolated Arch kernel"
    (out/"environment.json").write_text(json.dumps(record,indent=2))
    print("Binaries and reference verified",record,flush=True)
    env=dict(os.environ)
    env["TMP"]=str(out)
    env["TEMP"]=str(out)
    flags=sp.CREATE_NO_WINDOW if os.name=="nt" else 0
    script="""#!/bin/bash
set -euo pipefail
exec >/dev/ttyS0 2>&1
trap 'rc=$?; echo BP-END-$rc; sync; systemctl --no-block poweroff' EXIT
echo BP-BEGIN
export LC_ALL=C.UTF-8
uname -srm
mkdir -p /run/bp/m /run/bp/work
mount -o ro /dev/sr0 /run/bp/m
cd /run/bp/work
cp /run/bp/m/buildingphysics ./kionov
cp /run/bp/m/example.kionovbp ./input.kionovbp
chmod 700 kionov
export KIONOV_BP_HOME=/run/bp/work/Local
sha256sum kionov input.kionovbp
./kionov --version
if test -f /run/bp/m/planreader; then
    # The fixture installs and hashes both binaries under /var/tmp.
    # Leave the small /run tmpfs available for the application screenshots.
    python3 /run/bp/m/reader.py --app ./kionov --reader /run/bp/m/planreader --output /var/tmp/native-plan
    (cd /var/tmp/native-plan && sha256sum KIONOV-PlanReader)
fi
./kionov --hygro --save Solver64.kionovbp
./kionov --joint-hygro --save JointHAM.kionovbp
./kionov --joint-hygro --all-joints-example --save Full.kionovbp
./kionov --joint-hygro --detail-example --save Details.kionovbp
./kionov --joint-hygro --balcony-example --save Balcony.kionovbp
./kionov input.kionovbp --de --calculate --export deutsch --save reopened.kionovbp
./kionov reopened.kionovbp --it --export italiano
head -10 deutsch/*.csv
head -9 italiano/*.csv
echo BP-REPORTS
ls -lh deutsch italiano
python3 - <<'PYBP'
import json
with open("Solver64.kionovbp") as stream:
    payload=json.load(stream)['data']
    h=next(r['result']['values'] for r in payload['records'] if r['result']['method']=='Hygro' and r['case']==payload['selected'])
    assert len(h['solver'])==64
    out=h['result']
    assert out['weather_hours']==24 and out['accepted_steps']==48
    assert abs(out['frames'][-1]['water_kg']-1.3961513882095717)<1e-7
    assert abs(out['water_balance_kg'])<1e-7 and abs(out['heat_balance_j'])<0.01
    print('SOLVER64',h['solver'],out['frames'][-1]['water_kg'])
with open("JointHAM.kionovbp") as stream:
    survey=json.load(stream)['data']['joint_runs'][0]
    readings=[q['status']['Done'] for q in survey['rows'] if 'Done' in q['status']]
    assert len(survey['rows'])==120 and len(readings)==12
    assert len({q['run'] for q in readings})==5
    assert all(abs(q['balance_kg'])<1e-6 and abs(q['balance_j'])<0.1 for q in readings)
    assert abs(max(q['rh'] for q in readings)-67.99237628641689)<1e-6
    assert abs(min(q['t'] for q in readings)-15.432498619967388)<1e-6
    print('BP-JOINT-HAM',len(readings),max(q['rh'] for q in readings),min(q['t'] for q in readings))
from collections import Counter
for example in ("Details","Balcony","Full"):
    with open(example+".kionovbp",encoding="utf-8") as stream:
        sample=json.load(stream)['data']
    assert sample['project']['sample'] and sample['selected']==1
    rows=sample['joint_runs'][0]['rows']
    assert not any('Failed' in row['status'] for row in rows)
    calculated=[r for r in rows if 'Done' in r['status']]
    kinds=Counter(r['line']['kind'] for r in calculated)
    if example=="Full":
        assert len(rows)==len(calculated)==120
        assert [kinds[k] for k in ("partition","roof","door_head","door_jamb","threshold")]==[11,10,1,2,1]
        assert sum(len(r["bearings"])==2 for r in calculated if r["line"]["kind"]=="partition")==2
    elif example=="Details":
        assert len(rows)==120 and len(calculated)==95
        assert [kinds[k] for k in ("jamb","head","sill","ground","slab")]==[30,15,15,12,11]
    else:
        assert kinds['balcony']==1
    for r in calculated:
        values=r['status']['Done']
        assert abs(values['balance_kg'])<1e-5 and abs(values['balance_j'])<0.2
    print('BP-DETAILS',example,len(calculated),dict(kinds))
def results(name):
    with open(name) as f:
        return {(r['case'],r['zone'],r['result']['method']):r['result']['values'] for r in json.load(f)['data']['records'] if r['result']['method']!='Hygro'}
def drift(x,y):
    if isinstance(x,list):
        assert len(x)==len(y)
        return max([drift(a,b) for a,b in zip(x,y)]+[0])
    if isinstance(x,dict):
        assert set(x)==set(y)
        return max([drift(v,y[k]) for k,v in x.items()]+[0])
    if type(x) in (float,int):
        return abs(x-y)/max(1,abs(x),abs(y))
    assert x==y
    return 0
a,b=results('input.kionovbp'),results('reopened.kionovbp')
assert len(a)==10 and set(a)==set(b)
for k in sorted(a):
    dev=drift(a[k],b[k])
    print("MATCH",k,dev)
    assert dev<1e-6
PYBP
./kionov --probe Ansichten
tail -16 Ansichten/Bedienpruefung.txt
echo BP-FRAMES
sha256sum Ansichten/01-Gebaeude.png Ansichten/03-Entwurf.png
BP_TEST_GUEST=isolated-arch python3 /run/bp/m/display-test.py
modprobe virtio_console || true
for name in /sys/class/virtio-ports/*/name; do
 if [ -f "$name" ] && [ "$(cat "$name")" = 'bp.proof' ]; then
   port=/dev/$(basename "$(dirname "$name")")
   if [ -c "$port" ]; then cat linux-window.png > "$port"; echo BP-PORT; fi
 fi
done
echo BP-SUCCESS
"""
    if grat:
        head=script.split('./kionov --hygro',1)[0]
        comparison=script[script.index("python3 - <<'PYBP'"):script.index("./kionov --probe")].replace('reopened.kionovbp','grat.kionovbp')
        script=head+"bash /run/bp/m/guest.sh\n"+comparison+"echo BP-SUCCESS\n"
    if ram_work:
        script=ram_mount(script)
    elif with_work_disk:
        # Cloud-init runs this test before resizing the base partition.
        # Only the new, blank scratch disk has this private virtio serial.
        script=script.replace("echo BP-BEGIN", """echo BP-BEGIN
udevadm settle --timeout=30
work=/dev/disk/by-id/virtio-KIONOV-KH-TEST
test -b "$work"
test "$(blockdev --getsize64 "$work")" = 4294967296
test -z "$(blkid -p -o value -s TYPE "$work" || true)"
/usr/lib/systemd/systemd-makefs ext4 "$work"
mount -o nodev,nosuid "$work" /var/tmp
chmod 1777 /var/tmp
echo BP-WORK-START "$(df -Pk /var/tmp | tail -1)"
""", 1)
    if planning_only:
        script=script.split('./kionov --hygro',1)[0]+"""export KIONOV_BP_HOME=/var/tmp/klimahaus-local
export TMPDIR=/var/tmp
export KIONOV_KH_TEMPLATE=/run/bp/m/template.xlsm
sha256sum /run/bp/m/template.xlsm
"""+(series_commands(series, pair) if series else
     "echo BP-COPY-ONLY\n" if copy_only else PLANNING_CHECKS)+(HOUSE_CHECKS if residential else "")+(NATURE_CHECKS if nature else "")+(
            NATURE_HOUSE_CHECKS if nature and residential else "")+(IMPORT_CHECKS if imports else "")+(
            WORKBOOK_CHECKS.replace("@GROUPS@", " ".join(workbooks)) if workbooks else "")+(
            COPY_CHECKS.replace("@GROUPS@", " ".join(copies)) if copies else "")+(
            return_screen(copies[0], return_view) if return_view else "")+"""echo BP-WORK-END "$(df -Pk /var/tmp | tail -1)"
echo BP-SUCCESS
"""
    if climate:
        script=script.split('./kionov --hygro',1)[0]+"""mkdir /var/tmp/year
# The full static suite needs more space than /run or the boot partition.
export KIONOV_BP_HOME=/var/tmp/klimahaus-local
export TMPDIR=/var/tmp
tar xzf /run/bp/m/year.tar.gz -C /var/tmp/year
if test -f /run/bp/m/template.xlsm; then
    export KIONOV_KH_TEMPLATE=/run/bp/m/template.xlsm
    if test -f /run/bp/m/sample.xlsx; then
        ./kionov --kh-check-import /run/bp/m/sample.xlsx /run/bp/m/import.xlsm /var/tmp/received
        python3 - <<'PYIMPORT'
import json
from pathlib import Path
report=json.loads(Path("/var/tmp/received/Importvergleich.json").read_bytes())
assert report["errors"]=={"Daten!B402":"#VALUE!"}
assert report["differences"]==24 and report["equal"]>=1166
# Explicit "no" at the end of each window range is lost on import.
windows={"AB19":"L12","AB34":"N24","AC19":"M12","AC34":"O24"}
for addr, sent in windows.items():
    field=next(r for r in report["rows"] if r["xlsm"]=="Fenster-finestre!"+addr)
    assert field["xlsx"]=="Fenster-finestre!"+sent and field["status"]=="missing"
    assert field["sent"] is False and field["received"] is None
row=next(r for r in report["rows"] if r["xlsm"]=="Wasseranlagen-ACS!J46")
assert row["sent"]==3.2 and row["received"]==8 and row["status"]=="different"
print("BP-IMPORT", report["equal"], report["differences"])
PYIMPORT
    fi
    for variant in A B; do
        if test -f "/run/bp/m/transfer-$variant.xlsx"; then
            original="/var/tmp/year/Haus-am-Hof.klimahaus/ProCasaClima/$variant/KIONOV Haus am Hof $variant.xlsm"
            ./kionov --kh-check-roundtrip "$original" "/run/bp/m/transfer-$variant.xlsx" "/run/bp/m/received-$variant.xlsm" "/var/tmp/audit-$variant"
            python3 - "$variant" "$original" <<'PYRETURN'
import hashlib, json, sys
from pathlib import Path
case, original = sys.argv[1:]
base = Path("/var/tmp/audit-"+case)
report = json.loads((base/"Importvergleich.json").read_bytes())
audit = report["roundtrip"]
for (source, key) in [(original, audit["original_sha256"]),
                      (f"/run/bp/m/transfer-{case}.xlsx", report["export_sha256"]),
                      (f"/run/bp/m/received-{case}.xlsm", report["import_sha256"])]:
    assert hashlib.sha256(Path(source).read_bytes()).hexdigest()==key
assert report["layout"]=="excel"
assert report["errors"]=={"Daten!B402":"#VALUE!"} and report["differences"]==21
assert audit["changed"]=={"A":26,"B":27}[case] and audit["export_differences"]==0
assert (audit["different"],audit["equal"],audit["errors"],audit["empty"])==(0,145,6,3)
assert not audit["cache_differences"] and not audit["cache_missing"]
assert sum(1 for r in audit["results"] if r["month"] and r["state"]=="equal")==72
assert sum(1 for f in audit["fields"] if "type_label" in f and f["type_label"]==f["original"])==audit["changed"]-21
for name in ("Importvergleich","Rechenvergleich","Projektfelder"):
    assert (base/(name+".csv")).read_bytes().startswith(bytes.fromhex("efbbbf"))
print("BP-RETURN",case,audit["changed"],audit["equal"],audit["different"])
check=audit["replay"]
assert check["schema"]=="kionov.klimahaus.original-input-check/1"
assert not (check["written"] or check["approved"] or check["blocked"])
assert len(check["adjustments"])==audit["changed"]
assert check["cleared_errors"]==14 and check["replaced"]==0
assert (check["equal"],check["different"],check["errors"],check["empty"])==(145,0,6,3)
assert len(check["readings"])==154
assert check["outside_preview"]==audit["changed"]
assert check["cleared"]==2
print("BP-CONTROL",case,"excel",audit["changed"],check["equal"])
PYRETURN
        fi
        if test -f "/run/bp/m/cost-transfer-$variant.xlsx"; then
            ./kionov --kh-check-roundtrip "/run/bp/m/cost-source-$variant.xlsm" "/run/bp/m/cost-transfer-$variant.xlsx" "/run/bp/m/cost-returned-$variant.xlsm" "/var/tmp/cost-audit-$variant"
            python3 - "$variant" <<'PYCOSTRETURN'
from pathlib import Path
import hashlib, json, sys
case = sys.argv[1]
report = json.loads((Path("/var/tmp/cost-audit-"+case)/"Importvergleich.json").read_bytes())
audit = report["roundtrip"]
for tag, ext, expected in [("source", "xlsm", audit["original_sha256"]),
                           ("transfer", "xlsx", report["export_sha256"]),
                           ("returned", "xlsm", report["import_sha256"])]:
    path = Path(f"/run/bp/m/cost-{tag}-{case}.{ext}")
    assert hashlib.sha256(path.read_bytes()).hexdigest() == expected
assert report["layout"]=="launcher" and report["errors"]=={"Costi-Benefici!B546":"#N/A"}
assert report["differences"]==127 and audit["export_differences"]==1
assert (audit["different"],audit["equal"],audit["errors"],audit["empty"])==(8,137,6,3)
assert not audit["cache_differences"] and not audit["cache_missing"]
assert abs(audit["pv_area_missing_from_export"]-95.3296)<1e-8
assert {r["id"] for r in audit["results"] if r["state"]=="different"}=={
    "owner_cost","user_cost","global_cost","heat_cost","water_cost","light_cost","aux_cost","pv_verification"}
cost=audit["costs"]
assert cost["missing_in_import"]==cost["original"]==109 and cost["market_rate_unmapped"]
assert cost["missing_after_export"]==cost["exported_equal"]==108
print("BP-COST-RETURN",case,cost["missing_in_import"],audit["equal"],audit["different"])
trial=audit["preview"]
assert trial["schema"]=="kionov.klimahaus.import-preview/1"
assert not trial["written"] and not trial["approved"] and not trial["blocked"]
assert len(trial["changes"])==len({c["xlsm"] for c in trial["changes"]})==110
stages=trial["stages"]
assert [s["source"] for s in stages]==["transfer","market_rate","area"]
assert [(s["added"],s["equal"],s["different"],s["errors"],s["empty"]) for s in stages]==[
    (108,141,4,6,3),(1,144,1,6,3),(1,145,0,6,3)]
assert all([v["id"] for v in s["readings"]]==[v["id"] for v in audit["results"]] for s in stages)
assert [v["id"] for v in stages[1]["readings"] if v["state"]=="different"]==["pv_verification"]
print("BP-TRIAL",case,len(trial["changes"]),stages[-1]["equal"],stages[-1]["different"])
check=audit["replay"]
assert check["schema"]=="kionov.klimahaus.original-input-check/1"
assert not (check["written"] or check["approved"] or check["blocked"])
assert len(check["adjustments"])==audit["changed"]
assert check["cleared_errors"]==14 and check["replaced"]==0
assert (check["equal"],check["different"],check["errors"],check["empty"])==(145,0,6,3)
assert len(check["readings"])==154
assert check["outside_preview"]==audit["changed"]-110
assert check["cleared"]==1
print("BP-CONTROL",case,"launcher",audit["changed"],check["equal"])
PYCOSTRETURN
        fi
    done
    if test -f /run/bp/m/ventilation.xlsm; then
        ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-vmc A 1 /run/bp/m/ventilation.xlsm 1 5 1 --kh-vmc B 1 /run/bp/m/ventilation.xlsm 3 5 1 --save /var/tmp/devices.kionovbp
        ./kionov /var/tmp/devices.kionovbp --kh-static /var/tmp/devices --it
        python3 - <<'PYVMC'
import json
from pathlib import Path
for name,kind in [("V01","central"),("V02","alternating")]:
    data=json.loads(Path("/var/tmp/devices",name,"Statik.json").read_bytes())
    v=data["review"]["mechanical"]["rows"][0]
    assert v["source"]=="catalogue" and v["kind"]==kind and v["specific"]>0
    assert next(f["outcome"] for f in v["checks"] if f["id"]=="vmc-1-list")=="met"
    print("BP-VMC-LIST",name,kind)
PYVMC
    fi
    if test -f /run/bp/m/storeys.py; then
        python3 /run/bp/m/storeys.py ./kionov /run/bp/m /run/bp/m /run/bp/m/Bauteile.kplan
    fi
    for kind in network electric height home nature r; do
        if test -f "/run/bp/m/$kind-study.kionovbp"; then
            python3 /run/bp/m/check_klimahaus_heat_exchange.py ./kionov "$kind" --media /run/bp/m
        fi
    done
    src=/var/tmp/year/Haus-am-Hof.klimahaus/ProCasaClima
    python3 /run/bp/m/check_klimahaus_archive.py ./kionov first /var/tmp/year/Haus-am-Hof.kionovbp /var/tmp/archived.kionovbp
    ./kionov /var/tmp/archived.kionovbp --kh-reference A "$src/A/KIONOV Haus am Hof A.xlsm" --kh-reference B "$src/B/KIONOV Haus am Hof B.xlsm" --save /var/tmp/pinned.kionovbp --de
    ./kionov /var/tmp/pinned.kionovbp --kh-static /var/tmp/static --de
    python3 /run/bp/m/methods.py /var/tmp/static --study /var/tmp/pinned.kionovbp --energy-only
    for v in A B; do
        if test -f "/run/bp/m/transfer-$v.xlsx"; then
            ./kionov /var/tmp/pinned.kionovbp --kh-check-export "$v" "/run/bp/m/transfer-$v.xlsx" "/var/tmp/export-$v"
            python3 /run/bp/m/check_klimahaus_export.py "/var/tmp/export-$v" "/run/bp/m/transfer-$v.xlsx" --fixture excel
        fi
    done
    if test -f /run/bp/m/use.kionovbp; then
        python3 /run/bp/m/check_klimahaus_archive.py ./kionov kwk /run/bp/m/use.kionovbp /var/tmp/use.kionovbp
        ./kionov /var/tmp/use.kionovbp --kh-static /var/tmp/use --it
        python3 /run/bp/m/methods.py /var/tmp/use --study /var/tmp/use.kionovbp --energy-only
        for v in A B; do
            section=V01
            if test "$v" = B; then section=V02; fi
            ./kionov /var/tmp/use.kionovbp --kh-check-export "$v" "/run/bp/m/use-$v.xlsx" "/var/tmp/use-export-$v"
            python3 /run/bp/m/check_klimahaus_export.py "/var/tmp/use-export-$v" "/run/bp/m/use-$v.xlsx" --fixture kwk --source "/var/tmp/use/$section"
            if test -f "/run/bp/m/use-source-$v.xlsm"; then
                ./kionov --kh-check-roundtrip "/run/bp/m/use-source-$v.xlsm" "/run/bp/m/use-$v.xlsx" "/run/bp/m/use-returned-$v.xlsm" "/var/tmp/Rueckimport-$v"
                python3 /run/bp/m/check_klimahaus_exchange.py launcher "/var/tmp/Rueckimport-$v" "/run/bp/m/use-source-$v.xlsm" "/run/bp/m/use-$v.xlsx" "/run/bp/m/use-returned-$v.xlsm" --excel /run/bp/m --trial --control
            fi
        done
        python3 /run/bp/m/check_klimahaus_export_cases.py ./kionov /var/tmp/use.kionovbp /run/bp/m/use-A.xlsx /run/bp/m/use-B.xlsx
    fi
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/profiles.json --kh-static /var/tmp/profiles --it
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/profiles.json --kh-plans /var/tmp/nature-plan --it
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/air.json --kh-static /var/tmp/air --it
    python3 /run/bp/m/air.py /var/tmp/air
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/sound.json --kh-static /var/tmp/sound --it
    python3 /run/bp/m/sound.py /var/tmp/sound
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/pressure.json --kh-static /var/tmp/pressure --it
    python3 /run/bp/m/pressure.py /var/tmp/pressure
    python3 /run/bp/m/pressure-plan.py /var/tmp/pressure
"""+PLANNING_CHECKS+"""
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/sun.json --kh-static /var/tmp/sun --it
    python3 /run/bp/m/sun.py /var/tmp/sun
    python3 /run/bp/m/opaque.py /var/tmp/static
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/opaque.json --kh-static /var/tmp/opaque --it
    python3 /run/bp/m/opaque.py /var/tmp/opaque --italy
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/details.json --kh-static /var/tmp/details --it
    python3 /run/bp/m/details.py /var/tmp/details
    python3 /run/bp/m/a11.py /var/tmp/a11 --exercise ./kionov /var/tmp/year/Haus-am-Hof.kionovbp /run/bp/m/a11.json --it --negative
    ./kionov --kh-fem-test /var/tmp/reference.json
    python3 /run/bp/m/fem.py /var/tmp/reference.json
    ./kionov /var/tmp/a11/Muster.kionovbp --kh-dossier /var/tmp/fem --de
    ./kionov --kh-verify-dossier /var/tmp/fem
    python3 /run/bp/m/fem.py /var/tmp/fem --a11
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/mount.json --kh-dossier /var/tmp/mount --it
    ./kionov --kh-verify-dossier /var/tmp/mount
    python3 /run/bp/m/fem.py /var/tmp/mount --openings
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/raft.json --kh-dossier /var/tmp/raft --de
    ./kionov --kh-verify-dossier /var/tmp/raft
    python3 /run/bp/m/fem.py /var/tmp/raft --raft
    python3 /run/bp/m/a11.py /var/tmp/a11 --verify /var/tmp/fem/Berechnung
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/ground.json --kh-static /var/tmp/ground --it
    python3 /run/bp/m/ground.py /var/tmp/ground
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/vespaio.json --kh-static /var/tmp/vespaio --it
    python3 /run/bp/m/vespaio.py /var/tmp/vespaio
    if test -f /run/bp/m/basement.kionovbp; then
        ./kionov /run/bp/m/basement.kionovbp --kh-static /var/tmp/basement --it
        python3 /run/bp/m/basement.py /var/tmp/basement
    fi
    if test -f /run/bp/m/buffer.kionovbp; then
        ./kionov /run/bp/m/buffer.kionovbp --kh-static /var/tmp/buffer --it
        python3 /run/bp/m/buffer.py /var/tmp/buffer
    fi
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/phases.json --kh-plans /var/tmp/phases --it
    python3 /run/bp/m/phases.py /var/tmp/phases
    python3 /run/bp/m/submission.py /var/tmp/phases
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/moisture.json --kh-static /var/tmp/moisture --it
    python3 /run/bp/m/moisture.py /var/tmp/moisture
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/generator.json --kh-static /var/tmp/generator --it
    python3 /run/bp/m/generator.py /var/tmp/generator
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/boiler.json --kh-static /var/tmp/boiler --it
    python3 /run/bp/m/boiler.py /var/tmp/boiler --boiler
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/supply.json --kh-static /var/tmp/supply --it
    python3 /run/bp/m/supply.py /var/tmp/supply
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/ventilation.json --kh-static /var/tmp/ventilation --it
    python3 /run/bp/m/ventilation.py /var/tmp/ventilation
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/compact.json --kh-static /var/tmp/compact --it
    python3 /run/bp/m/compact.py /var/tmp/compact --pump
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/bacs.json --kh-static /var/tmp/bacs --it
    python3 /run/bp/m/bacs.py /var/tmp/bacs
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/mobility.json --kh-static /var/tmp/mobility --it
    python3 /run/bp/m/mobility.py /var/tmp/mobility
    folder=/var/tmp/fixtures
    python3 /run/bp/m/photos.py "$folder" --prepare
    ./kionov /var/tmp/pinned.kionovbp --kh-photo A J-0001 'A.N1a#1' "$folder/Test-1.pdf" --kh-photo A KH-09-001 'A.N1a#2' "$folder/Test-2.pdf" --kh-photo A phase 'Rohbau#12' "$folder/Test-3.pdf" --kh-photo B plant 'VMC#3' "$folder/Test-4.pdf" --kh-photo B J-0065 'G.N11c#1' "$folder/Test-5.pdf" --save /var/tmp/photos.kionovbp --it
    ./kionov /var/tmp/photos.kionovbp --kh-dossier /var/tmp/photos --it
    ./kionov --kh-verify-dossier /var/tmp/photos
    python3 /run/bp/m/photos.py /var/tmp/photos
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/voids.json --kh-dossier /var/tmp/voids --it
    ./kionov --kh-verify-dossier /var/tmp/voids
    python3 /run/bp/m/voids.py /var/tmp/voids
    python3 /run/bp/m/check_klimahaus_takeoff.py /var/tmp/voids/Plaene --inputs /var/tmp/voids/Berechnung
    python3 /run/bp/m/envelope.py /var/tmp/voids/Plaene --inputs /var/tmp/voids/Berechnung
    python3 /run/bp/m/volume.py /var/tmp/voids/Plaene --inputs /var/tmp/voids/Berechnung
    python3 /run/bp/m/submission.py /var/tmp/voids/Plaene
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/adjacent.json --kh-dossier /var/tmp/adjacent --it
    ./kionov --kh-verify-dossier /var/tmp/adjacent
    python3 /run/bp/m/adjacent.py /var/tmp/adjacent
    python3 /run/bp/m/check_klimahaus_takeoff.py /var/tmp/adjacent/Plaene --inputs /var/tmp/adjacent/Berechnung
    python3 /run/bp/m/envelope.py /var/tmp/adjacent/Plaene --inputs /var/tmp/adjacent/Berechnung
    python3 /run/bp/m/volume.py /var/tmp/adjacent/Plaene --inputs /var/tmp/adjacent/Berechnung
    python3 /run/bp/m/submission.py /var/tmp/adjacent/Plaene
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/shaft.json --kh-dossier /var/tmp/shaft --it
    ./kionov --kh-verify-dossier /var/tmp/shaft
    python3 /run/bp/m/shaft.py /var/tmp/shaft
    python3 /run/bp/m/check_klimahaus_takeoff.py /var/tmp/shaft/Plaene --inputs /var/tmp/shaft/Berechnung
    python3 /run/bp/m/envelope.py /var/tmp/shaft/Plaene --inputs /var/tmp/shaft/Berechnung
    python3 /run/bp/m/volume.py /var/tmp/shaft/Plaene --inputs /var/tmp/shaft/Berechnung
    python3 /run/bp/m/submission.py /var/tmp/shaft/Plaene
    if test -f /run/bp/m/roof.kionovbp; then
        ./kionov /run/bp/m/roof.kionovbp --kh-settings /run/bp/m/dormer.json --kh-dossier /var/tmp/dormer --it
        ./kionov --kh-verify-dossier /var/tmp/dormer
        python3 /run/bp/m/dormer.py /var/tmp/dormer
        python3 /run/bp/m/check_klimahaus_takeoff.py /var/tmp/dormer/Plaene --inputs /var/tmp/dormer/Berechnung
        python3 /run/bp/m/envelope.py /var/tmp/dormer/Plaene --inputs /var/tmp/dormer/Berechnung
        python3 /run/bp/m/volume.py /var/tmp/dormer/Plaene --inputs /var/tmp/dormer/Berechnung
        python3 /run/bp/m/submission.py /var/tmp/dormer/Plaene
        python3 /run/bp/m/dimensions.py /var/tmp/dormer --mode original
        if test -f /run/bp/m/aligned.kionovbp; then
            ./kionov /run/bp/m/aligned.kionovbp --kh-settings /run/bp/m/aligned.json --kh-dossier /var/tmp/aligned --it
            ./kionov --kh-verify-dossier /var/tmp/aligned
            python3 /run/bp/m/dormer.py /var/tmp/aligned --aligned
            python3 /run/bp/m/check_klimahaus_takeoff.py /var/tmp/aligned/Plaene --inputs /var/tmp/aligned/Berechnung
            python3 /run/bp/m/envelope.py /var/tmp/aligned/Plaene --inputs /var/tmp/aligned/Berechnung
            python3 /run/bp/m/volume.py /var/tmp/aligned/Plaene --inputs /var/tmp/aligned/Berechnung
            python3 /run/bp/m/submission.py /var/tmp/aligned/Plaene
            python3 /run/bp/m/dimensions.py /var/tmp/aligned --mode aligned
            ./kionov /run/bp/m/aligned.kionovbp --kh-settings /run/bp/m/water.json --kh-dossier /var/tmp/water --it
            ./kionov --kh-verify-dossier /var/tmp/water
            python3 /run/bp/m/water.py /var/tmp/water
            for target in Nature R; do
                ./kionov /run/bp/m/aligned.kionovbp --kh-settings "/run/bp/m/$target.json" --kh-dossier "/var/tmp/$target" --it
                ./kionov --kh-verify-dossier "/var/tmp/$target"
                python3 /run/bp/m/mixed.py "$target" "/var/tmp/$target"
            done
            if test -f /run/bp/m/ventilation.xlsm; then
                for target in KWK Bildung Freizeit Netz; do
                    set --
                    if test "$target" = "Netz"; then
                        if ! test -f /run/bp/m/district.zip; then continue; fi
                        set -- --kh-network A /run/bp/m/district.zip 72 100 12 --kh-network B /run/bp/m/district.zip 5 1 20
                    fi
                    ./kionov /run/bp/m/aligned.kionovbp --kh-settings "/run/bp/m/$target.json" "$@" --kh-vmc A 1 /run/bp/m/ventilation.xlsm 1 5 1 --kh-vmc B 1 /run/bp/m/ventilation.xlsm 3 5 1 --kh-static "/var/tmp/$target" --it
                    python3 /run/bp/m/profiles.py "$target" "/var/tmp/$target"
                done
                set --
            fi
            if test -f /run/bp/m/Zubau.json; then
                for target in Artikel4 Zubau; do
                    ./kionov /run/bp/m/aligned.kionovbp --kh-settings "/run/bp/m/$target.json" --kh-dossier "/var/tmp/$target" --de
                    ./kionov --kh-verify-dossier "/var/tmp/$target"
                    python3 /run/bp/m/mixed.py "$target" "/var/tmp/$target" --before /var/tmp/Nature
                    python3 /run/bp/m/solar.py "/var/tmp/$target" --general
                done
            fi
            ./kionov /run/bp/m/aligned.kionovbp --kh-settings /run/bp/m/parcel.json --save /var/tmp/parcel.kionovbp --it
            ./kionov /var/tmp/parcel.kionovbp --kh-dossier /var/tmp/parcel --it
            ./kionov --kh-verify-dossier /var/tmp/parcel
            python3 /run/bp/m/fem.py /var/tmp/parcel
            python3 /run/bp/m/water.py /var/tmp/parcel --parcel
            python3 /run/bp/m/parcel.py /var/tmp/parcel
            python3 /run/bp/m/lot-edit.py ./kionov /var/tmp/parcel.kionovbp /var/tmp/lot-edit
            if [ -f /run/bp/m/kplan.py ]; then
                python3 /run/bp/m/kplan.py /run/bp/m --check ./kionov /var/tmp/parcel.kionovbp /var/tmp/kplan-lot --kind lot
                lot_source=/var/tmp/kplan-lot/result-B-kplan.kionovbp
            else
                lot_source=/var/tmp/lot-edit/B/Modell-0.kionovbp
            fi
            ./kionov "$lot_source" --kh-static /var/tmp/lot-result --de
            python3 /run/bp/m/lot-edit.py --verify /var/tmp/lot-result
        fi
        ./kionov /run/bp/m/roof.kionovbp --kh-settings /run/bp/m/solar.json --kh-dossier /var/tmp/solar --it
        ./kionov --kh-verify-dossier /var/tmp/solar
        python3 /run/bp/m/solar.py /var/tmp/solar
        if test -f /run/bp/m/carport.json; then
            ./kionov /run/bp/m/roof.kionovbp --kh-settings /run/bp/m/carport.json --kh-dossier /var/tmp/carport --it
            ./kionov --kh-verify-dossier /var/tmp/carport
            python3 /run/bp/m/carport.py /var/tmp/carport
            ./kionov /run/bp/m/roof.kionovbp --kh-settings /run/bp/m/current.json --kh-dossier /var/tmp/current --it
            ./kionov --kh-verify-dossier /var/tmp/current
            python3 /run/bp/m/current.py /var/tmp/current
        fi
        if test -f /run/bp/m/proof.json; then
            ./kionov /run/bp/m/roof.kionovbp --kh-settings /run/bp/m/proof.json --kh-pvgis A /run/bp/m/pvgis-test-su.json --kh-pvgis B /run/bp/m/pvgis-test-we.json --kh-dossier /var/tmp/solarproof --it
            ./kionov --kh-verify-dossier /var/tmp/solarproof
            python3 /run/bp/m/pvgis.py /var/tmp/solarproof /run/bp/m
        fi
    fi
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/stock.json --kh-static /var/tmp/stock --it
    python3 /run/bp/m/stock.py /var/tmp/stock
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/renewables.json --kh-static /var/tmp/renewables --it
    python3 /run/bp/m/renewables.py /var/tmp/renewables
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/production.json --kh-static /var/tmp/production --it
    python3 /run/bp/m/production.py /var/tmp/production
    python3 /run/bp/m/profiles.py Beispiel /var/tmp/production
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/costs.json --kh-static /var/tmp/costs --de
    python3 /run/bp/m/costs.py /var/tmp/costs
    python3 /run/bp/m/methods.py /var/tmp/costs --study /var/tmp/year/Haus-am-Hof.kionovbp --energy-only
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/materials.json --kh-static /var/tmp/materials --it
    python3 /run/bp/m/materials.py /var/tmp/materials
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/products.json --kh-static /var/tmp/products --it
    python3 /run/bp/m/products.py /var/tmp/products
    ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/skins.json --kh-dossier /var/tmp/skins --it
    ./kionov --kh-verify-dossier /var/tmp/skins
    python3 /run/bp/m/bands.py /var/tmp/skins --no-pdf
    python3 /run/bp/m/skins.py /var/tmp/skins --extra
    python3 /run/bp/m/materials.py /var/tmp/skins --general
    python3 /run/bp/m/products.py /var/tmp/skins --general
    python3 /run/bp/m/plan-edit.py ./kionov /var/tmp/pinned.kionovbp /var/tmp/plan-edit
    if [ -f /run/bp/m/kplan.py ]; then
        python3 /run/bp/m/kplan.py /run/bp/m --check ./kionov /var/tmp/pinned.kionovbp /var/tmp/kplan-floor --kind floor
        plan_source=/var/tmp/kplan-floor/result-B-kplan.kionovbp
    else
        plan_source=/var/tmp/plan-edit/B/Modell.kionovbp
    fi
    ./kionov "$plan_source" --kh-static /var/tmp/plan-recalc --it
    python3 - <<'PYPLAN'
import json
from pathlib import Path
for name,heat,cool in [("V01",4846.74352552651,3915.61479379729),("V02",5049.36372527772,1944.96249672069)]:
    result=json.loads(Path("/var/tmp/plan-recalc",name,"Statik.json").read_bytes())
    vals=result["values"]
    assert abs(vals["heat"]-heat)<1e-5 and abs(vals["cool"]-cool)<1e-5
    print("BP-PLAN-RECALC",name,vals["heat"],vals["cool"])
PYPLAN
    if test -f /run/bp/m/district.zip; then
        ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-settings /run/bp/m/district.json --kh-network A /run/bp/m/district.zip 72 100 12 --kh-network B /run/bp/m/district.zip 5 1 20 --kh-static /var/tmp/district --it
        python3 /run/bp/m/district.py /var/tmp/district /run/bp/m/district.zip
    fi
    if test -f /run/bp/m/application.pdf; then
        ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-application /run/bp/m/application.json --kh-form A /run/bp/m/application.pdf --kh-form B /run/bp/m/application.pdf --kh-dossier /var/tmp/application --it
        ./kionov --kh-verify-dossier /var/tmp/application
        python3 - <<'PYAPPLICATION'
from pathlib import Path
import json, hashlib
source=Path('/run/bp/m/application.pdf').read_bytes()
for i,fields in [(1,23),(2,30)]:
    root=Path('/var/tmp/application/Belege')/f'V0{i}'/'Ansuchen'
    data=json.loads((root/'Ansuchen.json').read_bytes())
    assert data['form']['text_fields']==fields and data['form']['skipped']==[]
    assert data['report']['fee']['net_cents']==90000 and data['report']['code']=='N1'
    assert not data['approved'] and not data['sent'] and not data['form']['signed']
    raw=(root/'Ansuchen-Entwurf.pdf').read_bytes()
    assert raw.startswith(source) and hashlib.sha256(raw).hexdigest()==data['form']['sha256']
    assert (root/'Pruefliste.pdf').read_bytes().startswith(b'%PDF')
    from zipfile import ZipFile
    with ZipFile(root/data['archive']['file']) as bundle:
        assert bundle.testzip() is None
        assert set(bundle.namelist()) == {'Entwurf/'+name for name in (
            'Ansuchen-Entwurf.pdf','Einreichplan.pdf','KlimaHaus.pdf','Anschluesse.pdf')}
        for row in data['archive']['entries']:
            assert row['draft'] and bundle.read(row['name'])==(Path('/var/tmp/application')/row['source']).read_bytes()
        assert 0 < data['archive']['bytes'] <= 15000000
    print('BP-APPLICATION',i,fields,len(data['documents']))
PYAPPLICATION
    fi
    if test -f /run/bp/m/word.json; then
        ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-application /run/bp/m/word.json --kh-form A /run/bp/m/1089.docx --kh-form A /run/bp/m/1219.docx --kh-form B /run/bp/m/1089.docx --kh-form B /run/bp/m/1221.docx --kh-dossier /var/tmp/word --it
        ./kionov --kh-verify-dossier /var/tmp/word
        python3 /run/bp/m/word.py /var/tmp/word /run/bp/m --settings /run/bp/m/word.json --catalog /run/bp/m/word-sources.json
    fi
    if test -f /run/bp/m/legacy.kionovbp; then
        ./kionov /run/bp/m/legacy.kionovbp --kh-application /run/bp/m/legacy.json --kh-form A /run/bp/m/1039.pdf --kh-form B /run/bp/m/1299.pdf --kh-form B /run/bp/m/1053.pdf --kh-dossier /var/tmp/legacy --de
        ./kionov --kh-verify-dossier /var/tmp/legacy
        ./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-application /run/bp/m/renewal.json --kh-form A /run/bp/m/1153.pdf --kh-form B /run/bp/m/1349.pdf --kh-dossier /var/tmp/renewal --it
        ./kionov --kh-verify-dossier /var/tmp/renewal
        python3 - <<'PYSUPPLEMENTS'
from pathlib import Path
from zipfile import ZipFile
import hashlib, json
cases=[('legacy',1,'B3',1039,52),('legacy',2,'B4',1053,32),
       ('renewal',1,'renewal',1153,7),('renewal',2,'concrete',1349,20)]
for folder,n,name,code,count in cases:
    base=Path('/var/tmp')/folder
    path=base/'Belege'/f'V0{n}'/'Ansuchen'
    meta=json.loads((path/'Ansuchen.json').read_bytes())
    item,=meta['supplements']
    assert item['kind']==name and len(item['widgets'])==count and not item['skipped']
    raw=(path/item['file']).read_bytes()
    source=Path('/run/bp/m')/f'{code}.pdf'
    assert raw.startswith(source.read_bytes()) and hashlib.sha256(raw).hexdigest()==item['sha256']
    assert not item['approved'] and not item['signed'] and not item['sent']
    assert not {'failed','missing'}.intersection(q['outcome'] for q in item['review']['checks'])
    assert (path/'Zusatzpruefung.pdf').read_bytes().startswith(b'%PDF')
    if folder=='legacy':
        assert meta['archive']['max_bytes']==(10000000 if n==1 else 15000000)
        with ZipFile(path/meta['archive']['file']) as bundle:
            assert bundle.testzip() is None and len(bundle.namelist())==n
        result=json.loads((base/'Berechnung'/f'V0{n}'/'Statik.json').read_bytes())
        assert result['values']['rating']==('G' if n==1 else 'B')
        assert result["elevation"]=={"reference_m":262,"offset_m":0,"building_m":262}
        assert abs(result['values']['heat']-(65906.319093 if n==1 else 6195.694789))<0.00001
        assert abs(result['values']['cool']-(3971.218047 if n==1 else 2359.370032))<0.00001
    elif name=='renewal':
        assert item['review']['dates']['earliest']=='2026-11-15'
    else:
        assert item['review']['concrete']['share']==10
    print('BP-SUPPLEMENT',name,count)
PYSUPPLEMENTS
    fi
    python3 - <<'PYCOMPARE'
from pathlib import Path
import csv, json, math
year=Path('/var/tmp/year')
reference=json.loads((year/'Haus-am-Hof.klimahaus/Jahresbilanz.json').read_bytes())
pinned=json.loads(Path('/var/tmp/pinned.kionovbp').read_bytes())
assert json.loads((year/'Haus-am-Hof.kionovbp').read_bytes())['sha256']==reference['study']
def equal(a,b):
    if type(a) in (float,int) and type(b) in (float,int):
        return math.isclose(a,b,abs_tol=1e-8,rel_tol=1e-10)
    return type(a)==type(b) and a==b
for i,ref in enumerate(reference['results'],1):
    root=Path('/var/tmp/static')/f'V{i:02}'
    report=json.loads((root/'Statik.json').read_bytes())
    plan=json.loads((root/'Eingabeplan.json').read_bytes())
    log=json.loads((year/('Launcher-'+ref['variant'])/'Uebertragen.json').read_bytes())
    assert plan['SHA256']==pinned['sha256'] and report['variant']==ref['variant']
    comparison=json.loads((root/'ProCasaClima/Abgleich.json').read_bytes())
    snapshot=pinned['data']['project']['cases'][i-1]['kh_static']['reference']
    assert comparison['source_sha256']==snapshot['sha256']==ref['sha256']
    assert comparison['input_sha256']==snapshot['inputs']==report['input_sha256']
    assert comparison['annual_complete'] and len(comparison['results'])>=144
    assert not comparison['extra'] and not comparison['deviations']
    assert report['seasonal_sum_ok'] and len(report['months'])==12
    assert plan['Eingaben'].keys()==log['Eingaben'].keys()
    assert all(equal(v,log['Eingaben'][k]) for k,v in plan['Eingaben'].items())
    assert all(equal(report['values'][k],ref[k]) for k in reference['cells'])
    with (root/'Methodenvergleich.csv').open(encoding='utf-8',newline='') as f:
        rows=list(csv.reader(f,delimiter=';'))[1:]
    assert len(rows)==2
    for row,field in zip(rows,['heat','cool']):
        assert row[2]=='8760' and row[10]==ref['sha256']
        stat,excel,hourly,delta,dh=[float(v.replace(',','.')) for v in row[3:8]]
        assert abs(stat-excel)<1e-5 and abs(delta)<1e-5 and abs(hourly-excel-dh)<1e-5
        assert abs(hourly-ref['local_'+field])<1e-5
    assert not any(s['engine_errors'] for s in report['sections'])
    print('BP-STATIC',ref['variant'],report['fields'],len(reference['cells']),report['evaluated'],report['template_sha256'])
nature=Path('/var/tmp/profiles/V02')
result=json.loads((nature/'Statik.json').read_bytes())
status={q['id']:q['outcome'] for q in result['review']['checks']}
assert status['nature-icc']=='failed' and status['nature-water']=='review'
assert status['nature-water-days']=='failed' and result['review']['water']['inputs']['I41']==365
flow=result['review']['flows'][0]
assert flow['valid'] and flow['zones']==list(range(1,10))
assert abs(flow['volume_m3']-439.60)<0.02 and abs(flow['area_m2']-152.77)<0.02
assert abs(flow['demand_m3h']-flow['volume_m3']*.4)<1e-6
assert abs(flow['air_change']-140./flow['volume_m3'])<1e-6
assert status['nature-air-u1-q']==status['nature-air-u1-n']=='failed'
assert status['nature-vent-allocation-1']=='met' and status['nature-vent-volume-1']=='review'
assert (nature/'Luftwechsel.csv').is_file()
assert status['nature-radon-zone']==status['nature-radon-contact']=='met'
assert next(q['value'] for q in result['review']['checks'] if q['id']=='nature-radon-zone').startswith('021008')
assert status['nature-radon-slab']!='met'
assert result['values']['icc']==result['values']['nature_lifecycle']>250
assert result['values']['nature_score']<250
sample=result['review']['light_rooms'][0]
grid=sample['grid']
assert sample['outcome']=='met' and abs(sample['glass_m2']-9.8948)<1e-5
assert grid['points']==43 and abs(grid['mean']-3.59486)<0.02
assert len((nature/'Tageslichtpunkte.csv').read_text().splitlines())==grid['points']+1
print('BP-NATURE',result['values']['icc'],sample['over_floor'],grid['points'],grid['mean'])
base=Path('/var/tmp/nature-plan')
assert not (base/'V01/Nature').exists()
plans=base/'V02/Nature'
sheets=json.loads((plans/'Nature.json').read_bytes())
assert [q['code'] for q in sheets]==['KH-15-0','KH-15-1','KH-16-0','KH-16-1','KH-17-0']
assert sheets[0]['title'].startswith('Luce naturale') and len(sheets[0]['rows'])==3
assert len(sheets[4]['rows'])==5 and len((nature/'Tageslichtfenster.csv').read_text().splitlines())==4
labels=set()
for q in sheets:
    code=q['code']
    assert (plans/(code+'.dxf')).is_file() and (plans/(code+'.csv')).is_file()
    items=json.loads((plans/'KIONOV.plan'/(code+'.json')).read_bytes())['items']
    links=json.loads((plans/(code+'-IDs.json')).read_bytes())
    assert {x['id'] for x in items}=={x['item'] for x in links}
    tags={x['text'] for x in links if x['layer']=='KH-ID'}
    assert tags=={x['label'] for x in q['shapes'] if x['label']}
    labels.update(tags)
assert {f'U1-R{i}' for i in range(1,10)}<=labels
assert len([x for x in labels if x.startswith('F-')])==15
print('BP-NATURE-PLANS',len(sheets),len(labels))
PYCOMPARE
fi
./kionov /var/tmp/year/Haus-am-Hof.kionovbp --kh-input /run/bp/m/plants.json --kh-plans /var/tmp/kh-plans --de
python3 /run/bp/m/chains.py /var/tmp/kh-plans --sample
python3 /run/bp/m/check_klimahaus_takeoff.py /var/tmp/kh-plans --sample
python3 /run/bp/m/envelope.py /var/tmp/kh-plans
python3 /run/bp/m/volume.py /var/tmp/kh-plans
python3 /run/bp/m/submission.py /var/tmp/kh-plans
python3 - <<'PYPLANS'
import json
from pathlib import Path
assert len(Path('/var/tmp/kh-plans/Nachweise.csv').read_text().splitlines()) >= 23
for v in ('V01','V02'):
    d=Path('/var/tmp/kh-plans')/v
    r=json.loads((d/'Monatsbilanz.json').read_bytes())['estimate']
    assert len(r['months'])==12 and sum(m['hours'] for m in r['months'])==8760
    expected={'V01':(3125.836691482943,5410.306659662859,779.335930673402),
              'V02':(3938.753390124697,1605.1637944514057,428.71299452927747)}
    actual=(r['heating_kwh'],r['cooling_kwh'],r['plant']['cost_eur'])
    assert all(abs(a-b)<1e-6 for a,b in zip(actual,expected[v]))
    assert (d/'KlimaHaus.pdf').read_bytes().startswith(b'%PDF')
    assert (d/'Anschluesse.pdf').read_bytes().startswith(b'%PDF')
    nodes=json.loads((d/'Anschluesse/Anschluesse.json').read_bytes())
    assert len(nodes['lines'])==sum(x['count'] for x in nodes['details'])>0
    links=nodes['positions']
    assert sorted(e['id'] for e in nodes['lines'])==sorted(key for sheet in links for key in sheet['ids'])
    codes={p['code'] for p in nodes['details']+links}
    assert len(codes)==len(nodes['details'])+len(links) and len(links)>0
    assert {p.stem for p in (d/'Anschluesse').glob('*.dxf')}==codes
    assert {p.stem for p in (d/'Anschluesse/KIONOV.plan').glob('*.json')}==codes
    assert len(list(d.glob('*.dxf'))) == len(list((d/'KIONOV.plan').glob('*.json'))) == 9
    native=json.loads((d/'KIONOV.plan/KH-02-0.json').read_bytes())
    objects=native['items']
    stamps={q['info']['number']:q for q in native['cad_ng']['rooms']['records'] if q['ix']==0}
    assert len(native['cad_ng']['house']['stairs'])==1 and len(native['cad_ng']['rooms']['records'])==9
    assert len(stamps)==5 and stamps['R3']['info']['name']=='Wohnen und Essen'
    assert abs(stamps['R3']['last_area']-34.58)<0.01
    walls={q['id'] for q in objects if q['kind']=='wall'}
    holes=[q for q in objects if q['kind'] in ('door','window')]
    assert len(walls)==12 and len(holes)==12 and all(q['host'] in walls for q in holes)
    print('BP-NATIVE-PLAN',v,len(walls),len(holes))
    print('BP-KH',v,r['heating_kwh'],r['cooling_kwh'],r['plant']['cost_eur'])
PYPLANS
BP_TEST_GUEST=isolated-arch python3 /run/bp/m/display-test.py
echo BP-WORK-END "$(df -Pk /var/tmp | tail -1)"
modprobe virtio_console"""+script.split("modprobe virtio_console",1)[1]
    data="#cloud-config\nhostname: buildingphysics-test\nusers: []\nssh_pwauth: false\ndisable_root: true\nbootcmd:\n  - [systemctl, mask, --now, systemd-time-wait-sync.service]\n  - [systemctl, mask, --now, serial-getty@ttyS0.service]\n  - |\n"+textwrap.indent("bash <<'BP_CHECK'\n"+script+"BP_CHECK\n","      ")+"\n"
    disc=pycdlib.PyCdlib()
    disc.new(interchange_level=3,vol_ident="cidata",rock_ridge="1.09",joliet=3)
    assets=[("meta-data",b"instance-id: kionov-offline-test\nlocal-hostname: buildingphysics\n"),("user-data",data.encode()),("buildingphysics",linux.read_bytes()),("example.kionovbp",probe.read_bytes()),("display-test.py",(PROJECT/"Linux/Test-Display.py").read_bytes())]
    if include_reader:
        record["reader"] = digest(reader)
        assets.extend([("planreader",reader.read_bytes()),
                       ("reader.py",(PROJECT/"tests/check_klimahaus_plan_windows.py").read_bytes())])
    if grat_return:
        record["grat_return"]=grat_return_assets(assets,grat_return)
    if grat:
        for host, guest in [("Grat-Test.sh","guest.sh"),("Grat-Desktop.sh","desktop.sh"),("Start.sh","start.sh")]:
            payload=(PROJECT/"Linux"/host).read_bytes().replace(b"\r\n",b"\n")
            assets.append((guest,payload))
            record[host]=hashlib.sha256(payload).hexdigest()
    if package:
        version = tomllib.loads((PROJECT/"Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
        artifact = (package_dir or PROJECT/"Pakete")/f"KIONOV.buildingphysics-{version}-Linux-x86_64.tar.gz"
        archive = artifact.read_bytes()
        with tarfile.open(fileobj=io.BytesIO(archive),mode="r:gz") as pkg:
            for member in pkg:
                parts=PurePosixPath(member.name).parts
                if not member.isfile() or not parts or parts[0]!="KIONOV.buildingphysics" or ".." in parts:
                    raise RuntimeError("Unexpected package entry")
            if pkg.extractfile("KIONOV.buildingphysics/KIONOV-buildingphysics").read()!=linux.read_bytes():
                raise RuntimeError("Different binary in package")
        record["package"]=artifact.name
        record["package_sha256"]=hashlib.sha256(archive).hexdigest()
        assets.append(("package.tar.gz",archive))
        assets.append(("plan.json",(PROJECT/"fixtures/Plan-BZ-Synthetisch.json").read_bytes()))
    if planning_only:
        template=Path(os.environ["KIONOV_KH_TEMPLATE"])
        record["planning_template"]=digest(template)
        record["planning_imports"]=import_assets(assets,imports,workbooks,copies)
        record["planning_copies"]=list(copies)
        record["planning_workbooks"]=list(workbooks)
        if residential:
            house_sources=house_assets(assets,record)
        if nature:
            nature_sources=nature_assets(assets,record)
        assets.append(("template.xlsm",template.read_bytes()))
        record["planning_copy_only"]=copy_only
        if series:
            record["planning_series"]=series_assets(assets,series,record["planning_template"])
            if pair:
                for script in ("check_klimahaus_return_pair.py", "check_klimahaus_saved_cells.py"):
                    assets.append((script, (PROJECT / "tests" / script).read_bytes()))
        if not (copy_only or series):
            for script in ("methods","submission","fem","planning_aid"):
                assets.append((script+".py",(PROJECT/f"tests/check_klimahaus_{script}.py").read_bytes()))
            studies=[
                ("planning","Planung",Path(os.environ["KIONOV_KH_PLANNING_TEST"])),
                ("conservative","A11",Path(os.environ["KIONOV_KH_DETAIL_TEST"]))]
            if edge:
                path=Path(os.environ["KIONOV_KH_LOCAL_EDGE"])
                record["edge_project"]=digest(path)
                studies.append(("edge","Rand",path))
            if support:
                path=Path(os.environ["KIONOV_KH_LOCAL_SUPPORT"])
                record["support_project"]=digest(path)
                studies.append(("support","Auflager",path))
            if wood:
                wood_assets(assets,record,studies)
            residential_assets(assets,studies)
    if climate:
        year=PROJECT.parents[1]/"output/KlimaHaus-Jahr"
        if static_template:
            assets.append(("template.xlsm",Path(static_template).read_bytes()))
            if os.environ.get("KIONOV_KH_XLSX_SAMPLE") and os.environ.get("KIONOV_KH_XLSM_SAMPLE"):
                assets.append(("sample.xlsx",Path(os.environ["KIONOV_KH_XLSX_SAMPLE"]).read_bytes()))
                assets.append(("import.xlsm",Path(os.environ["KIONOV_KH_XLSM_SAMPLE"]).read_bytes()))
            for case in "AB":
                xlsx=os.getenv(f"KIONOV_KH_TRANSFER_{case}")
                result=os.getenv(f"KIONOV_KH_RETURNED_{case}")
                if xlsx or result:
                    if not (xlsx and result):
                        raise ValueError(f"Missing export or import fixture {case}")
                    assets.append((f"transfer-{case}.xlsx",Path(xlsx).read_bytes()))
                    assets.append((f"received-{case}.xlsm",Path(result).read_bytes()))
                files = [(tag, ext, os.getenv(f"KIONOV_KH_COST_{tag.upper()}_{case}"))
                         for tag, ext in (("source", "xlsm"), ("transfer", "xlsx"), ("returned", "xlsm"))]
                if any(path for _, _, path in files):
                    for tag, ext, path in files:
                        if not path:
                            raise ValueError(f"Missing cost fixture {case} {tag}")
                        assets.append((f"cost-{tag}-{case}.{ext}",Path(path).read_bytes()))
            if os.environ.get("KIONOV_KH_VMC"):
                assets.append(("ventilation.xlsm",Path(os.environ["KIONOV_KH_VMC"]).read_bytes()))
            assets.append(("air.py",(PROJECT/"tests/check_klimahaus_air.py").read_bytes()))
            assets.append(("sound.py",(PROJECT/"tests/check_klimahaus_sound.py").read_bytes()))
            assets.append(("sound.json",(PROJECT/"Beispiel/KlimaHaus-Schall.json").read_bytes()))
            assets.append(("pressure.json",(PROJECT/"Beispiel/KlimaHaus-Luftdichtheit.json").read_bytes()))
            assets.append(("pressure.py",(PROJECT/"tests/check_klimahaus_pressure.py").read_bytes()))
            assets.append(("pressure-plan.py",(PROJECT/"tests/check_klimahaus_pressure_plan.py").read_bytes()))
            if residential := os.environ.get("KIONOV_KH_RESIDENTIAL_TEST"):
                studies=[("base","Aussen",Path(residential)/"Aussen.kionovbp"),
                         ("design","Entwurf",Path(residential)/"Entwurf.kionovbp")]
                if planning := os.environ.get("KIONOV_KH_PLANNING_TEST"):
                    studies.append(("planning","Planung",Path(planning)))
                if detail := os.environ.get("KIONOV_KH_DETAIL_TEST"):
                    studies.append(("conservative","A11",Path(detail)))
                residential_assets(assets, studies)
            assets.append(("sun.json",(PROJECT/"Beispiel/KlimaHaus-Sonnenschutz.json").read_bytes()))
            assets.append(("sun.py",(PROJECT/"tests/check_klimahaus_sun.py").read_bytes()))
            assets.append(("opaque.json",(PROJECT/"Beispiel/KlimaHaus-Sommer.json").read_bytes()))
            assets.append(("opaque.py",(PROJECT/"tests/check_klimahaus_opaque.py").read_bytes()))
            assets.append(("stock.json",(PROJECT/"Beispiel/KlimaHaus-Kennwerte.json").read_bytes()))
            assets.append(("stock.py",(PROJECT/"tests/check_klimahaus_stock.py").read_bytes()))
            assets.append(("renewables.json",(PROJECT/"Beispiel/KlimaHaus-Erneuerbare.json").read_bytes()))
            assets.append(("renewables.py",(PROJECT/"tests/check_klimahaus_renewables.py").read_bytes()))
            assets.append(("production.json",(PROJECT/"Beispiel/KlimaHaus-Kraft-Waerme.json").read_bytes()))
            assets.append(("production.py",(PROJECT/"tests/check_klimahaus_production.py").read_bytes()))
            profile_checks=PROJECT/"tests/check_klimahaus_profiles.py"
            assets.append(("profiles.py",profile_checks.read_bytes()))
            assets.append(("costs.json",(PROJECT/"Beispiel/KlimaHaus-Kosten.json").read_bytes()))
            assets.append(("costs.py",(PROJECT/"tests/check_klimahaus_costs.py").read_bytes()))
            assets.append(("methods.py",(PROJECT/"tests/check_klimahaus_methods.py").read_bytes()))
            assets.append(("check_klimahaus_export.py",(PROJECT/"tests/check_klimahaus_export.py").read_bytes()))
            assets.append(("check_klimahaus_archive.py",(PROJECT/"tests/check_klimahaus_archive.py").read_bytes()))
            transfers=[kind for kind in ("network","electric","height","home","nature","r")
                       if os.environ.get(f"KIONOV_KH_HEAT_{kind.upper()}_STUDY")]
            if transfers or os.environ.get("KIONOV_KH_USAGE_STUDY"):
                for name in ("export_cases", "exchange", "roundtrip", "dossier", "heat_exchange", "cells", "import_cells", "import_checklist"):
                    filename=f"check_klimahaus_{name}.py"
                    assets.append((filename,(PROJECT/"tests"/filename).read_bytes()))
            if transfers:
                sys.path.insert(0,str(PROJECT/"tests"))
                from check_klimahaus_heat_exchange import assets as heating_assets
                for kind in transfers:
                    assets.extend(heating_assets(kind))
            if os.environ.get("KIONOV_KH_USAGE_STUDY"):
                case_data=Path(os.environ["KIONOV_KH_USAGE_STUDY"]).read_bytes()
                model=json.loads(case_data)["data"]["project"]
                if not model.get("sample") or model.get("uid")!="DEMO-HUELLE-6":
                    raise ValueError("Synthetic study required")
                assets.append(("use.kionovbp",case_data))
                for v in "AB":
                    assets.append((f"use-{v}.xlsx",Path(os.environ[f"KIONOV_KH_USAGE_EXPORT_{v}"]).read_bytes()))
                    if os.environ.get("KIONOV_KH_USAGE_EXCEL"):
                        for role in ("source", "returned"):
                            file=Path(os.environ[f"KIONOV_KH_USAGE_{role.upper()}_{v}"])
                            assets.append((f"use-{role}-{v}.xlsm",file.read_bytes()))
                        for stage in ("Original","Import","Transfer","Costs","Restored","Public","Inputs"):
                            name=f"{v}-{stage}.json"
                            content=(Path(os.environ["KIONOV_KH_USAGE_EXCEL"])/name).read_bytes()
                            sample=json.loads(content)
                            if sample["variant"]!=v or sample["file"]!=stage or sample["version"]!="1.3.7":
                                raise ValueError(f"Unexpected reference {name}")
                            assets.append((name,content))
            assets.append(("materials.json",(PROJECT/"Beispiel/KlimaHaus-Umweltbilanz.json").read_bytes()))
            assets.append(("materials.py",(PROJECT/"tests/check_klimahaus_materials.py").read_bytes()))
            assets.append(("products.json",(PROJECT/"Beispiel/KlimaHaus-Nature-Produkte.json").read_bytes()))
            assets.append(("products.py",(PROJECT/"tests/check_klimahaus_products.py").read_bytes()))
            assets.append(("skins.json",(PROJECT/"Beispiel/KlimaHaus-Verkleidungen.json").read_bytes()))
            assets.append(("skins.py",(PROJECT/"tests/check_klimahaus_cladding.py").read_bytes()))
            assets.append(("bands.py",(PROJECT/"tests/check_klimahaus_detail_limits.py").read_bytes()))
            assets.append(("plan-edit.py",(PROJECT/"tests/check_klimahaus_plan_edit.py").read_bytes()))
            copies=os.getenv("KIONOV_KH_PLAN_COPIES")
            if snapshots := os.getenv("KIONOV_KH_PLAN_SNAPSHOTS"):
                if not copies:
                    raise ValueError("Missing synthetic working copies")
                assets.append(("storeys.py",(PROJECT/"tests/check_klimahaus_storeys.py").read_bytes()))
                example=(PROJECT/"Beispiel/Plan/Bauteile.kplan").read_bytes()
                if not 0<len(example)<4_000_000 or b"KIONOV-MUSTER-HOF" not in example:
                    raise ValueError("Expected the Bauteile example")
                assets.append(("Bauteile.kplan",example))
                for label in ("Bauteile","floor-A","floor-B"):
                    name=f"{label}.bp-plan.json"
                    raw=(Path(snapshots)/name).read_bytes()
                    doc=json.loads(raw)
                    uid=doc["meta"]["uid"]
                    if (len(raw)>4_000_000 or len(doc["commit"]["digest"])!=64 or
                        (uid!="KIONOV-MUSTER-HOF" if label=="Bauteile" else not uid.startswith("BP137-"))):
                        raise ValueError(f"Expected synthetic snapshot {label}")
                    assets.append((name,raw))
            if copies:
                assets.append(("kplan.py",(PROJECT/"tests/check_klimahaus_kplan.py").read_bytes()))
                names=[f"{k}-{v}.{ext}" for k in ("floor","lot") for v in "AB" for ext in ("kplan","json")]
                names+=["changed-content.kplan","changed-revision.kplan","wrong-plan.kplan"]
                for name in names:
                    data=(Path(copies)/name).read_bytes()
                    if not (0<len(data)<1_000_000 and b"BP137" in data):
                        raise ValueError(f"Expected synthetic working copy {name}")
                    assets.append((name,data))
            if os.environ.get("KIONOV_KH_NETWORK"):
                assets.append(("district.zip",Path(os.environ["KIONOV_KH_NETWORK"]).read_bytes()))
                assets.append(("district.json",(PROJECT/"Beispiel/KlimaHaus-Fernwaerme.json").read_bytes()))
                assets.append(("district.py",(PROJECT/"tests/check_klimahaus_district.py").read_bytes()))
            if folder := os.environ.get("KIONOV_KH_WORD_FORMS"):
                catalog=(PROJECT/"KlimaHaus-Quellen.json").read_bytes()
                sources={i["id"]:i["files"][0]["sha256"] for i in json.loads(catalog)
                         if i["id"] in {"1089","1219","1221"}}
                for code in ("1089","1219","1221"):
                    doc=Path(folder)/f"{code}.docx"
                    content=doc.read_bytes()
                    if hashlib.sha256(content).hexdigest()!=sources[code]:
                        raise ValueError(f"Expected blank agency form {code}")
                    assets.append((doc.name,content))
                assets.append(("word-sources.json",catalog))
                assets.append(("word.json",(PROJECT/"Beispiel/KlimaHaus-Erklaerungen.json").read_bytes()))
                assets.append(("word.py",(PROJECT/"tests/check_klimahaus_word.py").read_bytes()))
            if os.environ.get("KIONOV_KH_FORMS") and os.environ.get("KIONOV_KH_LEGACY_TEST"):
                originals=Path(os.environ["KIONOV_KH_FORMS"])
                for code in (1039,1053,1153,1299,1349):
                    assets.append((f"{code}.pdf",(originals/f"{code}.pdf").read_bytes()))
                assets.append(("legacy.kionovbp",Path(os.environ["KIONOV_KH_LEGACY_TEST"]).read_bytes()))
                assets.append(("legacy.json",(PROJECT/"Beispiel/KlimaHaus-Bestand-Ansuchen.json").read_bytes()))
                assets.append(("renewal.json",(PROJECT/"Beispiel/KlimaHaus-Erneuerung.json").read_bytes()))
            if os.environ.get("KIONOV_KH_FORM"):
                assets.append(("application.pdf",Path(os.environ["KIONOV_KH_FORM"]).read_bytes()))
                assets.append(("application.json",(PROJECT/"Beispiel/KlimaHaus-Ansuchen.json").read_bytes()))
            assets.append(("shaft.json",(PROJECT/"Beispiel/KlimaHaus-Treppenraum.json").read_bytes()))
            assets.append(("shaft.py",(PROJECT/"tests/check_klimahaus_stairwell.py").read_bytes()))
            assets.append(("adjacent.json",(PROJECT/"Beispiel/KlimaHaus-Nebenraeume.json").read_bytes()))
            assets.append(("adjacent.py",(PROJECT/"tests/check_klimahaus_adjacent.py").read_bytes()))
            assets.append(("voids.json",(PROJECT/"Beispiel/KlimaHaus-Luftraum.json").read_bytes()))
            assets.append(("voids.py",(PROJECT/"tests/check_klimahaus_voids.py").read_bytes()))
            assets.append(("mobility.json",(PROJECT/"Beispiel/KlimaHaus-Mobilitaet.json").read_bytes()))
            assets.append(("mobility.py",(PROJECT/"tests/check_klimahaus_mobility.py").read_bytes()))
            assets.append(("photos.py",(PROJECT/"tests/check_klimahaus_photos.py").read_bytes()))
            assets.append(("bacs.json",(PROJECT/"Beispiel/KlimaHaus-Automation.json").read_bytes()))
            assets.append(("bacs.py",(PROJECT/"tests/check_klimahaus_bacs.py").read_bytes()))
            assets.append(("compact.json",(PROJECT/"Beispiel/KlimaHaus-Kompaktgeraet.json").read_bytes()))
            assets.append(("compact.py",(PROJECT/"tests/check_klimahaus_mechanical.py").read_bytes()))
            assets.append(("ventilation.json",(PROJECT/"Beispiel/KlimaHaus-Lueftung.json").read_bytes()))
            assets.append(("ventilation.py",(PROJECT/"tests/check_klimahaus_mechanical.py").read_bytes()))
            assets.append(("supply.json",(PROJECT/"Beispiel/KlimaHaus-Hilfsenergie.json").read_bytes()))
            assets.append(("supply.py",(PROJECT/"tests/check_klimahaus_supply.py").read_bytes()))
            assets.append(("boiler.json",(PROJECT/"Beispiel/KlimaHaus-Heizkessel.json").read_bytes()))
            assets.append(("boiler.py",(PROJECT/"tests/check_klimahaus_generator.py").read_bytes()))
            assets.append(("generator.json",(PROJECT/"Beispiel/KlimaHaus-Waermeerzeuger.json").read_bytes()))
            assets.append(("generator.py",(PROJECT/"tests/check_klimahaus_generator.py").read_bytes()))
            assets.append(("moisture.json",(PROJECT/"Beispiel/KlimaHaus-Feuchte.json").read_bytes()))
            assets.append(("moisture.py",(PROJECT/"tests/check_klimahaus_moisture.py").read_bytes()))
            assets.append(("phases.json",(PROJECT/"Beispiel/KlimaHaus-Bauphasen.json").read_bytes()))
            assets.append(("phases.py",(PROJECT/"tests/check_klimahaus_phases.py").read_bytes()))
            assets.append(("vespaio.json",(PROJECT/"Beispiel/KlimaHaus-Hohlraum.json").read_bytes()))
            assets.append(("vespaio.py",(PROJECT/"tests/check_klimahaus_ground.py").read_bytes()))
            if source := os.environ.get("KIONOV_KH_ROOF_TEST"):
                sample=Path(source).read_bytes()
                cases=json.loads(sample)["data"]["project"]
                if not (cases.get("sample") and cases.get("uid")=="DEMO-HUELLE-6"
                        and [c["model"]["revision"] for c in cases["cases"]]==["Dach-1"]*2):
                    raise ValueError("Expected examples/klimahaus_dach.rs fixture")
                assets.append(("roof.kionovbp",sample))
                assets.append(("dimensions.py",(PROJECT/"tests/check_klimahaus_dimensions.py").read_bytes()))
                if aligned := os.environ.get("KIONOV_KH_ALIGNED_TEST"):
                    matched=Path(aligned).read_bytes()
                    project=json.loads(matched)["data"]["project"]
                    if not (project.get("sample") and project.get("uid")=="DEMO-HUELLE-6"
                            and [c["model"]["revision"] for c in project["cases"]]==["Dach-2"]*2):
                        raise ValueError("Expected examples/klimahaus_dach.rs --abgestimmt fixture")
                    assets.append(("aligned.kionovbp",matched))
                    assets.append(("aligned.json",(PROJECT/"Beispiel/KlimaHaus-Planmasse.json").read_bytes()))
                    assets.append(("water.json",(PROJECT/"Beispiel/KlimaHaus-Wassermanagement.json").read_bytes()))
                    assets.append(("water.py",(PROJECT/"tests/check_klimahaus_water.py").read_bytes()))
                    # Only generated demo settings and checks go onto the offline test image.
                    combined=PROJECT/"tests/check_klimahaus_combination.py"
                    assets.append(("mixed.py",combined.read_bytes()))
                    for name in ("costs","solar","water"):
                        check=f"check_klimahaus_{name}.py"
                        assets.append((check,(PROJECT/"tests"/check).read_bytes()))
                    for target in ("Nature","R"):
                        settings=out/f"{target}.json"
                        sp.run([sys.executable,str(combined),target,str(settings),"--generate"],
                               creationflags=flags,check=True)
                        assets.append((settings.name,settings.read_bytes()))
                    if os.environ.get("KIONOV_KH_VMC"):
                        for target in ("KWK","Bildung","Freizeit","Netz"):
                            settings=out/f"{target}.json"
                            sp.run([sys.executable,str(profile_checks),target,str(settings),"--generate"],
                                   creationflags=flags,check=True)
                            assets.append((settings.name,settings.read_bytes()))
                    if profiles := os.environ.get("KIONOV_KH_PV_PROPOSALS"):
                        # Reapply only the solar proposal to the synthetic Nature case.
                        # Neither the project file nor the references go onto the image.
                        for target in ("Artikel4","Zubau"):
                            trial=json.loads((Path(profiles)/f"{target}.kionovbp").read_bytes())["data"]["project"]
                            test=json.loads((out/"Nature.json").read_bytes())
                            if (not trial.get("sample") or trial.get("uid")!="DEMO-HUELLE-6"
                                    or [c["name"] for c in trial["cases"]]!=["A","B"]):
                                raise ValueError("Expected examples/klimahaus_pv.rs fixture")
                            for c in trial["cases"]:
                                cfg=c["kh_static"]
                                v=test["variants"][c["name"]]
                                key="Allg. Daten - dati generali!E13"
                                title=f'KIONOV Hof {target} Solar {c["name"]}'
                                if (not cfg.get("example") or cfg.get("reference")
                                        or cfg["fields"][key]!=title or cfg["solar"].get("confirmed")
                                        or cfg["solar"].get("pvgis") or cfg["solar"].get("parking")):
                                    raise ValueError("Expected unconfirmed rooftop proposal")
                                v["fields"][key]=title
                                v["solar"]=cfg["solar"]
                            assets.append((target+".json",json.dumps(test,allow_nan=False).encode()))
                    assets.append(("parcel.json",(PROJECT/"Beispiel/KlimaHaus-Grundstueck.json").read_bytes()))
                    assets.append(("parcel.py",(PROJECT/"tests/check_klimahaus_parcel.py").read_bytes()))
                    assets.append(("lot-edit.py",(PROJECT/"tests/check_klimahaus_parcel_edit.py").read_bytes()))
                assets.append(("solar.json",(PROJECT/"Beispiel/KlimaHaus-Solaranlagen.json").read_bytes()))
                assets.append(("solar.py",(PROJECT/"tests/check_klimahaus_solar.py").read_bytes()))
                assets.append(("carport.json",(PROJECT/"Beispiel/KlimaHaus-Parkplatz.json").read_bytes()))
                assets.append(("carport.py",(PROJECT/"tests/check_klimahaus_parking.py").read_bytes()))
                assets.append(("current.json",(PROJECT/"Beispiel/KlimaHaus-Referenzenergie.json").read_bytes()))
                assets.append(("current.py",(PROJECT/"tests/check_klimahaus_electricity.py").read_bytes()))
                if os.environ.get("KIONOV_KH_PVGIS"):
                    assets.append(("proof.json",(PROJECT/"Beispiel/KlimaHaus-Ertragspruefung.json").read_bytes()))
                    assets.append(("pvgis.py",(PROJECT/"tests/check_klimahaus_pvgis.py").read_bytes()))
                    for direction in ("su","we"):
                        name = f"pvgis-test-{direction}.json"
                        assets.append((name,(Path(os.environ["KIONOV_KH_PVGIS"])/name).read_bytes()))
                assets.append(("dormer.json",(PROJECT/"Beispiel/KlimaHaus-Dachgauben.json").read_bytes()))
                assets.append(("dormer.py",(PROJECT/"tests/check_klimahaus_dormers.py").read_bytes()))
            if source := os.environ.get("KIONOV_KH_BUFFER_TEST"):
                sample=Path(source).read_bytes()
                cases=json.loads(sample)["data"]["project"]
                if not (cases.get("sample") and cases.get("uid")=="DEMO-HUELLE-6"
                        and [c["model"]["revision"] for c in cases["cases"]]==["Puffer-1"]*2):
                    raise ValueError("Expected examples/klimahaus_puffer.rs fixture")
                assets.append(("buffer.kionovbp",sample))
                assets.append(("buffer.py",(PROJECT/"tests/check_klimahaus_openings.py").read_bytes()))
            if source := os.environ.get("KIONOV_KH_BASEMENT_TEST"):
                sample=Path(source).read_bytes()
                cases=json.loads(sample)["data"]["project"]
                if not (cases.get("sample") and cases.get("uid")=="DEMO-HUELLE-6"
                        and [c["model"]["revision"] for c in cases["cases"]]==["Keller-2"]*2):
                    raise ValueError("Expected examples/klimahaus_keller.rs fixture")
                assets.append(("basement.kionovbp",sample))
                assets.append(("basement.py",(PROJECT/"tests/check_klimahaus_basement.py").read_bytes()))
            assets.append(("ground.json",(PROJECT/"Beispiel/KlimaHaus-Erdreich.json").read_bytes()))
            assets.append(("ground.py",(PROJECT/"tests/check_klimahaus_ground.py").read_bytes()))
            assets.append(("details.json",(PROJECT/"Beispiel/KlimaHaus-Details.json").read_bytes()))
            assets.append(("a11.json",(PROJECT/"Beispiel/KlimaHaus-Waermebruecken.json").read_bytes()))
            assets.append(("mount.json",(PROJECT/"Beispiel/KlimaHaus-Einbau.json").read_bytes()))
            assets.append(("raft.json",(PROJECT/"Beispiel/KlimaHaus-Sockel.json").read_bytes()))
            assets.append(("fem.py",(PROJECT/"tests/check_klimahaus_fem.py").read_bytes()))
            assets.append(("a11.py",(PROJECT/"tests/check_klimahaus_a11.py").read_bytes()))
            assets.append(("details.py",(PROJECT/"tests/check_klimahaus_details.py").read_bytes()))
            assets.append(("air.json",(PROJECT/"Beispiel/KlimaHaus-Luft.json").read_bytes()))
            assets.append(("profiles.json",(PROJECT/"Beispiel/KlimaHaus-Prueffaelle.json").read_bytes()))
        archive=io.BytesIO()
        with tarfile.open(fileobj=archive,mode="w:gz",compresslevel=1) as tar:
            paths=["Haus-am-Hof.kionovbp","Haus-am-Hof.klimahaus/Jahresbilanz.json"]
            for v in "AB":
                paths.extend([f"Launcher-{v}/Uebertragen.json",
                              f"Haus-am-Hof.klimahaus/ProCasaClima/{v}/info.json",
                              f"Haus-am-Hof.klimahaus/ProCasaClima/{v}/KIONOV Haus am Hof {v}.xlsm"])
            for rel in paths:
                tar.add(year/rel,arcname=rel,recursive=False)
        assets.append(("year.tar.gz",archive.getvalue()))
        assets.append(("plants.json",(PROJECT/"Beispiel/KlimaHaus-Monatsbilanz.json").read_bytes()))
        assets.append(("chains.py",(PROJECT/"tests/check_klimahaus_chains.py").read_bytes()))
        assets.append(("check_klimahaus_takeoff.py",(PROJECT/"tests/check_klimahaus_takeoff.py").read_bytes()))
        assets.append(("envelope.py",(PROJECT/"tests/check_klimahaus_envelope.py").read_bytes()))
        assets.append(("volume.py",(PROJECT/"tests/check_klimahaus_volume.py").read_bytes()))
        assets.append(("submission.py",(PROJECT/"tests/check_klimahaus_submission.py").read_bytes()))
    if ram_work:
        import shutil
        payload=planning_archive(assets)
        if shutil.disk_usage(out).free < len(payload)+600*1024**2:
            raise OSError("Insufficient space for compressed test and host reserve")
        record["ram_work"]={"size":len(payload),"sha256":hashlib.sha256(payload).hexdigest()}
        print("RAM seed",len(payload)>>20,"MiB",flush=True)
        assets=assets[:2]+[("planning.tgz",payload)]
    for i,(entry,content) in enumerate(assets):
        disc.add_fp(io.BytesIO(content),len(content),iso_path=f"/F{i:04};1",rr_name=entry,joliet_path="/"+entry)
    disc.write(str(seed))
    disc.close()
    sp.run([QEMU/"qemu-img.exe","create","-f","qcow2","-F","qcow2","-b",REFERENCE,overlay,"8G"],env=env,check=True,creationflags=flags)
    args=[QEMU/"qemu-system-x86_64.exe","-name","KIONOV-BP-Offline","-L",QEMU/"share","-machine","q35","-accel","whpx,kernel-irqchip=off","-cpu","max","-smp","2","-m","896","-rtc","base=utc","-no-reboot","-display","none","-monitor","none","-nic","none","-device","virtio-rng-pci",
          "-device","virtio-serial-pci","-chardev","file,id=proof,path=Linux.png","-device","virtserialport,chardev=proof,name=bp.proof","-serial","file:console.log","-drive","file=system.qcow2,if=virtio,format=qcow2","-drive","file=test.iso,if=none,id=seed,media=cdrom,format=raw,readonly=on","-device","ide-cd,drive=seed,bus=ide.0"]
    if grat:
        args[args.index("896")]="3584" if grat_return else "1600"
        args.extend(["-drive",f"file={image},if=virtio,media=disk,format=raw,readonly=on"])
        for label,png in [("grat","Grat.png"),("italiano","Italiano.png")]:
            args.extend(["-chardev",f"file,id={label},path={png}","-device",f"virtserialport,chardev={label},name=bp.{label}"])
    if grat_return:
        for lang in ("de","it"):
            args.extend(["-chardev",f"file,id=kh{lang},path=Import-{lang}.png",
                         "-device",f"virtserialport,chardev=kh{lang},name=bp.kh{lang}"])
            if "paired" in record["grat_return"]:
                args.extend(["-chardev",f"file,id=pair{lang},path=XLSX-{lang}.png",
                             "-device",f"virtserialport,chardev=pair{lang},name=bp.pair{lang}"])
            if "return-second.xlsx" in record["grat_return"]["pins"]:
                args.extend(["-chardev", f"file,id=exports{lang},path=Exporte-{lang}.png",
                             "-device", f"virtserialport,chardev=exports{lang},name=bp.exports{lang}"])
                args.extend(["-chardev", f"file,id=raft{lang},path=Sockel-{lang}.png",
                             "-device", f"virtserialport,chardev=raft{lang},name=bp.raft{lang}"])
    if return_view and "direct-year.kionovbp" in record["planning_imports"]:
        args.extend(["-chardev", "file,id=raft,path=Linux-Sockel.png",
                     "-device", "virtserialport,chardev=raft,name=bp.raft"])
    if return_view and f"{copies[0]}-second-{return_view}.xlsx" in record["planning_imports"]:
        args.extend(["-chardev", "file,id=exports,path=Linux-Exporte.png",
                     "-device", "virtserialport,chardev=exports,name=bp.exports"])
    if with_work_disk and not ram_work:
        if scratch.exists() or scratch.is_symlink():
            raise FileExistsError(scratch)
        sp.run([QEMU/"qemu-img.exe","create","-f","qcow2",scratch,"4G"],
               env=env,check=True,creationflags=flags)
        # Explicit and automatic virtio devices can otherwise be enumerated
        # in reverse order. Keep the system overlay as the first boot disk.
        root_index = args.index("file=system.qcow2,if=virtio,format=qcow2")
        args[root_index:root_index + 1] = [
            "file=system.qcow2,if=none,id=khroot,format=qcow2",
            "-device","virtio-blk-pci,drive=khroot,bootindex=1",
        ]
        args.extend(["-drive","file=climate-work.qcow2,if=none,id=khwork,format=qcow2",
                     "-device","virtio-blk-pci,drive=khwork,serial=KIONOV-KH-TEST"])
    if planning_only:
        args[args.index("896")]=("3584" if copies or series else "2816") if ram_work else ("2048" if imports or copies or series else "1152")
    elif static_template:
        args[args.index("896")]="2048"
    elif include_reader:
        args[args.index("896")]="1280"
    try:
        with cmdlog.open("wb") as f:
            with sp.Popen(args,stdin=sp.DEVNULL,stdout=f,stderr=sp.STDOUT,env=env,creationflags=flags) as proc:
                try:
                    # The complete static suite boots without a network,
                    # checks both variants and renders multiple full dossiers.
                    # The optional transfer groups each recalculate originals,
                    # imports and intermediate Excel controls for both variants.
                    timeout = 5400 + 600 * len(transfers) if static_template else 1050 + 600 * len(imports) + 360 * len(workbooks) + 1250 * len(copies)
                    timeout+=sum(480*len(copy_variants(k)) for k in copies if f"{k}-study.kionovbp" in record.get("planning_imports",{}))
                    timeout+=480*len(series_names(series))
                    code=wait_until_done(proc,timeout,out if compact_work or ram_work else None)
                except (sp.TimeoutExpired,OSError):
                    proc.terminate()
                    proc.wait(timeout=20)
                    raise
    finally:
        # A failed guest can also leave a private project and template in the
        # temporary disk images. QEMU has exited, diagnostics are separate files.
        for own in ((overlay,seed,scratch) if with_work_disk and not ram_work else (overlay,seed)):
            if own.resolve().parent==out.resolve() and own.name in {"system.qcow2","test.iso","climate-work.qcow2"}:
                own.unlink(missing_ok=True)
    body=log.read_text(encoding="utf-8",errors="replace") if log.exists() else ""
    print("QEMU exit",code,cmdlog.read_text(errors="replace")[-350:],body[-1900:],flush=True)
    if code or "BP-SUCCESS" not in body or "BP-END-0" not in body:
        raise RuntimeError("Linux check failed, see console.log")
    if digest(REFERENCE)!=PIN:
        raise RuntimeError("Base image changed")
    if with_work_disk and ("BP-WORK-START" not in body or "BP-WORK-END" not in body):
        raise RuntimeError("Missing temporary climate disk check")
    if ram_work and ("BP-WORK-START tmpfs" not in body or "BP-WORK-END tmpfs" not in body):
        raise RuntimeError("Missing planning tmpfs")
    if package and "BP-GRAT-PACKAGE-OK" not in body:
        raise RuntimeError("Missing package verification")
    if package:
        for mark in ("BP-ELEMENTS-SAMPLE-OK","BP-ELEMENTS-LINK-OK 1","BP-ELEMENTS-LINK-OK 2","BP-ELEMENTS-WINDOW --de","BP-ELEMENTS-WINDOW --it","BP-FULL-WINDOW --de","BP-FULL-WINDOW --it"):
            if mark not in body:
                raise RuntimeError("Missing component test: "+mark)
    if grat:
        if digest(image)!=record["grat_iso"] or "BP-GRAT-DESKTOP-OK" not in body:
            raise RuntimeError("Missing or changed Grat test environment")
        for label,png in [("grat","Grat.png"),("italiano","Italiano.png")]:
            proof=out/png
            assert proof.stat().st_size>120000 and proof.read_bytes()[:8]==b"\x89PNG\r\n\x1a\n"
            if body.count("BP-GRAT-FRAME ") < (4 if package else 2):
                raise RuntimeError("Rendered frame confirmation missing")
            record[png]=digest(proof)
            if "BP-GRAT-IMAGE bp."+label+" "+record[png] not in body:
                raise RuntimeError("Different screenshot: "+png)
        if record["Grat.png"]==record["Italiano.png"]:
            raise RuntimeError("Screens are identical")
    if grat_return:
        check_grat_return(out,record,body)
    if planning_only:
        check_imports(body,record["planning_imports"],imports,workbooks,copies)
        if return_view:
            kind=copies[0]
            key=f"{kind}-export-{return_view}.xlsx"
            host=json.loads((copy_folder(kind,return_view)/"Pruefkopie.json").read_bytes())
            counts=(host["fields_before"],host["usable_results"]-host["results_before"],
                    host["results_before"],host["identical_errors"],host["empty_results"])
            marker="BP-RETURN-SCREEN "+record["planning_imports"][key]+" "+" ".join(map(str,counts))
            proof=out/"Linux.png"
            if body.splitlines().count(marker)!=1 or not proof.is_file() or not proof.stat().st_size:
                raise RuntimeError("Missing rendered return comparison")
            record["return_window"]=f"{kind}-{return_view}"
            second = record["planning_imports"].get(f"{kind}-second-{return_view}.xlsx")
            if second:
                equal = 30489 if return_view == "A" else 30722
                first = record["planning_imports"][key]
                marker = f"BP-EXPORTS-SCREEN {first} {second} {equal} 2 0"
                png = out / "Linux-Exporte.png"
                if (body.splitlines().count(marker) != 1 or body.splitlines().count("BP-PORT-EXPORTS") != 1
                        or not png.is_file() or png.stat().st_size < 16000
                        or png.read_bytes()[:8] != b"\x89PNG\r\n\x1a\n" or digest(png) == digest(proof)
                        or f"BP-X11-PNG {digest(png)} {png.stat().st_size}" not in body.splitlines()):
                    raise RuntimeError("Missing rendered export comparison")
                record["exports_window"] = digest(png)
            if "direct-year.kionovbp" in record["planning_imports"]:
                png = out / "Linux-Sockel.png"
                if (body.splitlines().count("BP-PORT-RAFT") != 1
                        or not png.is_file() or png.stat().st_size < 16000
                        or png.read_bytes()[:8] != b"\x89PNG\r\n\x1a\n"
                        or digest(png) in (digest(proof), record.get("exports_window"))
                        or body.splitlines().count(f"BP-X11-PNG {digest(png)} {png.stat().st_size}") != 1):
                    raise RuntimeError("Missing or repeated annual bridge view")
                record["raft_window"] = digest(png)
        if nature:
            check_nature(body,record["nature"],nature_sources)
            if residential:
                for mode in ("nature", "r", "vmc"):
                    for variant in "AB":
                        for hours in (24, 8760):
                            marker = f"BP-NATURE-EXAMPLE {mode} {variant} {hours} "
                            if body.count(marker) != 1:
                                raise RuntimeError("Missing or repeated " + marker)
        if (digest(template)!=record["planning_template"] or
                record["planning_template"]+"  /run/bp/m/template.xlsm" not in body):
            raise RuntimeError("Missing or changed planning template")
        if residential:
            for marker in ("BP-COOLING V01 4.5.1 30.0 15 0 failed OK","BP-COOLING V02 4.5.1 16.0 15 1 failed OK"):
                if body.count(marker)!=2:
                    raise RuntimeError("Missing or repeated "+marker)
            for marker in ("BP-BALCONY A 26 4 OK","BP-BALCONY B 25 4 OK"):
                if body.count(marker)!=1:
                    raise RuntimeError("Missing or repeated "+marker)
            for marker in ("TO 1 235 247 247","TN 1 162 673 673","BZ 2 9 262 161.5","TS 3 203 2 7",
                           "PE 1 16 625 615","BZ 2 15 1568 1583","CO 1 27 405 425","TN 1 28 663 643",
                           "RO 1 16 -1 -1","PN 3 4 455 485"):
                if body.count("BP-PLACE "+marker+" OK")!=1:
                    raise RuntimeError("Missing or repeated locality "+marker)
            for marker in ("BP-UMBAU A 5 15 OK","BP-UMBAU B 4 15 OK","BP-PHASE-A2 V02 3 "):
                if body.count(marker)!=1:
                    raise RuntimeError("Missing or repeated "+marker)
            for kind,path in house_sources.items():
                pin=record["houses"][kind]
                if digest(path)!=pin or pin+"  /run/bp/m/wohnen-"+kind+".kionovbp" not in body:
                    raise RuntimeError("Missing or changed "+kind+" input")
                hours="24" if kind=="day" else "8760"
                needed=["BP-HOUSE-FINISH "+kind+" OK"]+[f"BP-HOUSE {letter} {hours} 4 OK" for letter in "AB"]
                if any(body.count(marker)!=1 for marker in needed):
                    raise RuntimeError("Incomplete residential checks for "+kind)
        pages=4+2*int(wood)+2*int(edge)+2*int(support)
        if support:
            project=record["support_project"]
            if (digest(Path(os.environ["KIONOV_KH_LOCAL_SUPPORT"]))!=project or
                    project+"  /run/bp/m/support.kionovbp" not in body):
                raise RuntimeError("Missing or changed support project")
            for marker,n in (("BP-PLANNING support OK",1),("BP-DESIGN-DETAILS Auflager ",2),
                             ("BP-SEAT V01 0 120 OK",1),("BP-SEAT V02 13 107 OK",1),("BP-SUPPORT J-",13)):
                if body.count(marker)!=n:
                    raise RuntimeError("Incomplete support checks for "+marker)
        if edge:
            project=record["edge_project"]
            if (digest(Path(os.environ["KIONOV_KH_LOCAL_EDGE"]))!=project or
                    project+"  /run/bp/m/edge.kionovbp" not in body):
                raise RuntimeError("Missing or changed edge project")
            for marker,n in (("BP-PLANNING edge OK",1),("BP-DESIGN-DETAILS Rand ",2),
                             ("BP-CONTINUOUS V01 0 120 OK",1),("BP-CONTINUOUS V02 13 107 OK",1),
                             ("BP-EDGE J-",13),("BP-WB V01 44 ",1),("BP-WB V02 49 ",1)):
                if body.count(marker)!=n:
                    raise RuntimeError("Incomplete edge checks for "+marker)
        if wood:
            for field,envkey,guestfile in (("wood_source","KIONOV_KH_WOOD","wood-tool"),
                                           ("wood_project","KIONOV_KH_LOCAL_WOOD","wood.kionovbp")):
                if (digest(Path(os.environ[envkey]))!=record[field] or
                        record[field]+"  /run/bp/m/"+guestfile not in body):
                    raise RuntimeError("Missing or changed "+field)
            for marker,n in (("BP-PLANNING wood OK",1),("BP-WOOD ",2),("BP-TIMBER ",2),
                             ("BP-COMPONENT-LAYERS ",2)):
                if body.count(marker)!=n:
                    raise RuntimeError("Incomplete wood checks for "+marker)
        if series:
            check_series(body,record["planning_series"])
            if pair:
                compare = record["planning_series"]
                rendered = pair_marker(series, compare)
                measured = " ".join(["BP-CHECK-RETURNS variants", *compare["changes"], "OK"])
                lines = body.splitlines()
                png = out/"Linux.png"
                if (lines.count(measured) != 1 or lines.count(rendered) != 1
                        or lines.count("BP-PORT") != 1 or not png.is_file() or png.stat().st_size < 16000
                        or f"BP-X11-PNG {digest(png)} {png.stat().st_size}" not in lines):
                    raise RuntimeError("Missing or different A/B comparison on Linux")
                record["return_pair"] = rendered
        elif copy_only:
            if body.splitlines().count("BP-COPY-ONLY")!=1 or "BP-PLANNING planning OK" in body:
                raise RuntimeError("Missing or inconsistent focused return test")
        else:
            for marker,n in (("BP-PLANNING planning OK",1),("BP-PLANNING conservative OK",1),
                             ("BP-MODEL-AMOUNTS ",2),("BP-DESIGN-DETAILS A11 ",2),
                             ("BP-SUBMISSION ",pages+2*int(residential)),("BP-JOINT-BALANCE ",pages),("BP-FEM V",2+2*int(edge)+2*int(support)),
                             ("BP-PLANNING-AID It ",pages+2*int(nature)),("BP-PLANNING-AID De ",2*int(residential)+2*int(nature)),
                             ("BP-DETAIL-PRINT ",pages)):
                if body.count(marker)!=n:
                    raise RuntimeError("Incomplete planning checks for "+marker)
    for name in (() if grat or with_work_disk else ("01-Gebaeude.png","03-Entwurf.png")):
        other=probe.parent/name
        expected=digest(other)
        if expected+"  Ansichten/"+name not in body:
            raise RuntimeError("Rendering differs: "+name)
        record[name]=expected
    proof=out/"Linux.png"
    if include_reader and ("BP-PLAN-READER 2 2 2 OK" not in body or
                           "Native phase snapshot verified, missing keys rejected" not in body or
                           record["reader"]+"  KIONOV-PlanReader" not in body):
        raise RuntimeError("Missing or incomplete native Plan test")
    if climate:
        for folder in ("V01","V02"):
            if f"BP-DIMENSIONS {folder} " not in body:
                raise RuntimeError(f"Missing native dimension checks {folder}")
            if f"BP-AREAS {folder} " not in body:
                raise RuntimeError(f"Missing area checks {folder}")
            if f"BP-ENVELOPE {folder} " not in body:
                raise RuntimeError(f"Missing envelope checks {folder}")
            if f"BP-VOLUME {folder} " not in body:
                raise RuntimeError(f"Missing volume checks {folder}")
            if f"BP-SUBMISSION {folder} " not in body:
                raise RuntimeError(f"Missing submission drawing checks {folder}")
    if static_template and (body.count("BP-STATIC ")!=2 or digest(Path(static_template)) not in body):
        raise RuntimeError("Missing or incorrect static result")
    for case in "AB":
        if static_template and os.getenv(f"KIONOV_KH_TRANSFER_{case}") and f"BP-RETURN {case} " not in body:
            raise RuntimeError(f"Missing round-trip verification {case}")
        if static_template and os.getenv(f"KIONOV_KH_COST_SOURCE_{case}") and f"BP-COST-RETURN {case} " not in body:
            raise RuntimeError(f"Missing cost import verification {case}")
        if static_template and os.getenv(f"KIONOV_KH_COST_SOURCE_{case}") and f"BP-TRIAL {case} " not in body:
            raise RuntimeError(f"Missing recalculation after restoring omitted inputs {case}")
        for name, mode in (("TRANSFER", "excel"), ("COST_SOURCE", "launcher")):
            if static_template and os.getenv(f"KIONOV_KH_{name}_{case}") and f"BP-CONTROL {case} {mode} " not in body:
                raise RuntimeError(f"Missing complete input control {case} {mode}")
        if static_template and os.getenv(f"KIONOV_KH_TRANSFER_{case}") and f"BP-EXPORT {case} 17 " not in body:
            raise RuntimeError(f"Missing Excel export check {case}")
        if static_template and os.getenv("KIONOV_KH_USAGE_STUDY") and f"BP-EXPORT {case} 16 " not in body:
            raise RuntimeError(f"Missing seasonal launcher export check {case}")
        if static_template and os.getenv("KIONOV_KH_USAGE_EXCEL") and f"BP-EXCHANGE launcher {case} " not in body:
            raise RuntimeError(f"Missing comparison with Excel for the CHP project {case}")
    if static_template:
        if "BP-ARCHIVE first OK" not in body:
            raise RuntimeError("Missing transfer regression on historical inputs")
        if os.getenv("KIONOV_KH_PLAN_SNAPSHOTS"):
            for name in ("Bauteile","floor-A","floor-B","rejections"):
                if f"BP-STOREYS {name} OK" not in body:
                    raise RuntimeError(f"Missing storey check {name}")
        for kind, variants, n in (("network","AB",9),("electric","A",7),("height","AB",9),("home","AB",3),
                                  ("nature","AB",7),("r","AB",7)):
            if os.getenv(f"KIONOV_KH_HEAT_{kind.upper()}_STUDY"):
                for v in variants:
                    if kind in ("height","home","nature","r") and f"BP-ANNUAL {kind} {v} " not in body:
                        raise RuntimeError(f"Annual comparison missing for {kind} {v}")
                    if f"BP-IMPORT-CELLS {kind} {v} " not in body:
                        raise RuntimeError(f"Missing import cell check for {kind} {v}")
                    if f"BP-HEATING {kind} {v} {n} OK" not in body:
                        raise RuntimeError(f"Heating exchange missing for {kind} {v}")
    if static_template and os.getenv("KIONOV_KH_USAGE_STUDY") and "BP-EXPORT-CASES OK" not in body:
        raise RuntimeError("Missing tests on altered exports")
    if static_template and body.count("BP-METHOD-INPUTS ") < (6 if os.getenv("KIONOV_KH_USAGE_STUDY") else 4):
        raise RuntimeError("Missing daily schedule and ventilation checks")
    if static_template and body.count("BP-METHOD-MONTHS ") < 8:
        raise RuntimeError("Missing annual or monthly energy comparisons")
    if static_template and os.getenv("KIONOV_KH_ALIGNED_TEST") and body.count("BP-COMBINATION ") != 4:
        raise RuntimeError("Missing mixed Nature and R profiles")
    if static_template and os.getenv("KIONOV_KH_PV_PROPOSALS") and body.count("BP-EXTENSION ") != 4:
        raise RuntimeError("Missing PV extension checks")
    if static_template and os.getenv("KIONOV_KH_WORD_FORMS") and body.count("BP-DOCX ") != 4:
        raise RuntimeError("Missing certificate or M2 working copies")
    if static_template and "BP-STATIC-SCREEN " not in body:
        raise RuntimeError("KlimaHaus still loading or results not drawn")
    if climate and (not proof.is_file() or not proof.stat().st_size):
        raise RuntimeError("Missing KlimaHaus window")
    if proof.exists() and not proof.stat().st_size:
        proof.unlink()
    if proof.exists():
        record["window_protocol"]=digest(proof)
        if "BP-X11-PNG "+record["window_protocol"] not in body:
            raise RuntimeError("Incomplete display image")
    lines=[line.strip() for line in body.splitlines() if line.startswith(("BP-","MATCH ","OK ·","KIONOV.building","Linux 7.","Ende ·"))]
    (out/"Pruefprotokoll.txt").write_text("\n".join(lines)+"\n",encoding="utf-8")
    record.update(done=time.time(),status="OK",log=digest(log))
    (out/"environment.json").write_text(json.dumps(record,indent=2))

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("folder")
    parser.add_argument("windows")
    parser.add_argument("--grat", action="store_true",help="Test against the verified local Grat system image, read-only")
    parser.add_argument("--package", action="store_true",help="Check both component starters and plan revisions inside an isolated Grat session")
    parser.add_argument("--package-dir", type=Path, help="Use Pakete.py --output from a separate build")
    parser.add_argument("--klimahaus",action="store_true",help="Render the portable Haus am Hof annual comparison")
    parser.add_argument("--compact-work",action="store_true",help="Compress only the new NTFS test directory on Windows")
    parser.add_argument("--ram-work",action="store_true",help="Use a compressed seed and tmpfs in the offline planning guest")
    parser.add_argument("--planning",action="store_true",help="Only the two synthetic static design studies in the isolated Arch guest")
    parser.add_argument("--planning-edge",action="store_true",help="Compare the flush edge design with its A.11 control")
    parser.add_argument("--planning-support",action="store_true",help="Compare the wall and threshold supports with the flush edge design")
    parser.add_argument("--planning-residential",action="store_true",help="Test detached copies of the packaged day and the local weather year")
    parser.add_argument("--planning-nature",action="store_true",help="Verify the synthetic Nature DXF helper with both local planning ZIPs and the VMC catalogue")
    parser.add_argument("--planning-wood",action="store_true",help="Also test the synthetic N3H quantities with a local CO2-Tool Wood 2.0")
    parser.add_argument("--planning-workbook",action="append",default=[],choices=IMPORT_GROUPS,
                        help="Separately recalculate original and returned XLSM files without project assignment")
    parser.add_argument("--planning-import",action="append",default=[],choices=IMPORT_GROUPS,
                        help="Also compare both official returns of this synthetic group in the planning guest")
    parser.add_argument("--planning-series",action="append",default=[],choices=SERIES_CASES,
                        help="Check synthetic three-file comparisons against KIONOV_KH_SERIES_REPORTS")
    parser.add_argument("--planning-copy",action="append",default=[],choices=COPY_GROUPS,
                        help="Recalculate verified Excel copies of synthetic projects using only the Linux app")
    parser.add_argument("--planning-copy-only",action="store_true",
                        help="Run the selected copy and return checks alone, without generating the two other planning dossiers")
    parser.add_argument("--planning-return-pair", action="store_true",
                        help="Calculate one A/B series together and verify the desktop comparison on X11")
    parser.add_argument("--planning-return-window",choices=("A","B"),
                        help="Render the direct file comparison for this variant of the first --planning-copy group")
    singles = [f"{k}-{v}" for k in COPY_GROUPS for v in copy_variants(k)]
    pairs = [f"{k}-AB" for k in SERIES_CASES if copy_variants(k) == "AB"]
    parser.add_argument("--grat-return-window", choices=singles+pairs,
                        help="Open a single or A/B return comparison in German and Italian under Grat")
    options=parser.parse_args()
    for part in (options.folder,options.windows):
        if not part.replace("-","").replace("_","").isalnum():raise ValueError("Invalid name")
    run(options.folder,options.windows,options.grat,options.package,options.klimahaus,options.package_dir,options.compact_work,options.planning,options.planning_import,options.planning_wood,options.planning_edge,options.planning_support,options.planning_residential,options.planning_workbook,options.planning_nature,options.ram_work,options.planning_copy,options.planning_return_window,options.grat_return_window,options.planning_copy_only,options.planning_series,options.planning_return_pair)
