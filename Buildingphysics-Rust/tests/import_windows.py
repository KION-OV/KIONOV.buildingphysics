from pathlib import Path
import hashlib, subprocess, json, os, sys, re
if not __debug__ or os.name != 'nt' or len(sys.argv)!=2 or not re.fullmatch(r'Import-[a-zA-Z0-9_-]+',sys.argv[1]):
    raise ValueError('Run on Windows without -O and with a new test id such as Import-08')
root=Path(__file__).resolve().parents[1]
exe=root/'KIONOV-buildingphysics.exe'
out=root/'Testlaeufe'/sys.argv[1]
out.mkdir(exist_ok=False)
env=os.environ.copy()
env['KIONOV_BP_HOME']=str(out/'Lokal')
env['KIONOV_BP_SOLVER']=str(out/'kein-solver.exe')
results=[]
def run(*args, expected=0):
    p=subprocess.run([exe,*args], cwd=out, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,timeout=140,creationflags=subprocess.CREATE_NO_WINDOW)
    assert p.returncode==expected,(p.returncode,(out/'Lokal/Fehler.txt').read_text(encoding="utf-8") if (out/'Lokal/Fehler.txt').is_file() else "")
def sha(f): return hashlib.sha256(f.read_bytes()).hexdigest()
for name,base in [('Haus-am-Hof.plan.json','Plan'),('Import-Pilot.json','Pilot')]:
    src=root/'fixtures'/name
    before=sha(src)
    inputs=json.loads(src.read_bytes())
    print(name, list(inputs)[:12])
    run(src,'--de','--save',base+'.kionovbp','--export',base+'-DE')
    data=json.loads((out/(base+'.kionovbp')).read_bytes())['data']
    assert not data['records'] and len(data['project']['cases'])==2
    m=data['project']['cases'][0]['model']
    assert len(m['zones'])==9 and m['revision']=='A'
    if base=='Plan':
        assert m['fingerprint']==inputs['model']['fingerprint']
        assert m['questions']==inputs['open_inputs']
        assert m['stale']==inputs.get('stale',False)
        assert len(m['faces'])==len(inputs['model']['faces'])
    run(base+'.kionovbp','--it','--export',base+'-IT')
    for lang in ['DE','IT']:
        report=json.loads(next((out/(base+'-'+lang)).glob('*.json')).read_bytes())
        assert not report['approved'] and not report['calculations']
        assert all(x['value'] is None for x in report['results'] if x['subject'] is not None)
    assert sha(src)==before
    results.append(f'{name} via EXE · 9 zones · {len(m["faces"])} faces · revision A · no prefilled simulations · DE + IT export · input SHA unchanged {before}')
    if base=='Plan':
        inputs['stale']=True
        (out/'alt.json').write_text(json.dumps(inputs,ensure_ascii=False),encoding='utf-8')
        run('alt.json','--save','alt.kionovbp')
        assert json.loads((out/'alt.kionovbp').read_bytes())['data']['project']['cases'][0]['model']['stale']
        run('alt.kionovbp','--calculate','--export','abgelehnt',expected=1)
        assert not (out/'abgelehnt').exists()
        results.append('Stale plan marked and dependent calculation refused · '+(out/'Lokal'/'Fehler.txt').read_text(encoding="utf-8").strip()[:130])
results.append("OK")
print('\n'.join(results))
(out/'Pruefprotokoll.txt').write_text('\n'.join(results)+'\n',encoding='utf-8')
