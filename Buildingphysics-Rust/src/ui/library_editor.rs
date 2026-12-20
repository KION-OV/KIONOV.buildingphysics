use super::style::*;
use crate::{library::*, model::*};
use egui::*;
use std::io::Write;
#[derive(Clone, Default)]
struct Form {
    id: String,
    revision: u32,
    name: String,
    source: String,
    r_source: String,
    r: Option<[f64; 7]>,
    alpha: Option<[f64; 7]>,
    core: usize,
    wood: bool,
    msg: String,
    path: String,
}
pub(super) fn editor(ui: &mut Ui, c: &Case, l: Lang) {
    let key = Id::new(("library-editor", c.wall_key()));
    CollapsingHeader::new(l.t("Eigenen Aufbau speichern","Salva parete personalizzata")).show(ui,|u|{
 let mut f=u.data(|d|d.get_temp::<Form>(key)).unwrap_or_else(||{
 let mut form=Form{revision:1,..Default::default()};
 if let Some(e)=c.catalogue.as_ref(){
 form.core=match e.materials[2].role.as_str(){"CLT"=>2,"REINFORCED_CONCRETE"=>1,_=>0};form.wood=e.materials[1].role=="WOOD_FIBRE";}
 form});
 text(u,l.t("Aktuelle vier Schichten von außen nach innen. Prüfwerte nur für genau diesen Aufbau eingeben.","Quattro strati attuali dall’esterno. Inserire solo dati riferiti a questa parete."));
 for (i,m) in c.fabric.layers.iter().enumerate(){
     let name=super::pages::split_layer(&m.name,l);
     u.add(Label::new(format!("{:02} · {} · {} mm",i+1,name,m.mm)).wrap());
 }
 field(u,"ID",&mut f.id);u.horizontal(|v|{v.label(l.t("Version","Versione"));v.add(DragValue::new(&mut f.revision).range(1..=99999));});field(u,l.t("Name","Nome"),&mut f.name);
 field(u,l.t("Quelle der Schichten","Fonte degli strati"),&mut f.source);
 let cores=[l.t("Mauerwerk","Muratura"),l.t("Stahlbeton","Calcestruzzo armato"),"X-Lam"];
 ComboBox::from_id_salt("core").selected_text(cores[f.core]).show_ui(u,|v|{for (i,name) in cores.iter().enumerate(){v.selectable_value(&mut f.core,i,*name);}});
 u.selectable_value(&mut f.wood,false,l.t("Mineralwolle","Lana minerale"));
 u.selectable_value(&mut f.wood,true,l.t("Holzfaser","Fibra di legno"));
 for (t,a,hi) in [("α · 63–4000 Hz",&mut f.alpha,1.),("R · 63–4000 Hz",&mut f.r,150.)]{
 let mut on=a.is_some();
 if u.checkbox(&mut on,t).changed(){*a=on.then_some([0.;7]);}
 if let Some(values)=a{u.push_id(t,|v|{for (hz,x) in BANDS.into_iter().zip(values){val(v,&format!("{hz} Hz"),x,if hi>1.{-20.}else{0.},hi,0.01,if hi>1.{"dB"}else{""});}});}
 }
 if f.r.is_some(){field(u,l.t("Prüfbericht R","Rapporto R"),&mut f.r_source);}
 field(u,l.t("Neue Datei (.json)","Nuovo file (.json)"),&mut f.path);
 if row(u,"save-lib","book",l.t("Als Bibliothek speichern","Salva come libreria")){
 #[cfg(windows)]
 if f.path.is_empty(){if let Some(p)=rfd::FileDialog::new().set_file_name("Wand.json").save_file(){f.path=p.display().to_string()}}
 if !f.path.is_empty(){
 f.msg=match export(c,&f){Ok(())=>l.t("Gespeichert · Bibliothek öffnen","Salvato · Apri libreria").into(),Err(e)=>e.to_string()};
 }}
 if !f.msg.is_empty(){text(u,&f.msg)}
 u.data_mut(|d|d.insert_temp(key,f));
 });
}
fn export(c: &Case, f: &Form) -> anyhow::Result<()> {
    let path = std::path::Path::new(&f.path);
    anyhow::ensure!(
        path.is_absolute()
            && path.extension().is_some_and(|s| s == "json")
            && !f.path.starts_with("\\\\")
            && !f.path.starts_with("//"),
        "Lokale .json / File locale"
    );
    anyhow::ensure!(c.fabric.layers.len() == 4 && c.fabric.strip.is_none(), "4");
    let roles = [
        "EXTERIOR_RENDER",
        if f.wood { "WOOD_FIBRE" } else { "MINERAL_WOOL" },
        ["MASONRY", "REINFORCED_CONCRETE", "CLT"][f.core],
        "INTERIOR_PLASTER",
    ];
    let layers = std::array::from_fn(|i| format!("{}-{}", f.id, i + 1));
    let materials = c
        .fabric
        .layers
        .iter()
        .enumerate()
        .map(|(i, m)| {
            (
                layers[i].clone(),
                Material {
                    name: m.name.clone(),
                    role: roles[i].into(),
                    lambda: m.conductivity,
                    rho: m.density,
                    cp: m.capacity,
                    mu: m.mu,
                    source: f.source.clone(),
                    alpha: if i == 3 { f.alpha } else { None },
                },
            )
        })
        .collect();
    let wall = Wall {
        id: f.id.clone(),
        name: f.name.clone(),
        revision: f.revision,
        source: f.source.clone(),
        layers,
        mm: std::array::from_fn(|i| c.fabric.layers[i].mm as f32),
        r_db: f.r,
        r_source: f.r.map(|_| f.r_source.clone()),
    };
    let data = serde_json::to_vec_pretty(&Library {
        schema: "KIONOV.library/1".into(),
        hz: HZ,
        walls: vec![wall],
        materials,
    })?;
    Library::parse(&data).map_err(anyhow::Error::msg)?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    file.write_all(&data)?;
    file.sync_all()?;
    Ok(())
}

#[test]
fn custom_library_round_trip() -> anyhow::Result<()> {
    let path = std::env::temp_dir().join(format!("wall-{}.json", crate::store::unique()));
    let mut p = Project::sample();
    let c = &mut p.cases[1];
    let demo = Library::examples().remove(0);
    c.set_wall(&demo)?;
    c.fabric.layers[1].mm = 185.;
    let mut f = Form {
        id: "TEST-05".into(),
        name: "Prüfwand".into(),
        source: "Beispiel".into(),
        r: demo.wall.r_db,
        alpha: demo.materials[3].alpha,
        revision: 3,
        path: path.display().to_string(),
        ..Form::default()
    };
    assert!(export(c, &f).is_err());
    assert!(!path.exists());
    f.r_source = "Synthetische Messreihe".into();
    export(c, &f)?;
    assert!(export(c, &f).is_err());
    let entry = Library::load(&path).map_err(anyhow::Error::msg)?.remove(0);
    assert_eq!(entry.wall.revision, 3);
    assert_eq!(entry.wall.mm[1], 185.);
    assert_eq!(entry.wall.r_db, f.r);
    assert_eq!(entry.materials[3].alpha, f.alpha);
    std::fs::remove_file(path)?;
    Ok(())
}
