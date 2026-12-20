"""Compare every saved junction field of a Windows package test with solver 64."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

PIN = "74e12a189591a5723b7f75e8019e259d2a3a547f59b987d94d72f25781daf859"
if not __debug__ or os.name != "nt":
    raise RuntimeError("Run on Windows with assertions enabled")
exe = Path(os.environ["KIONOV_BP_REFERENCE_64"]).resolve(strict=True)
assert hashlib.sha256(exe.read_bytes()).hexdigest() == PIN
test = Path(sys.argv[1]).resolve(strict=True)
case = sys.argv[2] if len(sys.argv)>2 else "JointHAM"
expected = {"JointHAM":5,"Details":25,"Balcony":9,"Full":36,"Installed":42}[case]
survey = json.loads((test / (case+".kionovbp")).read_bytes())["data"]["joint_runs"][0]
runs = {q["status"]["Done"]["run"]: q["status"]["Done"]["digest"]
        for q in survey["rows"] if "Done" in q["status"]}
assert len(runs) == expected
cells = 0
for name, digest in runs.items():
    folder = test / "Lokal" / "Laeufe" / name
    assert folder.resolve().parent == test / "Lokal" / "Laeufe"
    raw = (folder / "result.json").read_bytes()
    assert hashlib.sha256(raw).hexdigest() == digest
    app = json.loads(raw)
    with tempfile.TemporaryDirectory(dir=test) as scratch:
        tmp = Path(scratch)
        for f in ("weather.csv", "project.hygro.json"):
            (tmp / f).write_bytes((folder / "input" / f).read_bytes())
        subprocess.run([exe, "--run", "project.hygro.json", "comparison.json"],
                       cwd=tmp, check=True, timeout=180, creationflags=subprocess.CREATE_NO_WINDOW)
        ref = json.loads((tmp / "comparison.json").read_bytes())
    for key in ("frames", "water_balance_kg", "heat_balance_j", "boundary_totals",
                "accepted_steps", "weather_hours", "outdoor_area_m2", "curve_overshoot_kg_m3"):
        assert ref[key] == app[key], (name, key)
    cells += sum(v is not None for f in app["frames"] for v in f["fields"])
print(f"{len(runs)} sections, {cells} cell samples, fields and balances identical")
