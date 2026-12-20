from pathlib import Path, PurePosixPath
import sys, hashlib, subprocess, zipfile, json, os, re, tomllib
if not __debug__ or os.name != "nt":
    raise RuntimeError("Run on Windows with Python assertions enabled")
base=Path(__file__).resolve().parents[1]
if len(sys.argv)!=2 or not re.fullmatch(r"Windows-[a-zA-Z0-9_-]+",sys.argv[1]):
    raise ValueError("Supply a new local test ID such as Windows-08")
version=tomllib.loads((base/"Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
archive=base/"Pakete"/f"KIONOV.buildingphysics-{version}-Windows-x86_64.zip"
test=base/"Testlaeufe"/sys.argv[1]
test.mkdir(exist_ok=False)
root=test/"KIONOV.buildingphysics"
log=[f'Package {archive.name} · SHA-256 {hashlib.sha256(archive.read_bytes()).hexdigest()}']
with zipfile.ZipFile(archive) as z:
    for m in z.infolist():
        parts=PurePosixPath(m.filename).parts
        assert parts[0]=='KIONOV.buildingphysics' and '..' not in parts and not m.is_dir()
        dest=test/m.filename
        assert dest.resolve().is_relative_to(root.resolve())
        dest.parent.mkdir(parents=True,exist_ok=True)
        with dest.open('xb') as f:f.write(z.read(m))
for row in (root/'Pruefsummen.sha256').read_text(encoding="utf-8").splitlines():
    digest,name=row.split('  ',1)
    assert hashlib.sha256((root/name).read_bytes()).hexdigest()==digest
exe=root/'KIONOV-buildingphysics.exe'
assert hashlib.sha256(exe.read_bytes()).digest()==hashlib.sha256((base/exe.name).read_bytes()).digest()
log.append('Windows package · '+str(len(list(root.rglob('*'))))+' files and directories · all checksums verified')
env=os.environ.copy()
# Deliberately keep the external solver and the build toolchain out of this check.
env['KIONOV_BP_HOME']=str(test/'Lokal')
env['KIONOV_BP_SOLVER']=str(test/'no-extra-program.exe')
env['PATH']=os.environ['SystemRoot']+'\\system32;'+os.environ['SystemRoot']
def run(args,success=True):
    proc=subprocess.run([exe,*args],cwd=root,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,creationflags=subprocess.CREATE_NO_WINDOW,env=env,timeout=140)
    assert (proc.returncode==0)==success,(args,proc.stderr,(test/'Lokal'/'Fehler.txt').read_text(encoding='utf-8') if (test/'Lokal'/'Fehler.txt').is_file() else '')
    log.append(f'code={proc.returncode} expected={0 if success else "nonzero"} '+ ' '.join(args))
source='./Beispiel/Haus-am-Hof.kionovbp'
run([source,'--de','--export','../Neu-DE'])
run(['Beispiel/Haus-am-Hof-IT.kionovbp','--it','--export','../Neu-IT'])
for lang,stem in [('DE','Deutsch/Arbeitsbericht-DE'),('IT','Italiano/Relazione-IT')]:
    for ext in ['pdf','csv','json']:
        name=stem+'.'+ext
        assert (root/'Beispiel'/name).read_bytes()==(test/('Neu-'+lang)/Path(name).name).read_bytes()
    log.append(f'{lang} PDF, CSV and JSON match byte for byte')
run([source,'--de','--calculate','--save','../Neue Berechnung.kionovbp'])
opened=json.loads((test/'Neue Berechnung.kionovbp').read_bytes())['data']
old=json.loads((root/source).read_bytes())['data']
def numbers(s):
    return {(r['case'],r['zone'],r['result']['method']):r['result']['values'] for r in s['records']}
assert numbers(opened)==numbers(old)
log.append('All 10 internal results reproduced, 2 archived Hygro3D records kept')
before=hashlib.sha256((test/'Neue Berechnung.kionovbp').read_bytes()).hexdigest()
run([source,'--it','--save','../Neue Berechnung.kionovbp'],False)
assert hashlib.sha256((test/'Neue Berechnung.kionovbp').read_bytes()).hexdigest()==before
run([source,'--hygro','--save','../kein-solver.kionovbp'],False)
assert not (test/'kein-solver.kionovbp').exists()
env.pop('KIONOV_BP_SOLVER')
env.pop('KIONOV_BP_SOLVER_SHA256',None)
run(['--hygro','--save','../Solver64.kionovbp'])
s=json.loads((test/'Solver64.kionovbp').read_bytes())['data']
h=next(r['result']['values'] for r in s['records'] if r['result']['method']=='Hygro' and r['case']==s['selected'])
assert abs(h['result']['frames'][-1]['water_kg']-1.3961513882095717)<1e-8
worker=test/'Lokal'/'Solver'/h['solver']/'Hygro3D-64.exe'
assert hashlib.sha256(worker.read_bytes()).hexdigest()==h['solver']
log.append('Solver 64 integrated · no external program or compiler · reference storage reproduced')
run(['--joint-hygro','--save','../JointHAM.kionovbp','--export','../JointHAM'])
with (test/"JointHAM.kionovbp").open(encoding="utf-8") as stream:
    survey=json.load(stream)['data']['joint_runs'][0]
    readings=[q['status']['Done'] for q in survey['rows'] if 'Done' in q['status']]
    assert len(survey['rows'])==120 and len(readings)==12
    assert len({q['run'] for q in readings})==5
    assert all(abs(q['balance_kg'])<1e-6 and abs(q['balance_j'])<0.1 for q in readings)
    assert abs(max(q['rh'] for q in readings)-67.99237628641689)<1e-6
    assert abs(min(q['t'] for q in readings)-15.432498619967388)<1e-6
    print('BP-JOINT-HAM',len(readings),max(q['rh'] for q in readings),min(q['t'] for q in readings))
run(['../JointHAM.kionovbp','--it','--export','../JointIT'])
for loc,name in [('JointHAM','Anschlussfeuchte-DE.csv'),('JointIT','Umidita-nodi-IT.csv')]:
    assert len((test/loc/name).read_text(encoding="utf-8-sig").splitlines())==121
log.append('Junction HAM · 120 rows · 12 computed · 5 distinct cuts · exports DE and IT')
run(['--joint-hygro','--detail-example','--save','../Details.kionovbp','--export','../Details'])
run(['--joint-hygro','--balcony-example','--it','--save','../Balcony.kionovbp','--export','../Balcony'])
run(['--joint-hygro','--all-joints-example','--save','../Full.kionovbp','--export','../Full'])
run(['--joint-hygro','--installation-example','--save','../Installed.kionovbp','--export','../Installed'])
run(['../Installed.kionovbp','--it','--export','../InstalledIT'])
for loc,name in [('Installed','Wasserbilanz-DE.csv'),('InstalledIT','Bilancio-idrico-IT.csv')]:
    rows=(test/loc/name).read_text(encoding="utf-8").splitlines()
    assert len(rows)==121 and all(len(row.split(';'))==13 for row in rows)
    print("BP-POSE",loc,len(rows)-1)
run(['../Full.kionovbp','--it','--export','../FullIT'])
for loc,name in [('Full','Anschlussfeuchte-DE.csv'),('FullIT','Umidita-nodi-IT.csv')]:
    text=(test/loc/name).read_text(encoding="utf-8-sig")
    assert len(text.splitlines())==121
    terms=('Ersatzschwelle','Ersatzrahmen ohne Türblatt','Flachdach','einspringender Ecke','T-Stoß') if loc=='Full' else ('Soglia equivalente','Telaio equivalente senza anta','Tetto piano','angolo rientrante','Giunto a T ortogonale')
    assert [text.count(word) for word in terms]==[1,3,10,2,9]
from collections import Counter
for example in ("Details","Balcony","Full"):
    with open(test/(example+".kionovbp"),encoding="utf-8") as stream:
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
    log.append(f'{example} · {len(calculated)} · {dict(kinds)}')
invalid=(root/source).read_bytes().replace(b'Haus am Hof',b'Test am Hof',1)
assert invalid!=(root/source).read_bytes()
(test/'veraendert.kionovbp').write_bytes(invalid)
run(['../veraendert.kionovbp','--export','../keine-ausgabe'],False)
assert not (test/'keine-ausgabe').exists()
log.append('No overwrite, bad external override refused, modified project rejected')
for lang,starter,table in [('de','Bauteile.cmd','Bauteile-DE.csv'),('it','Elementi.cmd','Elementi-IT.csv')]:
    target=test/('Bauteile-'+lang)
    dest=test/('Neu-'+lang+'.kionovbp')
    expected=json.loads((root/'Beispiel/Bauteile.kionovbp').read_bytes())['data']
    r=subprocess.run(['cmd.exe','/d','/c',starter,'--calculate','--save',dest,'--export',target],cwd=root,env=env,capture_output=True,timeout=140)
    assert r.returncode==0,(starter,r.stderr)
    assert (target/table).is_file()
    new=json.loads(dest.read_bytes())['data']
    assert numbers(new)==numbers(expected)
    assert new['selected']==1 and len(new['records'])==10
    assert all(len(c['parts']['assignments'])==60 for c in new['project']['cases'])
    # Re-export the supplied example without recalculating it, so even the
    # run times and report identifiers have to survive the package exactly.
    mirror='Bauteile-Vergleich-'+lang
    run(['Beispiel/Bauteile.kionovbp','--'+lang,'--export','../'+mirror])
    original=root/'Beispiel/Bauteile'/('Deutsch' if lang=='de' else 'Italiano')
    assert len(list(original.iterdir()))==8
    assert (original/('Anschluesse-DE.csv' if lang=='de' else 'Nodi-IT.csv')).is_file()
    for p in original.iterdir():
        assert (test/mirror/p.name).read_bytes()==p.read_bytes(),p.name
        if p.suffix=='.csv' or p.name in ('Bauteilbibliothek.json','Libreria-elementi.json'):
            assert (target/p.name).read_bytes()==p.read_bytes(),p.name
    log.append(f'{starter} · 2 x 60 components, all 10 results and all 8 report files match · {table}')
log.append('OK')
(test/'Pruefprotokoll.txt').write_text('\n'.join(log)+'\n',encoding='utf-8')
print('\n'.join(log))
