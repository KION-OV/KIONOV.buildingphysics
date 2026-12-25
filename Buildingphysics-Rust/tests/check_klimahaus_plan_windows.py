"""Exercise the installed Plan reader and the CLI on Windows and Linux with synthetic projects."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory


def load(path):
    return json.loads(path.read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def live(root, opt):
    suffix = '.exe' if os.name == 'nt' else ''
    exe = root / ('KIONOV-buildingphysics' + suffix)
    reader = root / ('KIONOV-PlanReader' + suffix)
    for src, dst in ((opt.app, exe), (opt.reader, reader)):
        shutil.copyfile(src, dst)
        if os.name != 'nt':
            dst.chmod(0o700)
        assert digest(src) == digest(dst)
    home = root / 'Data'
    env = dict(os.environ, KIONOV_BP_HOME=str(home))

    def run(*cmd, reject=False):
        result = subprocess.run(cmd, cwd=root, env=env, capture_output=True, timeout=240)
        if bool(result.returncode) != reject:
            log = home / 'Fehler.txt'
            raise RuntimeError((cmd, result.returncode, result.stderr, log.read_text('utf8') if log.exists() else ''))

    samples = root / 'Testprojekte'
    run(reader, '--bp-components-test', samples)
    source = samples / 'Haus.kplan'
    before = digest(source)
    bp = root / 'Aus Plan.kionovbp'
    run(exe, source, '--de', '--save', bp)
    record = load(bp)['data']
    case = record['project']['cases'][0]
    cad = case['model']['cad_source']
    assert cad['sha256'] == before
    revision = record['link']['base']['plan_inputs']['commit']
    assert cad['revision'] == revision and revision['number'] == record['link']['revision']
    assert all(c['model']['cad_source'] == cad for c in record['project']['cases'])
    assert Path(record['link']['path']) == source
    # A directly linked drawing and a projection of this exact revision
    # must yield the same geometry, including the storeys and stairs.
    snapshot = root / 'Haus.bp-plan.json'
    paired = root / 'Mit Analyse.kionovbp'
    run(reader, '--bp-snapshot', source, snapshot)
    run(exe, snapshot, '--kh-cad', source, '--it', '--save', paired)
    imported = load(paired)['data']['project']
    assert imported['uid'] == record['project']['uid']
    assert len(imported['cases']) == len(record['project']['cases'])
    for original, via in zip(record['project']['cases'], imported['cases']):
        assert original['name'] == via['name']
        assert original['model']['cad_source'] == via['kh_static']['cad']
        for key in ('faces', 'zones', 'floors'):
            if key in original['model']:
                assert original['model'][key] == via['model'][key], key
    assert digest(source) == before
    print('BP-PLAN-READER', revision['number'], len(imported['cases']), len(cad['house']['levels']), 'OK')
    levels = len(cad['house']['levels'])
    assert levels >= 2
    dest = root / 'Pläne'
    run(exe, bp, '--kh-plans', dest)
    assert digest(source) == before
    for target in sorted(dest.glob('V*/Modell.json')):
        inventory = load(target)
        assert inventory.get('cad_source') == before, (inventory.get('cad_source'), inventory['case'])
        drawings = sorted((target.parent / 'KIONOV.plan').glob('KH-02-*.json'))
        assert len(drawings) == len(inventory['floors'])
        for drawing in drawings:
            book = load(drawing)['cad_ng']
            assert len(book['house']['levels']) == levels
            assert len(book['house']['stairs']) == len(cad['house']['stairs'])
            assert len(book['rooms']['records']) == len(case['model']['zones'])
    assert list(dest.glob('V*/Modell.json'))
    print('KPLAN', record['link']['revision'], levels, len(case['model']['zones']), 'OK')
    # Build a native frozen snapshot from the same labelled Plan test
    # drawing. No existing linked project is opened for writing.
    model = load(dest / 'V01/KIONOV.plan/KH-02-0.json')
    book = model["cad_ng"]
    book["meta"]={"uid":cad["uid"]}
    house = book["house"]
    snapshots=[]
    z=house["datum"]["offset"]
    levels=house["levels"]
    def step(i):
        plate=levels[i+1]["plate"]
        return levels[i]["clear"]+plate["finish"]+plate["slab"]
    z-=sum(step(i) for i in range(house["datum"]["ground"]))
    for i,level in enumerate(levels):
        items=model["items"] if i==house["active"] else level["plan"]["items"]
        live=[v for v in items if v["kind"] in ("window","door","wall")]
        snapshots.append({"uid":f"storey/{i}","z":z,"doc":{"items":live},
                          "keys":{str(v["id"]):f"item/{v['id']}" for v in live}})
        if i+1<len(levels):
            z+=step(i)
    book["phases"]=snapshots
    state=root/"Bestand.json"
    state.write_text(json.dumps(model),"utf8")
    phase=root/"Bauphasen.json"
    phase.write_text(json.dumps({"project":record["project"]["uid"],"version":"1.3.7",
                                 "variants":{case["name"]:{"phase":{}}}}),"utf8")
    work=root/"Bestand.kionovbp"
    run(exe,bp,"--kh-cad",state,"--kh-settings",phase,"--save",work)
    plans=root/"Phasen"
    run(exe,work,"--kh-plans",plans)
    measured=load(plans/"V01/Bauphasen/Bilanz.json")
    assert measured["source"]["variant"] is None
    assert measured["before"]["wall_m3"] > 0
    assert not any(v["stage"]!="keep" for v in measured["positions"])
    snapshots[0]["keys"].clear()
    state.write_text(json.dumps(model),"utf8")
    failure=root/"Falsch.kionovbp"
    run(exe,bp,"--kh-cad",state,"--kh-settings",phase,"--save",failure,reject=True)
    assert not failure.exists() and digest(source)==before
    print("Native phase snapshot verified, missing keys rejected")
    if opt.study:
        out = root / 'Pilot.kionovbp'
        data = load(opt.study)['data']['project']['cases']
        run(exe, opt.study.resolve(), '--kh-cad', opt.plan.resolve(), '--save', out)
        assert data == load(out)['data']['project']['cases']
        for field in ('uid', 'stairs', 'missing'):
            part = load(opt.plan)
            book = part['cad_ng']
            if field == 'uid':
                book['meta']['uid'] = 'another-project'
            if field == 'stairs':
                book['house']['stairs'][0]['width'] += 0.1
            if field == 'missing':
                del book['house']['levels']
            test = root / f'{field}.json'
            test.write_text(json.dumps(part), 'utf8')
            rejected = test.with_suffix('.kionovbp')
            run(exe, opt.study.resolve(), '--kh-cad', test, '--save', rejected, reject=True)
            assert not rejected.exists()
        print('PILOT plan linked, comparison unchanged, 3 incorrect plans rejected')
    if opt.revisions:
        assert opt.study
        # Reviewed edit, original and a round trip through the real native kernel.
        # Only the encoding changes. The model review and committed variant match.
        for i, name in enumerate(("A","B"), 1):
            folder = opt.revisions.resolve()
            files = [folder / f"P{i:02}.kplan", folder / f"P{i:02}.json"]
            before = list(map(digest, files))
            reports, models = [], []
            for n, file in enumerate(files):
                report = root / f"{name}-{n}-Vergleich.json"
                result = root / f"{name}-{n}-Plan.kionovbp"
                run(exe, opt.study.resolve(), "--kh-plan-preview", name, file, report)
                info = load(report)
                assert info.pop("sha256") == before[n]
                assert len(info["changes"])==5 and len(info["rooms"])==1
                reports.append(info)
                run(exe, opt.study.resolve(), "--kh-plan-return", name, file, "--save", result)
                data = load(result)["data"]["project"]["cases"]
                assert data[2-i] == load(opt.study)["data"]["project"]["cases"][2-i]
                assert "reference" not in data[i-1]["kh_static"]
                models.append(data)
                stale = root / f"{name}-{n}-Alt.json"
                run(exe, result, "--kh-plan-preview", name, file, stale, reject=True)
                assert not stale.exists()
            assert models[0] == models[1] and reports[0] == reports[1]
            assert list(map(digest, files)) == before
            wrong = root / f"{name}-Falsch.json"
            run(exe, opt.study.resolve(), "--kh-plan-preview", "B" if i==1 else "A", files[0], wrong, reject=True)
            assert not wrong.exists()
            print("BP-KPLAN-RETURN", name, len(reports[0]["changes"]), len(reports[0]["rooms"]))


if __name__ == '__main__':
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument('--app', type=Path, default=Path('target/release/kionov-buildingphysics.exe' if os.name == 'nt' else 'Linux/KIONOV-buildingphysics'))
    args.add_argument('--reader', type=Path, default=Path('KIONOV-PlanReader.exe' if os.name == 'nt' else 'Linux/KIONOV-PlanReader'))
    args.add_argument('--study', type=Path, help='Haus am Hof study from klimahaus_jahr')
    args.add_argument('--plan', type=Path, help='Matching PLAN JSON for the optional study')
    args.add_argument('--output', type=Path, help='New directory for retaining test output')
    args.add_argument('--revisions', type=Path, help='KPLAN and JSON pairs from check_klimahaus_plan_return for both edited variants')
    opt = args.parse_args()
    if bool(opt.study) != bool(opt.plan):
        args.error('--study and --plan must be provided together')
    if opt.revisions and not opt.study:
        args.error('--revisions requires --study and --plan')
    if opt.output:
        opt.output.mkdir(parents=True)
        live(opt.output.resolve(), opt)
    else:
        with TemporaryDirectory(prefix='kh-kplan-') as name:
            live(Path(name).resolve(), opt)
