"""Assemble the bilingual gallery from the two offline egui test runs."""
from pathlib import Path
import json
import re
import shutil
import sys
import struct

ROOT=Path(__file__).resolve().parents[1]


def folder(name):
    if not re.fullmatch(r"[a-zA-Z0-9_-]+",name):
        raise ValueError(name)
    return ROOT/"Testlaeufe"/name


def materialize(run,library,backup):
    primary,extra=folder(run),folder(library)
    gallery=ROOT/"Einblick"
    archive=folder(backup)
    html=(ROOT/"Einblick.html").read_text(encoding="utf-8")
    rows=json.loads(re.search(r"const data=(.+?);\s*const names=",html,re.S)[1])
    if len({r[1] for r in rows})!=len(rows):
        raise ValueError("Duplicate view id")
    pairs=[]
    for group,key,*rest in rows:
        if not re.fullmatch(r"[a-zA-Z0-9_-]+",key):
            raise ValueError(key)
        name=key+".png"
        d=extra if group==5 else primary
        images=[Path(p)/name for p in ("","IT","DE") if (d/p/name).is_file()]
        if len(images)!=2 or Path(name) not in images:
            raise ValueError(images)
        if (d/images[0]).read_bytes()==(d/images[1]).read_bytes():
            raise ValueError(f"{name} has identical translations")
        for path in images:
            if min(struct.unpack(">II",(d/path).read_bytes()[16:24]))<540:
                raise ValueError(name)
            if d!=primary and (primary/path).exists() and (primary/path).read_bytes()!=(d/path).read_bytes():
                raise FileExistsError(primary/path)
        for lang,dest in [("DE",""),("IT","IT")]:
            p=Path(lang)/name if Path(lang)/name in images else Path(name)
            pairs.append((d/p,primary/p,Path(dest)/name))
    archive.mkdir()
    for _,_,name in pairs:
        old=gallery/name
        if old.exists():
            (archive/name).parent.mkdir(parents=True,exist_ok=True)
            shutil.copyfile(old,archive/name)
    for src,ref,name in pairs:
        dst=gallery/name
        dst.parent.mkdir(parents=True,exist_ok=True)
        if not ref.exists():
            ref.parent.mkdir(parents=True,exist_ok=True)
            shutil.copyfile(src,ref)
        shutil.copyfile(src,dst)
        if not src.read_bytes()==ref.read_bytes()==dst.read_bytes():
            raise ValueError(name)
    print(len(pairs),"verified gallery files")


if __name__=="__main__":
    materialize(*sys.argv[1:])
