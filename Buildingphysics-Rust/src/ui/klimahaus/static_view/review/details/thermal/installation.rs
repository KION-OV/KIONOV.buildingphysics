//! Installation data are part of the junction identity. Applying a change
//! rechecks drawings, positions and existing evidence for the entire case.
use super::*;
use crate::ui::style::val;
use joint::{
    Survey,
    placement::{Profile, family},
};

pub(super) fn edit(
    ui: &mut Ui,
    l: Lang,
    c: &Case,
    survey: &mut Survey,
    r: &Row,
    open: &mut bool,
    back: Option<&str>,
) -> bool {
    let q = &r.link;
    let (Some(kind), Some(id)) = (family(q.kind), q.opening()) else {
        *open = false;
        return false;
    };
    let local = format!("{kind}/{id}");
    let title = l.t(
        "Einbauschnitt für die 2D-Prüfung",
        "Sezione di posa per la verifica 2D",
    );
    if !*open {
        if !row(ui, "kh-frame-section", "layers", title) {
            return false;
        }
        *open = true;
    }
    if action(
        ui,
        "kh-frame-close",
        back.unwrap_or_else(|| l.t("Zurück zu den Anschlussangaben", "Torna ai dati del nodo")),
        "back",
        false,
    ) {
        *open = false;
        return false;
    }
    let profiles = &mut survey.installation;
    let door = id.starts_with("T-");
    let mut group = profiles.contains_key(kind);
    let mut separate = profiles.contains_key(&local);
    heading(ui, title);
    let h = q.kind.name(l == Lang::It);
    let scope = if l == Lang::De {
        format!("Gemeinsame Angaben für alle Anschlüsse der Art „{h}“")
    } else {
        format!("Dati comuni per tutti i nodi del tipo «{h}»")
    };
    ui.push_id(&local, |ui| {
        if ui.checkbox(&mut group, scope).changed() {
            if group {
                profiles.insert(kind.into(), Profile::example(door));
            } else {
                profiles.remove(kind);
            }
        }
        let label = if l == Lang::De {
            format!("Eigene Angaben für {h} an {id}")
        } else {
            format!("Dati specifici per {h} di {id}")
        };
        if ui.checkbox(&mut separate, label).changed() {
            if separate {
                let p = profiles
                    .get(kind)
                    .cloned()
                    .unwrap_or_else(|| Profile::example(door));
                profiles.insert(local.clone(), p);
            } else {
                profiles.remove(&local);
            }
        }
    });
    let focus = if separate { &local } else { kind };
    let Some(p) = profiles.get_mut(focus) else {
        text(ui,l.t("Eine Option wählen und Vorschlagswerte am Detail prüfen. Ohne Einbaudaten bleibt die 2D-Prüfung offen.",
        "Selezionare un’opzione e controllare i dati proposti nel dettaglio. Senza dati di posa la verifica 2D resta aperta."));
        return true;
    };
    ui.push_id(("kh-pose",focus),|ui|{
        let key=id.split_once('-').and_then(|(_,v)|v.parse::<u32>().ok());
        let plan=key.and_then(|k|c.model.window_details.get(&k));
        let src=if separate{l.t("Nur diese Öffnung","Solo questa apertura")}else{
            l.t("Alle Öffnungen dieses Typs ohne eigene Angaben","Tutte le aperture del tipo senza dati specifici")};
        note(ui,src,false);
        ui.checkbox(&mut p.assumed,l.t("Beispielannahme","Ipotesi di esempio"));
        field(ui,l.t("Quelle oder Annahme","Fonte o ipotesi"),&mut p.source);
        if p.assumed || p.source.trim().is_empty(){
            text(ui,l.t("Vor der Beurteilung die Maße und Materialwerte belegen.","Prima di valutare, documentare dimensioni e proprietà dei materiali."));
        }
        let labels=[l.t("Rücksprung ab Außenkante","Distanza dal filo esterno"),
            l.t("Rahmentiefe","Profondità del telaio"),l.t("Montagefuge","Giunto di posa"),
            l.t("Rahmenüberdeckung","Sormonto sul telaio")];
        if plan.is_some(){
            tag(ui,"KIONOV.plan");
            for (name,v) in labels.into_iter().zip(p.dimensions(plan)){pair(ui,name,n(l,v,2,"mm"));}
        }
        if plan.is_none()||!separate{
            if plan.is_some(){
                text(ui,l.t("Für andere Öffnungen ohne Einbaumaße aus dem Plan","Per le altre aperture senza misure di posa dal disegno"));
            }
            val(ui,labels[0],&mut p.recess_mm,0.,1450.,1.,"mm");
            val(ui,labels[1],&mut p.depth_mm,10.,500.,1.,"mm");
            val(ui,labels[2],&mut p.gap_mm,0.1,200.,0.5,"mm");
            val(ui,labels[3],&mut p.cover_mm,0.,300.,1.,"mm");
        }
        val(ui,l.t("λ Montagefuge","λ giunto"),&mut p.gap_lambda,0.005,5.,0.001,"W/(mK)");
        val(ui,l.t("λ Laibungsdämmung","λ isolante spalletta"),&mut p.lining_lambda,0.005,5.,0.001,"W/(mK)");
        let vis=l.t("Sichtbare Rahmenbreite","Larghezza visibile del telaio");
        if let Some(q)=&mut p.door_frame{
            val(ui,vis,&mut q.visible_mm,5.,500.,0.5,"mm");
            val(ui,l.t("Uf Türrahmen","Uf telaio porta"),&mut q.uf,0.05,5.8,0.01,"W/(m²K)");
            text(ui,l.t("Für den Rahmen den Einzelwert Uf angeben. Ud gilt für die gesamte Tür.",
                "Inserire il valore Uf del telaio. Ud si riferisce all’intera porta."));
        }else if let Some(w)=c.parts.get(id).and_then(|v|v.part.window.as_ref()){
            pair(ui,vis,n(l,w.frame_mm,2,"mm"));
            pair(ui,"Uf",n(l,w.uf,3,"W/(m²K)"));
        }else{
            note(ui,l.t("Fensterprodukt für Rahmenbreite und Uf zuordnen.","Assegnare il serramento per la larghezza e Uf."),true);
        }
        text(ui,l.t("Die Überdeckung kommt zur sichtbaren Breite hinzu. Nach dem Übernehmen die neu zugeordneten Details und Belege prüfen.",
            "Il sormonto si aggiunge alla larghezza visibile. Dopo l’applicazione controllare le nuove associazioni di nodi e documenti."));
    });
    true
}
