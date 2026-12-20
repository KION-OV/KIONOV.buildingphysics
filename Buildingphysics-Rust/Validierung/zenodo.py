import zipfile,xml.etree.ElementTree as ET,sys
sys.stdout.reconfigure(encoding='utf8')
def sheets(p):
 z=zipfile.ZipFile(p)
 def xml(n):return ET.fromstring(z.read('xl/'+n+'.xml'))
 ss=[''.join(t.itertext()) for t in xml('sharedStrings')]
 for n,s in enumerate(xml('workbook').findall('.//{*}sheet'),1):
  data={}
  for c in xml('worksheets/sheet%d'%n).iterfind('.//{*}c'):
   v=c.findtext('{*}v')
   if v:data[c.get('r')]=ss[int(v)] if c.get('t')=='s' else v
  yield s.get('name'),data

from pathlib import Path
import math,hashlib,csv
root=Path(__file__).resolve().parent
# Verify the complete download before replacing either CSV extract.
originals = {
 "Zenodo-18846230/Ruido_Aereo_10140_M01.xlsx": "4b6a8c10b2a38da2284383ca97c7deae773cdc790c6b712e9a56495123cf1db0",
 "Zenodo-18846230/Ruido_Aereo_10140_M02.xlsx": "6992e59a7f45f41e0f532c7126d632806215ffee3c1ac2b1e5f99c75e2c85f5a",
 "Zenodo-23312556/Nikolauskapelle_Source1_Results_20260205.xlsx": "7535f3599766b5b1a96ea95e13ccc2ccfe497427a2ad5ffa27ade7e061497af8",
 "Zenodo-23312556/Nikolauskapelle-Source2_Results_20260205.xlsx": "315d1a2d98366faa51066d80f4c8b2a335ffc500754d90a6137fe39a9f13272c",
 "Zenodo-23312556/Nikolauskapelle_Source3_Results_20260205.xlsx": "e8faf3f4ccacdf9481cde7f177bddd36158d894ad5fb4b71ab39ca95b8a278c9",
}
for name,digest in originals.items():
 path=root/name
 if not path.is_file():
  sys.exit(f"Missing {name}. See Validierung/README.md for the original data.")
 if path.is_symlink() or hashlib.sha256(path.read_bytes()).hexdigest()!=digest:
  sys.exit(f"Unexpected SHA-256 or symbolic link for {name}.")
rows=[]
for i in (1,2):
 p=root/'Zenodo-18846230'/f'Ruido_Aereo_10140_M0{i}.xlsx'
 d=dict(sheets(p))['R']
 for j in range(17,38):
  hz,l1,l2,tr,area,r=[float(d[k+str(j)]) for k in 'AEJLMO']
  size=float(d['K3'])
  if abs(l1-l2+10*math.log10(size/area)-r)>1e-8:raise ValueError(j)
  rows.append([i,int(hz),l1,l2,tr,size,area,r])
with (root/'Labor.csv').open('w',encoding='utf8',newline='') as f:
 w=csv.writer(f);w.writerow(['series','third_hz','L1_db','L2_db','TR_s','S_m2','A_m2','R_db']);w.writerows(rows)
diff=[b[-1]-a[-1] for a,b in zip(rows[:21],rows[21:])]
print('mean absolute difference',sum(map(abs,diff))/len(diff),'largest',max(map(abs,diff)),rows[max(range(21),key=lambda j:abs(diff[j]))][1])

def aachen():
 import re,statistics
 paths=sorted(root/name for name in originals if name.startswith('Zenodo-23312556/'))
 values=[]
 for file in paths:
  data=dict(sheets(file))['Parameters']
  assert data['CP2']=='T30 (s)'
  cols={int(float(v)):k[:-1] for k,v in data.items() if re.fullmatch(r'(C[P-Z]|D[A-P])3',k) and v.isnumeric()}
  for key,label in data.items():
   if not re.fullmatch('B[0-9]+',key) or int(key[1:])<4:continue
   n=key[1:]
   for freq in [125,250,500,1000,2000,4000]:
    v=data.get(cols[freq]+n)
    if not v or v.startswith('#'):continue
    t=float(v)
    if math.isfinite(t) and t>0:values.append([file.name,n,label,freq,t])
 with (root/'Aachen.csv').open('w',encoding='utf8',newline='') as f:
  w=csv.writer(f);w.writerow(['source_file','excel_row','description','third_hz','T30_s']);w.writerows(values)
 for freq in sorted(set(x[-2] for x in values)):
  v=[x[-1] for x in values if x[-2]==freq]
  print(freq,len(v),min(v),statistics.median(v),max(v))
aachen()
