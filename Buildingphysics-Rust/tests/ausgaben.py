"""Read-only end-to-end checks for the local DE/IT deliverables (pypdf)."""
from pathlib import Path
import csv
import hashlib
import io
import json
import math
import re
import struct
import sys
import tomllib
from urllib.parse import unquote, urlsplit
from pypdf import PdfReader

ROOT=Path(__file__).resolve().parents[1]
NAME=tomllib.loads((ROOT/'Cargo.toml').read_text(encoding="utf-8"))["package"]["version"]


def read(name):
    file=ROOT/name
    assert file.resolve().is_relative_to(ROOT) and file.is_file(), name
    return file.read_bytes()


def sha(name):
    return hashlib.sha256(read(name)).hexdigest()


def validate_report(lang):
    italian=lang=='It'
    folder='Italiano/Relazione-IT' if italian else 'Deutsch/Arbeitsbericht-DE'
    edition='-IT' if italian else ''
    file=f"Beispiel/Haus-am-Hof{edition}.kionovbp"
    saved=read(file)
    model=json.loads(saved)
    data=model["data"]
    assert hashlib.sha256(saved.split(b'"data":',1)[1][:-1]).hexdigest()==model["sha256"]
    assert data["lang"]==lang
    assert len(data["records"])==12 and data["selected"]==1 and data["opening"]==21
    results={ (r["case"],r["result"]["method"]):r["result"]["values"] for r in data["records"] }
    assert len(results)==12
    for case in range(2):
        run=results[(case,"Hygro")]
        record=run["result"]
        shape=tuple(len(a)-1 for a in record["project"]["axes"])
        assert shape==(12,6,[1,4][case])
        assert record["weather_hours"]==24 and len(record["frames"])==9
        assert record["accepted_steps"]>=48
        assert all(len(frame["fields"])==math.prod(shape) for frame in record["frames"])
        assert abs(record["water_balance_kg"])<1e-6 and abs(record["heat_balance_j"])<0.1
        print(lang,'AB'[case],'Hygro3D',shape,'water',record["frames"][-1]["water_kg"],'kg',record["accepted_steps"],'steps')
    base='Beispiel/'+folder
    report=json.loads(read(base+'.json'))
    assert report['language']==lang and report['version']==NAME and report['approved'] is False
    assert report['calculations']==data['records']
    assert len(report["package"]["subjects"])==13 and report["package"]["code"]=="IT"
    rows=list(csv.reader(io.StringIO(read(base+'.csv').decode('utf-8-sig')),delimiter=';'))
    assert len(rows)==len(report['results'])+1==len(report['comparison'])+1
    assert rows[1][2:5]==['3,00','3,30','0,30'] and rows[2][2:5]==['22,80','22,50','-0,30']
    for row,ref,new in zip(rows[1:],report["comparison"],report["results"]):
        assert row[0]==new["name"] and row[1]==new['unit'] and row[-3:]==['IT',NAME,'Aperta' if italian else 'Offen']
        for field,metric in zip(row[2:4],(ref,new)):
            assert abs(float(field.replace(',','.'))-metric["value"])<=0.50001*10**(-metric['precision'])
    pages=PdfReader(io.BytesIO(read(base+'.pdf'))).pages
    assert len(pages)==3
    lines=[page.extract_text() for page in pages]
    full='\n'.join(lines)
    assert all(('Non validato' if italian else 'Nicht validiert') in s for s in lines)
    assert '…' not in full
    assert full.count('Non disponibile' if italian else 'Gesperrt')==13
    assert 'F-21' in full and 'Hygro3D' in full and '3,30' in full and '24 h' in full
    assert '\n. ' not in full and '\nn JSON' not in full
    assert all(abs(float(p.mediabox.width)-595)<1 and abs(float(p.mediabox.height)-842)<1 for p in pages)
    assert all(p.get('/Resources') is not None for p in pages)
    print(lang,len(rows)-1,"metrics, all CSV and JSON data agree, selectable PDF, 3 pages, 13 topics open")
    return data,report


def check_components(folder="Beispiel"):
    """Read back the stand-alone multilayer example in both languages."""
    base=Path(folder)
    saved=read(base/'Bauteile.kionovbp')
    doc=json.loads(saved)
    assert hashlib.sha256(saved.split(b'"data":',1)[1][:-1]).hexdigest()==doc["sha256"]
    s=doc["data"]
    assert s["selected"]==1 and len(s["records"])==10
    assert not s.get("link")
    a,b=[case["parts"] for case in s["project"]["cases"]]
    assert len(b["assignments"])==len(a["assignments"])==60
    assert len({v for k,v in b["assignments"].items() if k.startswith("W-")})==4
    books=b["products"]
    assert len(books)==14
    for language,report,cat,elements,layers,bands in [
        ("Deutsch","Arbeitsbericht-DE","Bauteilbibliothek","Bauteile-DE","Schichten-DE","Schallwerte-DE"),
        ("Italiano","Relazione-IT","Libreria-elementi","Elementi-IT","Strati-IT","Dati-acustici-IT"),
    ]:
        d=base/"Bauteile"/language
        def table(n):
            return list(csv.reader(io.StringIO(read(d/(n+".csv")).decode("utf-8-sig")),delimiter=";"))[1:]
        def value(t):
            return float(t.replace(",", ".")) if t else None
        def near(t,expected,eps=1e-6):
            if expected is None:
                assert value(t) is None
            else:
                assert abs(value(t)-expected)<eps,(t,expected)
        summary=json.loads(read(d/(report+".json")))
        assert not summary["approved"] and summary["version"]==NAME and summary["variant"]==1
        assert summary["project"]["cases"][1]["parts"]==b
        assert len(summary["calculations"])==10
        rows=summary["components"]
        assert {r["key"]:r["product"] for r in rows}==b["assignments"]
        assert len(rows)==len(table(elements))==60
        assert sum(r["h"] is not None for r in rows)==37
        assert abs(sum(r["h"] or 0 for r in rows)-104.54291590698708)<1e-7
        for line,r in zip(table(elements),rows,strict=True):
            assert line[:4]==[r["key"],r["name"],r["location"],r["product"]]
            near(line[4],r["area"])
            near(line[5],r["u"])
            near(line[6],r["h"])
        library=json.loads(read(d/(cat+".json")))
        assert library["schema"]=="KIONOV.library/2"
        assert {p["id"]+"@"+str(p["revision"]):p for p in library["components"]}=={k:v["part"] for k,v in books.items()}
        for spec in books.values():
            assert all(library["materials"][k]==v for k,v in spec["materials"].items())
        bandrows=table(bands)
        assert len(bandrows)==7*len(books)
        plies=table(layers)
        assert len(plies)==58
        for key,spec in books.items():
            p=spec["part"]
            spectrum=[row for row in bandrows if row[0]==key]
            assert [int(r[1]) for r in spectrum]==[63,125,250,500,1000,2000,4000]
            for i,r in enumerate(spectrum):
                for col,attr in [(2,"r_db"),(3,"ln_db")]:
                    near(r[col],p[attr][i] if p.get(attr) else None)
            for i,ply in enumerate(p.get("layers",[]),1):
                paths=[row for row in plies if row[0]==key and int(row[1])==i]
                assert len(paths)==1+bool(ply.get("parallel"))
                assert abs(sum(value(row[3]) for row in paths)-1)<1e-6
                for j,row in enumerate(paths):
                    mid=(ply if j==0 else ply["parallel"])["material"]
                    assert row[5]==mid
                    near(row[4],ply["mm"])
                    near(row[7],spec["materials"][mid]["lambda"])
        pdf=PdfReader(io.BytesIO(read(d/(report+".pdf"))))
        text=[p.extract_text() for p in pdf.pages]
        assert all("…" not in t and len(t)>300 for t in text),[(i+1,len(t),t.count("…")) for i,t in enumerate(text)]
        alltext=" ".join(text)
        assert all(v in alltext for v in ("14,00 %","10,00 %","AW05","500 Hz","104,54 W/K","W-01"))
        assert all(r["product"] in alltext for r in rows)
        print(language, len(rows), "assignments,",len(plies),"layer paths,",len(bandrows),"band rows,",len(text),"PDF pages")


def check_gallery(run):
    html=read("Einblick.html").decode()
    data=json.loads(re.search(r"const data=(.+?);\s*const names=",html,re.S)[1])
    keys={r[1] for r in data}
    assert len(data)>=59 and len(keys)==len(data)
    assert {"23-KlimaHaus","KH-Grundriss","KH-Schnitt","KH-Fassade","Anschluesse-3D"} <= keys
    for row in data:
        assert len(row)==6
        name=row[1]+'.png'
        default=Path("Testlaeufe")/run/name
        assert (ROOT/default).is_file()
        for code,sub in [("DE",""),("IT","IT/")]:
            other=default.parent/code/name
            src=other if (ROOT/other).is_file() else default
            image=read("Einblick/"+sub+name)
            assert image==read(src)
            assert image[:8]==b'\x89PNG\r\n\x1a\n'
            width,height=struct.unpack('>II',image[16:24])
            assert width>=660 and height>=540
        assert sha("Einblick/"+name)!=sha("Einblick/IT/"+name)
    assert "http:" not in html and "https:" not in html
    print(len(data),"unique views in two languages, all images from",run)


def check_docs():
    count=0
    for page in ROOT.glob("*.md"):
        for ref in re.findall(r"\]\(([^)]+)\)",page.read_text(encoding="utf-8")):
            link=urlsplit(ref)
            if link.scheme or link.netloc:
                # Official references and downloads are links only. Never fetch them in this test.
                assert link.scheme=="https" and link.hostname and not link.username and not link.password, ref
                continue
            file=(page.parent/unquote(link.path)).resolve()
            assert file.is_relative_to(ROOT.parent) and file.exists(),(page.name,ref)
            count+=1
    print(count,"local documentation links verified")


def check_vm(folder,run):
    base=Path('Testlaeufe')/folder
    proof=json.loads(read(base/'environment.json'))
    assert proof["status"]=="OK" and proof["linux"]==sha("Linux/KIONOV-buildingphysics")
    assert proof["windows_project"]==sha(Path("Testlaeufe")/run/'Esempio.kionovbp')
    assert proof["log"]==sha(base/'console.log')
    text=read(base/'Pruefprotokoll.txt').decode()
    values=[float(l.split()[-1]) for l in text.splitlines() if l.startswith('MATCH ')]
    assert len(values)==10 and max(values)<1e-6 and "BP-END-0" in text
    if "grat_iso" in proof:
        for name in ['Grat.png','Italiano.png']:
            assert sha(base/name)==proof[name]
        assert proof['Grat.png'] != proof['Italiano.png']
        assert 'BP-GRAT-DESKTOP-OK' in text
        if "package" in proof:
            assert sha(Path('Pakete')/proof["package"])==proof["package_sha256"]
            assert 'BP-GRAT-PACKAGE-OK' in text
            if 'alpha.6' in proof['package']:
                for mark in ("BP-ELEMENTS-SAMPLE-OK","BP-ELEMENTS-LINK-OK 1","BP-ELEMENTS-LINK-OK 2",
                             "BP-ELEMENTS-WINDOW --de","BP-ELEMENTS-WINDOW --it","BP-LIBRARY-OK 1","BP-LIBRARY-OK 2"):
                    assert mark in text,mark
            print(folder,proof["package"],"package and both window checksums verified")
    else:
        for name in ['01-Gebaeude.png','03-Entwurf.png']:
            assert sha(Path('Testlaeufe')/run/name)==proof[name]
        assert sha(base/'Linux.png')==proof['window_protocol']
    print(folder,"10 calculation sets compared, max normalized error",max(values))


if __name__=="__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    run=sys.argv[1]
    a,da=validate_report('De')
    b,db=validate_report('It')
    assert a['project']==b['project'] and a['records']==b['records']
    for section in ['results','comparison']:
        assert [x['value'] for x in da[section]]==[x['value'] for x in db[section]]
    print('DE and IT reopen identical input data and records')
    check_components()
    check_gallery(run)
    if (ROOT / 'Pruefsummen.sha256').is_file():
        items=read('Pruefsummen.sha256').decode('utf-8').splitlines()
        for line in items:
            expected,name=line.split('  ',1)
            assert sha(name)==expected, name
        print(len(items),"local application files verified")
    for folder in sys.argv[2:]:
        check_vm(folder,run)
    check_docs()
    print("OK")
