"""Reproduce the *old* synthetic transfer fixtures, never a new study.

These archived workbooks had incorrect example heights. Their exact original
inputs must be explicit in transfer regression tests. No production import,
calculation or new example calls this helper. Never infer offsets from a file.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

NAMES = {"network": "Netz", "electric": "Strom", "kwk": "KWK", "first": ""}
ELEVATION = "Objektdaten - dati dell'oggetto!G18"
NAME = "Allg. Daten - dati generali!E13"


def archive(exe, kind, src, dest, env=None):
    raw = src.read_bytes()
    data = json.loads(raw)["data"]
    p = data["project"]
    if not (p["uid"] == "DEMO-HUELLE-6" and p["sample"] and p["site"]["city"] == "Bolzano"
            and not data.get("link") and [c["name"] for c in p["cases"]] == ["A", "B"]):
        raise ValueError("Archived synthetic transfer studies only")
    if dest.exists() or dest.is_symlink() or src.resolve() == dest.resolve():
        raise FileExistsError(dest)
    variants = {}
    for c in p["cases"]:
        v = c["name"]
        cfg = c.get("kh_static")
        if kind == "first":
            if cfg:
                raise ValueError("Unexpected initial study")
            cfg = {"example": True, "fields": {}}
        elif not (cfg["example"] and cfg["fields"][NAME] == f"KIONOV Hof {NAMES[kind]} Solar {v}"):
            raise ValueError("Unexpected transfer fixture")
        fields = cfg["fields"]
        graun = v == "B" and kind in ("network", "electric")
        if graun:
            if fields.get(ELEVATION) != 1520 or fields.get(ELEVATION[:-3] + "I17") != 25:
                raise ValueError("Unexpected historical Graun fixture")
        elif ELEVATION in fields:
            raise ValueError("Only archived implicit heights are supported")
        else:
            fields[ELEVATION] = 262
        cfg.pop("reference", None)
        variants[v] = cfg
    preset = {"version": "1.3.7", "project": p["uid"], "variants": variants}
    with TemporaryDirectory(prefix="kh-archive-") as work:
        path = Path(work) / "old-inputs.json"
        path.write_text(json.dumps(preset, ensure_ascii=False), encoding="utf-8")
        subprocess.run([exe, src, "--kh-settings", path, "--save", dest], env=env, timeout=180, check=True)
    for c in json.loads(dest.read_bytes())["data"]["project"]["cases"]:
        result = c["kh_static"]
        assert not result.get("reference")
        assert result["fields"][ELEVATION] == variants[c["name"]]["fields"][ELEVATION]
    assert hashlib.sha256(raw).digest() == hashlib.sha256(src.read_bytes()).digest()
    print("BP-ARCHIVE", kind, "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("kind", choices=NAMES)
    parser.add_argument("study", type=Path)
    parser.add_argument("copy", type=Path)
    args = parser.parse_args()
    archive(args.exe.resolve(), args.kind, args.study, args.copy)
