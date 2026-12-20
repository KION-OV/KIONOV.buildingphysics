"""Exercise the actual application with a synthetic CAD contract fixture."""
import os,sys,subprocess,json,hashlib,copy
from pathlib import Path
assert __debug__
root=Path(__file__).resolve().parents[1]
exe=root/("KIONOV-buildingphysics.exe" if os.name=="nt" else "Linux/KIONOV-buildingphysics")
out=root/"Testlaeufe"/sys.argv[1]
out.mkdir()
env=dict(os.environ,KIONOV_BP_HOME=str(out/"Local"))
def encode(data):return json.dumps(data,ensure_ascii=False,separators=(',',':')).encode()
def digest(data):return hashlib.sha256(encode(data)).hexdigest()
def run(source,*args,ok=True):
 before=source.read_bytes()
 r=subprocess.run([exe,source,'--plan-bz',*args],cwd=out,env=env,timeout=60)
 assert (r.returncode==0)==ok,(args,(out/'Local/Fehler.txt').read_text('utf8'))
 assert source.read_bytes()==before
def group(fields):return dict(source="Synthetisch / Sintetico",version="1",values=[dict(name=k,unit=u,number=v) for k,u,v in fields])
model=json.loads((root/'fixtures/Haus-am-Hof.plan.json').read_bytes())['model']
for z in model['zones']:
 for k in ['axes','contour']:
  for pt in z.get(k,[]):pt['y']*=-1
for f in model['faces']:
 for pt in [f['a'],f['b'],f['outward']]:pt['y']*=-1
 for o in f['openings']:
  for pt in [o['a'],o['b']]:pt['y']*=-1
groups=[group([]) for _ in range(5)]
unit='W/(m²K)'
groups[0]=group([('Dämmstoff λ','W/(m·K)',0.04),('Restwiderstand inkl. Übergänge','m²K/W',0.6),('Dämmung A','mm',80.),('Dämmung B','mm',160.),('U Fenster',unit,0.93),('U Tür',unit,1.14),('U Boden',unit,0.21),('U Dach',unit,0.16)])
groups[3]=group([('Breite N','°',46.51),('Länge E','°',11.34),('Nord ab Planoben rechtsherum','°',30.),('Ortzeit inkl. Sommerzeit','h',14.),('Minute','min',30.),('Versatz zu UTC','h',2.),('Höhe Vergleichsstab','m',3.)])
for idx in (1,2,4):groups[idx].update(source='',version='')
date='2026-09-21'
schema='KIONOV.plan Studie 1'
data=dict(schema=schema,method='X rechts, Y unten, Z oben. Synthetischer Vertragstest',model=model,stale=False,face_azimuth_deg=[(f['plan_angle_deg']-30)%360 for f in model['faces']],open_inputs=['Nutzung','Klima','Netz'],inputs=dict(groups=groups,date=date,model_hash=model['fingerprint'],inputs_hash=digest([schema,groups,date])))
src=out/'Muster-Plan.json'
src.write_bytes(encode(data))
run(src,'--save','Plan.kionovbp','--export','DE')
run(src,'--it','--export','IT')
study=json.loads((out/'Plan.kionovbp').read_bytes())['data']
p=study['project']
assert not study['records'] and p['site']['country']=='IT' and p['site']['region']=='Provincia autonoma di Bolzano' and not p['site']['city']
assert p['site']['lat']==46.51 and p['site']['lon']==11.34 and p['site']['north']==30 and p['site']['oriented'] and p['site']['utc_offset']==2
assert p['plan_inputs']['groups']==groups and p['source']==hashlib.sha256(src.read_bytes()).hexdigest()
for c in p['cases']:
 assert c['optics']['day']==264 and c['optics']['hour']==14.5
 assert [c['fabric'][k] for k in ('uw','door_u','floor_u','roof_u')]==[0.93,1.14,0.21,0.16]
 assert len(c['model']['zones'])==9 and len(c['model']['faces'])==35
 assert c['model']['faces'][0]['outward']['y']==-1
for lang in ('DE','IT'):
 assert not json.loads(next((out/lang).glob('*.json')).read_bytes())['approved']
for label in ['stale','hash','unit','angle']:
 test=copy.deepcopy(data)
 if label=='stale':test['stale']=True
 if label=='hash':test['inputs']['groups'][0]['values'][4]['number']=2.3
 if label=='unit':
  test['inputs']['groups'][0]['values'][4]['unit']='W/K'
  test['inputs']['inputs_hash']=digest([schema,test['inputs']['groups'],date])
 if label=='angle':test['face_azimuth_deg'][0]=89.
 bad=out/(label+'.json');bad.write_bytes(encode(test))
 run(bad,'--save','rejected.kionovbp',ok=False)
 assert not (out/'rejected.kionovbp').exists()
subprocess.run([exe,out/'Plan.kionovbp','--export','Reopen'],cwd=out,env=env,check=True)
(out/'OK.txt').write_text('Synthetic plan contract, 9 zones, 35 faces, Y reflection, 30 degree north, four U values, date, time, sources, DE IT, reopen, stale, hash, unit, azimuth, no approval. OK','utf8')
print('OK')
