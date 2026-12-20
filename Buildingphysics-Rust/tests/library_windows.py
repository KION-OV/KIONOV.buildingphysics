"""Run against the packaged Windows app. Only the fresh fixture is modified."""
import hashlib, json, os, shutil, subprocess, sys
from pathlib import Path
assert __debug__
root=Path(__file__).resolve().parents[1]
directory=Path(sys.argv[2]).resolve() if len(sys.argv)>2 else root
dest=root/"Testlaeufe"/sys.argv[1]
dest.mkdir()
env=dict(os.environ,KIONOV_BP_HOME=str(dest/"Local"))
reader=directory/"KIONOV-PlanReader.exe"
app=directory/"KIONOV-buildingphysics.exe"
def run(*args):
    result=subprocess.run(args,cwd=dest,env=env,timeout=90)
    if result.returncode:
        log=dest/"Local/Fehler.txt"
        raise RuntimeError((args,result.returncode, log.read_text('utf8') if log.exists() else ''))
def digest(f):
    return hashlib.sha256(f.read_bytes()).hexdigest()
run(reader,"--bp-library-test",dest/"source")
for i,name in enumerate(["A","Haus"],1):
    cad=dest/"source"/(name+".kplan")
    current=dest/"Live.kplan"
    shutil.copyfile(cad,current)
    expected=digest(current)
    if i==1:run(app,current,"--plan-bz","--save","First.kionovbp")
    run(app,"First.kionovbp","--save",f"R{i}.kionovbp","--export",f"Report{i}")
    assert expected==digest(current)
    data=json.loads((dest/f"R{i}.kionovbp").read_bytes())["data"]
    assert data["link"]["revision"]==i
    project=data["project"]
    assert project["catalog"]
    for case in project["cases"]:
        entry=case["catalogue"]
        assert entry["wall"]["revision"]==i
        assert entry["wall"]["r_db"][3]==[47,39][i-1]
        layers=case["fabric"]["layers"]
        assert [x["mm"] for x in layers]==[10,160,175,15]
        assert layers[1]["conductivity"]==[0.036,0.048][i-1]
        assert entry["materials"][3]["alpha"][3]==0.06
        assert case["wall_default"]["catalogue"]==entry
        assert case["wall_default"]["layers"][1]["conductivity"]==layers[1]["conductivity"]
    print(i,len(project["catalog"]),"walls",layers[1]["conductivity"],entry["wall"]["r_db"][3],expected)
    run(app,dest/"source"/f"R{i}.bp-plan.json","--plan-bz","--save",f"Projection{i}.kionovbp")
    other=json.loads((dest/f"Projection{i}.kionovbp").read_bytes())["data"]
    assert other["project"]==project
print("OK")
