"""Run the public Linux build from a trusted release tarball, without developer tools."""

from hashlib import sha256
import json
import math
import os
from pathlib import Path, PurePosixPath
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

APP = "KIONOV-buildingphysics"
FOLDER = "KIONOV.buildingphysics"


def unpack(archive, target):
    """Only extract regular files in the release tree. Recompute the full manifest."""
    actual = {}
    root = target / FOLDER
    with tarfile.open(archive, mode="r:gz") as reader:
        for entry in reader:
            name = PurePosixPath(entry.name)
            assert entry.isfile() and name.as_posix() == entry.name and ".." not in name.parts
            assert len(name.parts) > 1 and name.parts[0] == FOLDER
            relative = name.relative_to(FOLDER).as_posix()
            assert relative not in actual
            assert "planreader" not in relative.lower() and "planwriter" not in relative.lower()
            assert name.suffix.lower() not in (".xlsm", ".xlsx", ".kplan", ".exe")
            executable = relative == APP or name.suffix == ".sh"
            assert entry.mode == (0o755 if executable else 0o644)
            path = root / relative
            path.parent.mkdir(exist_ok=True, parents=True)
            data = reader.extractfile(entry).read()
            with path.open("xb") as output:
                output.write(data)
            path.chmod(entry.mode)
            actual[relative] = sha256(data).hexdigest()
    actual.pop("Pruefsummen.sha256")
    manifest = "".join(f"{h}  {n}\n" for n, h in sorted(actual.items()))
    assert (root / "Pruefsummen.sha256").read_bytes() == manifest.encode()
    assert (root / (APP + ".sha256")).read_bytes() == f"{actual[APP]}  {APP}\n".encode()
    for name in ("LICENSE", "Licenses/Cargo.txt", "Licenses/Rust.html", "SOURCE.txt"):
        assert (root / name).stat().st_size
    print("BP-PACKAGE-LINUX", len(actual) + 1, actual[APP], flush=True)
    return root


def read(path):
    return json.loads(path.read_bytes())["data"]


def results(study):
    return {
        (r["case"], r["zone"], r["result"]["method"]): r["result"]["values"]
        for r in study["records"] if r["result"]["method"] != "Hygro"
    }


def compare(a, b):
    if isinstance(a, list):
        assert isinstance(b, list) and len(a) == len(b)
        for x, y in zip(a, b):
            compare(x, y)
    elif isinstance(a, dict):
        assert isinstance(b, dict) and a.keys() == b.keys()
        for key in a:
            compare(a[key], b[key])
    elif type(a) in (float, int):
        assert type(b) in (float, int) and math.isfinite(a) and math.isfinite(b)
        assert abs(a - b) < 1e-6 * max(1, abs(a), abs(b)), (a, b)
    else:
        assert type(a) is type(b) and a == b


def check(archive):
    with TemporaryDirectory(prefix="bp public ") as folder:
        work = Path(folder)
        root = unpack(archive, work)
        env = {
            "PATH": "/usr/bin:/bin", "HOME": str(work), "XDG_DATA_HOME": str(work / "Data"),
            "LC_ALL": "C.UTF-8",
        }

        def run(script, *args, ok=True):
            proc = subprocess.run(
                ["sh", root / script, *args], cwd=work, env=env,
                stdin=subprocess.DEVNULL, capture_output=True, timeout=360,
            )
            assert (proc.returncode == 0) == ok, (script, args, proc.returncode, proc.stderr[-500:])
            return proc.stdout

        version = run("Start.sh", "--version").strip()
        assert version and b"buildingphysics" in version.lower(), version
        assert version == (root / "SOURCE.txt").read_bytes().split(b" / ", 1)[0], version
        original = results(read(root / "Beispiel/Bauteile.kionovbp"))
        assert len(original) == 10
        for starter, table in (("Bauteile.sh", "Bauteile-DE.csv"), ("Elementi.sh", "Elementi-IT.csv")):
            dest = work / (starter + ".kionovbp")
            exports = work / (starter + " exports")
            run(starter, "--calculate", "--save", dest, "--export", exports)
            assert (exports / table).stat().st_size
            saved = read(dest)
            assert saved["selected"] == 1 and len(saved["project"]["cases"]) == 2
            assert all(len(c["parts"]["assignments"]) == 60 for c in saved["project"]["cases"])
            compare(original, results(saved))
            before = sha256(dest.read_bytes()).digest()
            run("Start.sh", dest, "--save", dest, ok=False)
            assert sha256(dest.read_bytes()).digest() == before
            print("BP-PACKAGE-STARTER", starter, len(original), "OK", flush=True)

        study = work / "House.kionovbp"
        example = root / "Beispiel/Haus-am-Hof.kionovbp"
        run("Start.sh", example, "--calculate", "--save", study)
        compare(results(read(example)), results(read(study)))
        out = work / "Solver64.kionovbp"
        run("Start.sh", "--hygro", "--save", out)
        solved = read(out)
        h = next(r["result"]["values"] for r in solved["records"]
                 if r["result"]["method"] == "Hygro" and r["case"] == solved["selected"])
        assert abs(h["result"]["frames"][-1]["water_kg"] - 1.3961513882095717) < 1e-7
        solver = work / "Data/KIONOV/buildingphysics/Solver" / h["solver"] / "hygro3d-64"
        assert sha256(solver.read_bytes()).hexdigest() == h["solver"]
        print("BP-PACKAGE-SOLVER", h["solver"], "OK", flush=True)
        print("BP-PACKAGE-LINUX-OK", version.decode(), flush=True)


if __name__ == "__main__":
    if not __debug__ or sys.platform != "linux" or len(sys.argv) != 2:
        raise SystemExit("Run python3 -B tests/paket_linux.py path/to/release.tar.gz on Linux")
    check(Path(sys.argv[1]).resolve(strict=True))
