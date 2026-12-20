"""Exercise the sibling KIONOV.plan geometry reader without starting its GUI.

Usage: python tests/check_klimahaus_plan_core.py <Plaene> [<Plan-Rust/src>]
Only the receiving application's geometry kernels are built. No CAD
dependency is linked to buildingphysics or needed at application runtime.
"""
import argparse
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

MANIFEST = """[package]
name = "kh-plan-core"
edition = "2024"
version = "0.1.0"
[workspace]
[dependencies]
serde = {version = "1", features = ["derive"]}
serde_json = {version = "1", features = ["float_roundtrip"]}
"""

PHASE = r"""
use crate::{gebaeude,kern::{self,Doc,Item,Kind,Pt}};
use std::collections::{BTreeMap,BTreeSet};
use serde::{Deserialize,Serialize};
"""
VERIFY_PHASE = r"""
pub fn test(value:&serde_json::Value,path:&std::path::Path){
    use serde_json::{Value,json};
    let old:Baseline=serde_json::from_value(value["cad_ng"]["phases"].clone()).unwrap();
    old.validate().unwrap();
    let house=&value["cad_ng"]["house"];
    let active=house["active"].as_u64().unwrap_or(0) as usize;
    let levels=house["levels"].as_array();
    let mut heights=vec![0.];
    if let Some(all)=levels{
        for pair in all.windows(2){
            let next=&pair[1]["plate"];
            heights.push(heights.last().unwrap()+pair[0]["clear"].as_f64().unwrap()+next["slab"].as_f64().unwrap()+next["finish"].as_f64().unwrap());
        }
    }
    let base=heights[house["datum"]["ground"].as_u64().unwrap_or(0) as usize]-house["datum"]["offset"].as_f64().unwrap_or(0.);
    let mut new=Baseline::default();
    for (i,z) in heights.iter().enumerate(){
        let mut doc:Doc=if i==active {serde_json::from_value(json!({"items":value["items"]})).unwrap()}
            else{serde_json::from_value(levels.unwrap()[i]["plan"].clone()).unwrap()};
        kern::validate(&doc).unwrap();
        doc.items.retain(|v|matches!(v.kind,Kind::Wall|Kind::Door|Kind::Window));
        let keys=doc.items.iter().map(|q|(q.id,format!("item/{}",q.id))).collect();
        new.0.push(Floor{uid:format!("storey/{i}"),z:z-base,doc,keys});
    }
    new.validate().unwrap();
    let report=Report::compare(&old,&new);
    let sum=|stage|report.rows.iter().filter(|q|q.stage==stage).map(|q|q.wall).sum::<f64>();
    let hg=|stage|report.rows.iter().filter(|q|q.stage==stage&&!q.cut&&q.item.kind.is_opening()).map(|r|width(&r.item)*r.item.height).sum::<f64>();
    println!("Plan phases {} {:.8} {:.8} {:.8}",path.display(),sum(Stock),sum(Removed),sum(Added));
    if let Ok(file)=std::env::var("KH_PHASE_CHECK") {
        let totals:Value=serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        for (stage,key) in [(Stock,"before"),(Removed,"removed"),(Added,"added")]{
            for (unit,n) in [("wall_m3",sum(stage)),("opening_m2",hg(stage))]{
                let target=totals[key][unit].as_f64().unwrap();
                assert!((n-target).abs()<1e-6,"{key} {unit}: {n} instead of {target}");
            }
        }
    }
}
"""

RUNNER = r"""
#![allow(dead_code)]
mod kern;
mod raeume;
mod platte;
mod phasen;
mod roofs;
mod mengen;
mod gebaeude {
    include!("limit.rs");
    use crate::kern::Pt;
    #[derive(serde::Deserialize)]
    pub struct House{pub active:usize,stairs:Vec<Step>}
    #[derive(serde::Deserialize)]
    pub struct Step{start:Pt,end:Pt,width:f64,margin:f64,rises:usize,covered:usize,lower:usize}
    impl House {pub fn stair(&self,i:usize)->Option<&Step>{self.stairs.iter().find(|q|q.lower==i)}}
    include!("steps.rs");
}

fn main(){
    let mut total=0;
    let mut count=0;
    for arg in std::env::args_os().skip(1) {
        let path=std::path::Path::new(&arg);
        let value:serde_json::Value=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let data=serde_json::json!({"items":value["items"]});
        let doc:kern::Doc=serde_json::from_value(data).expect("Object schema");
        if let Err(e)=kern::validate(&doc){panic!("{} {e}",path.display())}
        let house:Option<gebaeude::House>=serde_json::from_value(value["cad_ng"]["house"].clone()).unwrap();
        if value["cad_ng"]["phases"].is_array(){phasen::test(&value,&path);}
        if let Some(bodies)=value["cad_ng"]["volumes"]["bodies"].as_array(){
            for body in bodies{roofs::test(body,path);}
        }
        let level=house.as_ref().map_or(0,|h|h.active);
        let rooms=raeume::mit_oeffnung(&doc,house.as_ref(),level);
        if let Some(records)=value["cad_ng"]["rooms"]["records"].as_array() {
            use std::collections::{BTreeMap,BTreeSet};
            let mut distinct=BTreeSet::new();
            let mut numbers=BTreeSet::new();
            let mut duplicates=BTreeMap::new();
            let mut slots=BTreeMap::new();
            for r in &rooms{
                let contour=r.waende.iter().map(u32::to_string).collect::<Vec<_>>().join("-");
                let n=duplicates.entry(contour.clone()).or_insert(0);
                *n+=1;
                slots.insert(format!("room/{level}/{contour}/{n}"),r.flaeche);
            }
            for rec in records{
                let slot=rec["slot"].as_str().unwrap();
                let info=&rec["info"];
                assert_eq!(rec["state"],"linked");
                if rec["ix"]!=level{continue}
                assert!(distinct.insert(slot));
                assert!(numbers.insert(info["number"].as_str().unwrap()));
                for (field,limit) in [("number",16),("name",48),("usage",40)]{
                    let val=info[field].as_str().unwrap();
                    assert!(val.trim()==val && val.chars().count()<=limit);
                }
                let actual=slots.get(slot).unwrap_or_else(||panic!("{} no room for {slot}",path.display()));
                let supplied=rec["last_area"].as_f64().unwrap();
                if (actual-supplied).abs()>1e-5 {
                    if house.is_some()||std::env::var_os("KH_STRICT_AREA").is_some(){panic!("{} {} CAD {:.4} BP {:.4}",path.display(),info["number"],actual,supplied);}
                    println!("Check area {} {} CAD {:.4} BP {:.4}",path.display(),info["number"],actual,supplied);
                }
                count+=1;
            }
        }
        total+=1;
    }
    assert!(total>0);
    println!("Plan kernel confirmed {total} projects and {count} linked rooms");
}
"""

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--phase-check",type=Path,help="Compare the receiving application’s phase quantities to Bilanz.json for the selected project")
    parser.add_argument("--strict-areas",action="store_true",help="Require exact room areas also for standalone floor drawings without a linked house")
    parser.add_argument("plans", type=Path)
    parser.add_argument("src", type=Path, nargs="?", default=Path("../Plan-Rust/src"))
    args = parser.parse_args()
    files = sorted(args.plans.resolve().glob("**/KIONOV.plan/KH-*.json"))
    if not files:
        raise ValueError(f"No KIONOV.plan files found in {args.plans}")
    work = Path("target/klimahaus").resolve()
    work.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, CARGO_TARGET_DIR=str(work / "plan-check"))
    if args.phase_check:
        env["KH_PHASE_CHECK"]=str(args.phase_check.resolve())
    if args.strict_areas:
        env["KH_STRICT_AREA"]="1"
    with tempfile.TemporaryDirectory(prefix="plan-core-", dir=work) as temporary:
        root = Path(temporary)
        src = root / "src"
        (src / "raeume").mkdir(parents=True)
        for name in ("kern.rs","raeume.rs","raeume/index.rs"):
            shutil.copyfile(args.src / name, src / name)
        # Use the same functions as Plan's room stamps. Only their local,
        # UI-independent dependencies enter the temporary test build.
        def fragment(file, start, end):
            source = (args.src / (file+".rs")).read_text(encoding="utf-8")
            pos = source.index(start)
            return source[pos:source.index(end, pos)]
        # Reuse the receiving application's phase validator, intersection
        # and comparison code. No UI, export or formatting dependencies.
        phase=(PHASE+fragment("phasen","#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]","    pub(crate) fn read(")
               +fragment("phasen","    pub fn validate(","impl Stage {")
               +fragment("phasen","#[derive(Debug)]\nstruct Row","impl Row {")
               +fragment("phasen","#[derive(Default)]\nstruct Report","    fn lines(")+"}\n"+VERIFY_PHASE)
        (src/"phasen.rs").write_text(phase,encoding="utf-8")
        (src/"limit.rs").write_text(fragment("gebaeude/bezug","pub(crate) const MAX_LEVELS","pub(crate) const MAX_ELEMENTS"),encoding="utf-8")
        plate = "use crate::kern::Pt;\n"+fragment("platte","const EPS:","// Eine achsparallele Halbebene")
        # Deserialize the native editable roof. Run Plan's own contour,
        # triangle and ridge routines without linking either application.
        roofs = (
            "use crate::{kern::Pt,platte}; use serde::{Deserialize,Serialize}; const EPS:f64=1e-8;\n"
            + fragment("baukoerper","fn valid_id(","impl Kind {")
            + fragment("baukoerper","/// Die Zugehörigkeit","impl Cut {")
            + "impl Cut {\n"
            + fragment("baukoerper","    pub fn ring(&self)","impl Body {")
            + "impl Body {\n"
            + fragment("baukoerper","    pub fn area_factor(","#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]")
            + fragment("baukoerper/geometrie","fn dot(","    pub fn sections(")
            + "}\n"
            + r"""
pub fn test(value:&serde_json::Value,path:&std::path::Path){
    let body:Body=serde_json::from_value(value.clone()).expect("volume schema");
    assert!(valid_id(&body.id));
    if let Err(e)=body.check(){panic!("{} {e}",path.display())}
    assert_eq!(body.kind,Kind::Roof);
    let mesh=body.triangles();
    let area=mesh.iter().map(|t|platte::flaeche(t)*body.area_factor()).sum::<f64>();
    assert!((area-body.net()).abs()<1e-6);
    let lines=body.ridge_lines();
    assert!(!lines.is_empty());
    let length=lines.iter().map(|(a,b)|a.dist(*b)).sum::<f64>();
    let top=body.z+body.summit();
    println!("Plan roof {} {:.7} m² ridge {:.6} m top {:.7} m",body.id,area,length,top);
}
""")
        (src / "roofs.rs").write_text(roofs, encoding="utf-8")
        room_cut = "use crate::{kern::Pt,platte};\n"+fragment("mengen","pub(crate) fn room_cut(","fn rooms_with_cut(")
        steps = (fragment("treppe","pub fn rect(","fn overlap(")+"\nimpl Step {\n"
                 +fragment("treppe","pub fn len(","pub fn height(")
                 +fragment("treppe","pub fn at(","pub fn area(")+"\n}\n")
        for name, code in (("platte",plate),("mengen",room_cut),("steps",steps)):
            (src / (name+".rs")).write_text(code, encoding="utf-8")
        (root / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
        (src / "main.rs").write_text(RUNNER, encoding="utf-8")
        subprocess.run(["cargo","build","--offline","--quiet","-j","2"],
                       env=env, cwd=root, check=True)
        exe = Path(env["CARGO_TARGET_DIR"]) / "debug" / ("kh-plan-core.exe" if os.name == "nt" else "kh-plan-core")
        # Respect the Windows command line length when the workspace is nested.
        for start in range(0,len(files),60):
            subprocess.run([exe, *files[start:start+60]], cwd=root, check=True, env=env)

if __name__ == "__main__":
    main()
