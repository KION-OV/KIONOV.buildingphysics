import csv,json,hashlib,subprocess,sys
from pathlib import Path
assert __debug__
root=Path(__file__).resolve().parents[1]
folder=root/'Testlaeufe'/sys.argv[1]
folder.mkdir()
project=root/'Beispiel/Haus-am-Hof.kionovbp'
exe=root/'Akustikvergleich.exe'
sha=hashlib.sha256(project.read_bytes()).hexdigest()
raw=json.loads(project.read_bytes())['data']
zone=raw['project']['cases'][0]['model']['zones'][3]['id']
cols='kind,source,setup,project_sha256,case,zone,hz,quantity,unit,value,uncertainty'.split(',')
rows=[['synthetic','Test only','500Hz',sha,'A',zone,500,q,'s' if q=='T30' else 'dB',val,0.1] for q,val in [('T30',0.66),('L_air',60),('L_solid',45),('D',35),('L_plant',65),('L_indoor',40)]]
def trial(name,lines,ok=False):
 source=folder/(name+'.csv')
 dest=folder/(name+'-diff.csv')
 with source.open('w',newline='',encoding='utf8') as f:
  w=csv.writer(f);w.writerow(cols);w.writerows(lines)
 cmd=[exe,project,source,dest]
 def run():return subprocess.run(cmd,capture_output=True,timeout=10)
 r=run()
 assert (r.returncode==0)==ok and dest.exists()==ok,(name,r.stderr)
 if ok:
  before=dest.read_bytes()
  assert run().returncode and dest.read_bytes()==before
  result=list(csv.DictReader(dest.open(encoding='utf8')))
  assert len(result)==len(lines)
  for line in result:
   assert line['approved']=='false' and abs(float(line['model_minus_observed'])-float(line['model'])+float(line['observed']))<1e-8
 print(name, 'OK')
trial('synthetic',rows,True)
trial('duplicate',[rows[0],rows[0]])
for j,key in [(0,'measurement'),(3,'wrong'),(5,'missing'),(8,'dB'),(7,'bad')]:
 row=rows[0].copy();row[j]=key
 trial('rejected-'+str(j),[row])
(folder/'OK.txt').write_text('Six synthetic observations. Rejected duplicate, sample as measurement, wrong project, zone, unit, unknown quantity and overwrite. OK','utf8')
