//! Native input for UTC event windows in long CSV files.
use super::*;
use crate::{
    project::Climate,
    time_window::{self, Interval, Overview},
};
use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};

fn window_status(q: &Interval, v: Option<&Overview>) -> Result<(DateTime<Utc>, DateTime<Utc>)> {
    let (a, b) = q.dates()?;
    if let Some(v) = v {
        let (lo, hi) = v.full.dates()?;
        anyhow::ensure!(a >= lo && b <= hi, "Außerhalb der Wetterdatei");
    }
    Ok((a, b))
}

pub(super) fn form(ui: &mut Ui, c: &mut Climate, v: Option<&Overview>) -> (bool, bool) {
    let before = c.csv_range.clone();
    let mut refresh = false;
    ui.group(|ui|{
        ui.strong("Rechenzeitraum · UTC");
        if let Some(v)=v{
            ui.small(format!("{} bis {} · {} h",v.full.from,v.full.until,v.hours));
            if v.direct_hours>0{
                ui.colored_label(Color32::from_rgb(146,69,18),format!(
                    "In {} Stunden gibt die CSV den Schlagregen direkt vor. Die Orientierung hat dort keinen Einfluss auf die Regenmenge.",v.direct_hours));
            }
        }
        let mut clipped=c.csv_range.is_some();
        ui.horizontal_wrapped(|ui|{
            if ui.selectable_label(!clipped,"Gesamte Datei").clicked(){
                clipped=false;c.csv_range=None;
            }
            if ui.selectable_label(clipped,"Ausschnitt").clicked()&&!clipped {
                if let Some(info)=v{
                    if let Ok((a,b))=info.full.dates(){
                        c.csv_range=Some(Interval::new(a,(a+Duration::hours(96)).min(b)));
                    }
                } else {
                    c.csv_range=Some(Interval{from:String::new(),until:String::new(),warmup_hours:0});
                    refresh=true;
                }
            }
        });
        if let Some(q)=c.csv_range.as_mut(){
            egui::Grid::new("interval_dates").num_columns(2).show(ui,|ui|{
                for (title,value) in [("Von",&mut q.from),("Bis",&mut q.until)]{
                    ui.label(title);
                    ui.add(egui::TextEdit::singleline(value).desired_width(183.).hint_text("JJJJ-MM-TT HH:00"));
                    ui.end_row();
                }
            });
            match window_status(q,v){
                Ok((a,b))=>{
                    let h=(b-a).num_hours();
                    ui.colored_label(TEAL,format!("{h} h · erste Stunde endet {}",time_window::label(a+Duration::hours(1))));
                    if let Some(info)=v&&let Ok((lo,hi))=info.full.dates(){
                        ui.horizontal_wrapped(|ui|{
                            for (label,h) in [("24 h",24),("96 h",96),("30 Tage",720)]{
                                let next=a+Duration::hours(h);
                                if ui.add_enabled(next<=hi,egui::Button::new(label)).clicked(){
                                    *q=Interval::new(a,next).with_warmup(q.warmup_hours);
                                }
                            }
                            if ui.add_enabled((a-lo).num_hours()>=720,egui::Button::new("30 Tage davor"))
                                .on_hover_text("Erweitert den Lauf. Alle zusätzlichen Stunden zählen zur Bilanz.")
                                .clicked(){*q=Interval::new(a-Duration::hours(720),b).with_warmup(q.warmup_hours);}
                        });
                    }
                },
                Err(e)=>{ui.colored_label(Color32::DARK_RED,format!("{e:#}"));}
            }
            ui.horizontal_wrapped(|ui|{
                ui.strong("Vorlauf");
                ui.add(egui::DragValue::new(&mut q.warmup_hours).range(0..=1_000_000_usize).suffix(" h"));
                for (title,h) in [("Keiner",0),("30 Tage",720),("365 Tage",8760)]{
                    let ok=h==0 || v.is_none_or(|i|q.dates().and_then(|(a,_)|i.full.dates().map(|(lo,_)|(a-lo).num_hours()>=h)).unwrap_or(false));
                    if ui.add_enabled(ok,egui::Button::new(title)).clicked(){q.warmup_hours=h as usize;}
                }
            });
            if q.warmup_hours==0{
                ui.small("Das Bauteil startet am Beginn des Ausschnitts mit den eingegebenen Anfangswerten.");
            }else if let Ok(span)=q.including_warmup() && let Ok((a,b))=span.dates(){
                if let Some(info)=v && let Ok((lo,_))=info.full.dates() && a<lo{
                    ui.colored_label(Color32::DARK_RED,"Nicht genügend Stunden vor dem Ausschnitt.");
                }else{
                    ui.small(format!("Start {} UTC · insgesamt {} h. Die Bilanz beginnt bei „Von“. Feuchte, Wärme und Wasserfilm bleiben erhalten.",span.from,(b-a).num_hours()));
                }
            }
        }
        let check=if v.is_some(){"Daten erneut prüfen"}else{"Datei prüfen und Starkregen suchen"};
        refresh|=ui.button(check).clicked();
        if let Some(info)=v && let Ok((lo,hi))=info.full.dates(){
            ui.horizontal_wrapped(|ui|{
                if ui.button("Erste 96 h").clicked(){
                    c.csv_range=Some(Interval::new(lo,(lo+Duration::hours(96)).min(hi)));
                }
                egui::ComboBox::from_id_salt("climate_calendar").selected_text("Kalenderjahr").show_ui(ui,|ui|{
                    for year in lo.year()..=(hi-Duration::hours(1)).year(){
                        let a=Utc.with_ymd_and_hms(year,1,1,0,0,0).unwrap().max(lo);
                        let b=Utc.with_ymd_and_hms(year+1,1,1,0,0,0).unwrap().min(hi);
                        if ui.button(format!("{year} · {} Stunden",(b-a).num_hours())).clicked(){
                            c.csv_range=Some(Interval::new(a,b));ui.close_menu();
                        }
                    }
                });
            });
            for (name,item) in [("Horizontalregen",&info.horizontal),(info.facade_label.as_str(),&info.facade)]{
                if let Some(m)=item{
                    ui.separator();
                    ui.label(name);
                    ui.small(format!("Maximum ab {} UTC",time_window::label(m.start_utc)));
                    if ui.button(format!("{:.2} mm in {} h · Ereignis wählen",m.rain_mm,m.hours))
                        .on_hover_text(format!("{} bis {} UTC",m.event.from,m.event.until)).clicked(){
                        c.csv_range=Some(m.event.clone());
                    }
                }
            }
            if info.horizontal.is_none()&&info.facade.is_none(){
                ui.small("Keine positive Regenmenge gefunden.");
            }else{
                ui.small("Pro Ereignis bis zu vier Tage um den stärksten Zwölfstundenregen. Maßgeblich sind die Wetterdatei und der genannte Standardrand. Einzelne Flächen können abweichen.");
            }
        }
    });
    (c.csv_range != before, refresh)
}
impl Studio {
    pub(super) fn scan_weather(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.progress = 0.;
        self.climate_info = None;
        self.report("Stunden und Niederschlag prüfen", false);
        let mut p = self.p.clone();
        p.climate.csv_range = None;
        std::thread::spawn(move || {
            let answer = p.validate().and_then(|_| time_window::overview(&p));
            let _ = tx.send(Job::ClimateInfo(Box::new(answer)));
        });
    }
    pub(super) fn show_weather(&mut self, res: Result<Overview>) {
        self.rx = None;
        match res {
            Err(e) => self.report(format!("{e:#}"), true),
            Ok(info) => {
                if let Some(q) = &mut self.p.climate.csv_range
                    && q.from.is_empty()
                    && q.until.is_empty()
                    && let Ok((a, b)) = info.full.dates()
                {
                    *q = Interval::new(a, (a + Duration::hours(96)).min(b));
                    self.clear();
                }
                self.report(
                    format!("{} aufeinanderfolgende Wetterstunden · UTC", info.hours),
                    false,
                );
                self.climate_info = Some(info);
            }
        }
    }
}
