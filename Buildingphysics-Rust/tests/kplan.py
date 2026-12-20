"""Exercise the actual reader and application on local CAD copies only."""
import subprocess,sys,hashlib,os,json,shutil
from pathlib import Path
assert __debug__
root=Path(__file__).resolve().parents[1]
out=root/'Testlaeufe'/sys.argv[1]
out.mkdir()
exe=root/'KIONOV-buildingphysics.exe'
env=dict(os.environ,KIONOV_BP_HOME=str(out/'Local'))
def run(*args,ok=True):
 p=subprocess.run([exe,*args],cwd=out,env=env,timeout=60)
 assert (p.returncode==0)==ok,(args,(out/'Local/Fehler.txt').read_text('utf8'))
def read(f):return json.loads((out/f).read_bytes())['data']
def window(data):
 o=next(o for f in data['project']['cases'][0]['model']['faces'] for o in f['openings'] if o['id']==21)
 return round(o['area']/o['height'],4)
a,b=map(Path,sys.argv[2:4]);src=out/'Haus.kplan'
shutil.copyfile(a,src)
sha=hashlib.sha256(src.read_bytes()).digest()
run(src,'--plan-bz','--save','A.kionovbp')
assert hashlib.sha256(src.read_bytes()).digest()==sha
old=read('A.kionovbp')
run('A.kionovbp','--save','unveraendert.kionovbp')
assert old==read('unveraendert.kionovbp')
shutil.copyfile(b,src)
sha=hashlib.sha256(src.read_bytes()).digest()
run('A.kionovbp','--save','B.kionovbp','--export','Report')
new=read('B.kionovbp')
assert new['project']['site']['region']=='Provincia autonoma di Bolzano'
assert old['link']['revision']<new['link']['revision']
assert abs(abs(window(new)-window(old))-0.2)<1e-5
assert hashlib.sha256(src.read_bytes()).digest()==sha
shutil.copyfile(a,src)
run('B.kionovbp','--export','obsolete',ok=False)
assert not (out/'obsolete').exists()
src.rename(out/'Missing.kplan')
run('A.kionovbp','--export','missing',ok=False)
assert not (out/'missing').exists()
shutil.copyfile(b,src)
run('A.kionovbp','--save','recovered.kionovbp')
assert new==read('recovered.kionovbp')
log=f"Plan revision {old['link']['revision']} -> {new['link']['revision']}, F-21 {window(old)} -> {window(new)} m, BZ, SHA unchanged, rollback + missing rejected, recovered. OK"
print(log);(out/'OK.txt').write_text(log,'utf8')
