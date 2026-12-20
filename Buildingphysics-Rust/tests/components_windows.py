"""Cross-check two synthetic .kplan revisions through the actual Windows entry points.
Only newly created files below Testlaeufe are written. No installed plan is edited.
"""
from pathlib import Path
import csv, hashlib, json, math, os, shutil, subprocess, sys
assert __debug__ and os.name == 'nt'
root=Path(__file__).resolve().parents[1]
install=Path(sys.argv[2]).resolve() if len(sys.argv)>2 else root
dest=(root/'Testlaeufe'/sys.argv[1]).resolve()
assert dest.is_relative_to((root/'Testlaeufe').resolve())
dest.mkdir()
env=dict(os.environ,KIONOV_BP_HOME=str(dest/'Data'))
reader=install/'KIONOV-PlanReader.exe'
bp=install/'KIONOV-buildingphysics.exe'

def run(*a,success=True):
    r=subprocess.run(a,cwd=install,capture_output=True,env=env,timeout=140)
    if (r.returncode==0)!=success:
        log=dest/'Data'/'Fehler.txt'
        raise RuntimeError((str(a),r.returncode,r.stderr,log.read_text('utf8') if log.exists() else ''))
def read(f):return json.loads(Path(f).read_bytes())
def sha(f):return hashlib.sha256(Path(f).read_bytes()).hexdigest()
def close(x,y):assert math.isclose(x,y,abs_tol=1e-8,rel_tol=0),(x,y)

def expected(source):
    products=source['parts']['products']
    selected=source['parts']['assignments']
    model=source['model']
    def descriptor(key):return products[selected[key]]
    def u(key):
        e=descriptor(key)
        p=e['part']
        if 'ud' in p:return p['ud']
        # Use the differences between adjacent strip widths, largest first.
        thresholds=sorted({0.,1.}|{l['parallel']['fraction'] for l in p['layers'] if 'parallel' in l},reverse=True)
        result=0.
        for right,left in zip(thresholds,thresholds[1:]):
            resistance=p['rsi']+p['rse']
            for layer in p['layers']:
                parallel=layer.get('parallel')
                material=parallel['material'] if parallel and parallel['fraction']>=right else layer['material']
                resistance+=layer['mm']/1000/e['materials'][material]['lambda']
            result+=(right-left)/resistance
        return result
    h=aw=hw=0.
    areas={}
    openings={}
    for f in model['faces']:
        if f['to'] is not None:continue
        k='W-'+str(f['wall'])
        net=f['gross']-sum(o['area'] for o in f['openings'])
        close(net,f['opaque'])
        areas[k]=areas.get(k,0)+net
        aw+=net
        hw+=net*u(k)
        for o in f['openings']:
            key=('F-' if o['kind']=='window' else 'T-')+str(o['id'])
            openings[key]=o['height']
            areas[key]=areas.get(key,0.)+o['area']
    h+=hw
    for k,height in openings.items():
        area=areas[k]
        if k.startswith('T-'):
            h+=area*u(k)
            continue
        w=descriptor(k)['part']['window']
        w0=area/height-w['frame_mm']*.002
        h0=height-w['frame_mm']*.002
        assert min(w0,h0)>0.
        glass=w0*h0
        h+=w.get('declared_uw',(glass*w['ug']+(area-glass)*w['uf']+2*(w0+h0)*w['edge_psi'])/area)*area
    for d in model['horizontal']:
        if d['junction'] or d['to'] is not None:continue
        k=('R-' if d['top'] else 'B-')+model['zones'][d['from']]['id']
        areas[k]=areas.get(k,0)+d['area']
        h+=d['area']*u(k)
    return hw/aw,h,areas

base=dest/'Modell'
run(reader,'--bp-components-test',base)
live=dest/'Mehrere Aufbauten.kplan'
records=[]
for n in [1,2]:
    reference=base/('A.kplan' if n==1 else 'Haus.kplan')
    shutil.copyfile(reference,live)
    digest=sha(live)
    json_file=base/f'R{n}.bp-plan.json'
    source=read(json_file)
    calc=read(base/f'R{n}-Heat.json')
    manual=read(base/f'R{n}-Analyse.json')
    assert manual['parts']==source['parts']
    assert calc['bound'] and calc['assigned']==len(source['parts']['assignments'])
    uw,h,area=expected(source)
    close(uw,calc['variants'][0]['u_w_m2k'])
    close(h,calc['variants'][0]['h_w_k'])
    file=dest/f'Stand{n}.kionovbp'
    report=dest/f'Export{n}'
    if n==1:
        run('cmd.exe','/d','/c','Plan-Suedtirol.cmd',live,'--de','--heat','--save',file,'--export',report)
    else:
        run(bp,dest/'Stand1.kionovbp','--it','--heat','--save',file,'--export',report)
    assert sha(live)==digest
    data=read(file)['data']
    assert data['link']['revision']==n
    project=data['project']
    assert all(c['parts']==source['parts'] for c in project['cases'])
    assert project['site']['region']=='Provincia autonoma di Bolzano'
    lang='DE' if n==1 else 'IT'
    stem='Arbeitsbericht-DE' if n==1 else 'Relazione-IT'
    table='Bauteile-DE' if n==1 else 'Elementi-IT'
    export=read(report/(stem+'.json'))
    assert export['approved'] is False
    # Compare every geometric line, including location, after CAD Y-down -> ENU.
    def signature(g,cad):
        assert not g['issues']
        def point(q): return tuple(round(x*(-1 if i==1 and cad else 1),6) for i,x in enumerate(q))
        return sorted((t['kind'],t['floor'],sorted(t['parts']),sorted(t['zones']),round(t['metres'],6),sorted((point(t['a']),point(t['b'])))) for t in g['lines'])
    actual=export['junctions']['graph']
    assert signature(source['junctions'],True)==signature(manual['junctions'],True)==signature(actual,False)
    assert len(actual['lines'])==120 and export['junctions']['open']==120
    assert len(project['cases'][0]['model']['shell']['levels'])==2
    with (report/('Anschluesse-DE.csv' if n==1 else 'Nodi-IT.csv')).open(encoding='utf-8-sig',newline='') as f:
        lines=list(csv.reader(f,delimiter=';'))[1:]
        assert len(lines)==120 and all(not row[5] and row[-1]=='false' for row in lines)
        assert any(row[8] for row in lines)
        print('Junctions', n, len(lines), 'FVM',sum(bool(row[8]) for row in lines))

    rows={q['key']:q for q in export['components']}
    assert set(rows)==set(source['parts']['assignments'])
    assert set(k for k,t in rows.items() if t['h'] is not None)==set(area)
    for k,a in area.items():close(a,rows[k]['area'])
    for record in data['records']:
        result=record['result']['values']
        close(uw,result['u']);close(h,result['h'])
        close(h,sum(t['h'] for t in result['components']))
    assert len(data['records'])==2 and len(export['calculations'])==2
    with (report/(table+'.csv')).open(encoding='utf-8-sig',newline='') as f:
        csv_rows=list(csv.reader(f,delimiter=';'))
        assert len(csv_rows)==len(rows)+1
        assert {r[0] for r in csv_rows[1:]}==set(rows)
    assert (report/(stem+'.pdf')).read_bytes().startswith(b'%PDF')
    for flag,path in [('Manual',base/f'R{n}-Analyse.json'),('Projection',json_file)]:
        other=dest/f'{flag}{n}.kionovbp'
        run(bp,'--plan-bz',path,'--heat','--save',other)
        alt=read(other)['data']
        assert all(c['parts']==source['parts'] for c in alt['project']['cases'])
        close(h,alt['records'][0]['result']['values']['h'])
    records.append(dict(revision=n,assignments=len(rows),external=len(area),u=uw,h=h,source_sha256=digest,language=lang))
assert records[0]['h']!=records[1]['h']
shutil.copyfile(base/'A.kplan',live)
run(bp,dest/'Stand2.kionovbp','--heat','--save',dest/'Ruecksprung.kionovbp',success=False)
assert not (dest/'Ruecksprung.kionovbp').exists()
result=dict(windows=sha(bp),plan=sha(reader),cases=records,rollback_blocked=True)
(dest/'Test.json').write_text(json.dumps(result,indent=2),'utf8')
print(json.dumps(result,indent=2))
