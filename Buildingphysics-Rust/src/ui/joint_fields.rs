use super::*;
use crate::{
    engine::hygro::Outcome,
    store,
    ui::plots,
};
#[derive(Default)]
pub(super) struct View {
    pub mode: usize,
    quantity: usize,
    frame: usize,
    cell: usize,
    loaded: Option<(String, Result<Outcome, String>)>,
}
impl View {
    pub fn initial()->Self {
        let mut v=Self::default();
        for arg in std::env::args_os(){
            match arg.to_str(){
                Some("--joint-map")=>v.mode=1,
                Some("--joint-section")=>v.mode=2,
                Some("--joint-water")=>v.mode=3,
                Some("--temperature")=>v.quantity=1,
                _=>{}
            }
        }
        v
    }
    pub fn draw(&mut self, ui: &mut Ui, mut r: Rect, l: Lang, s: &Survey, index: &mut usize) {
        if s.rows.is_empty() {
            return;
        }
        *index = (*index).min(s.rows.len() - 1);
        if self.mode == 1 {
            band(
                ui,
                &mut r,
                "ham-map",
                &[
                    l.t("Max. Feuchte", "UR massima"),
                    l.t("Min. Temperatur", "Temperatura minima"),
                ],
                &mut self.quantity,
            );
            if building(ui, r, l, s, index, self.quantity == 0) {
                self.mode = 2;
            }
            return;
        }
        let row = &s.rows[*index];
        let Some(v) = row.reading() else {
            fit(
                ui.painter(),
                r.shrink(16.),
                l.t(
                    "Kein Ergebnis. Anschluss in der Liste prüfen.",
                    "Nessun risultato. Controllare il nodo in elenco.",
                ),
                font(14.),
                DIM,
            );
            return;
        };
        if self.mode == 3 {
            if v.periods.is_empty() {
                fit(
                    ui.painter(),
                    r.shrink(12.),
                    l.t(
                        "Für Monatswerte erneut rechnen.",
                        "Ricalcolare per i valori mensili.",
                    ),
                    font(14.),
                    DIM,
                );
                return;
            }
            let mut wet = vec![];
            let mut dry = vec![];
            let mut total = vec![];
            let mut labels = vec![];
            for q in &v.periods {
                wet.push(q.wetting_kg * 1000.);
                dry.push(-q.drying_kg * 1000.);
                total.push((q.end_kg - v.periods[0].start_kg) * 1000.);
                labels.push(
                    (q.end - chrono::Duration::seconds(1))
                        .format("%m/%Y")
                        .to_string(),
                );
            }
            summary(
                ui,
                &mut r,
                &[
                    (
                        l.t("Schlagregen", "Pioggia battente"),
                        n(l, v.incident_kg, 2, "kg/m"),
                    ),
                    (l.t("Aufnahme", "Assorbita"), n(l, v.rain_kg, 2, "kg/m")),
                    ("Δ m", n(l, v.delta_kg * 1000., 1, "g/m")),
                ],
            );
            let h = (r.height() - 10.) * 0.5;
            let a = Rect::from_min_size(r.min, vec2(r.width(), h));
            plots::graph(
                ui,
                a,
                l,
                l.t("Wasseränderung seit Start", "Variazione dall’inizio"),
                "g/m",
                &[("", &total, PET)],
                &labels,
                None,
                false,
                "sum-water",
            );
            plots::graph(
                ui,
                a.translate(vec2(0., h + 10.)),
                l,
                l.t("Monat · gespeicherte Schritte", "Mese · passi salvati"),
                "g/m",
                &[
                    (l.t("Zunahme", "Aumento"), &wet, PET),
                    (l.t("Trocknung", "Asciugatura"), &dry, WARM),
                ],
                &labels,
                None,
                true,
                "wet-dry",
            );
            return;
        }
        band(
            ui,
            &mut r,
            "ham-field",
            &[l.t("Feuchte", "Umidità"), l.t("Temperatur", "Temperatura")],
            &mut self.quantity,
        );
        if self
            .loaded
            .as_ref()
            .is_none_or(|(digest, _)| digest != &v.digest)
        {
            let data = v
                .fields(&store::local().join("Laeufe"))
                .map_err(|e| e.to_string());
            self.frame = data.as_ref().map_or(0, |o| {
                o.frames
                    .iter()
                    .position(|f| (f.time - o.frames[0].time).num_hours() == v.peak_hour)
                    .unwrap_or(0)
            });
            self.cell = v.peak_cell;
            self.loaded = Some((v.digest.clone(), data));
        }
        let Ok(data) = &self.loaded.as_ref().unwrap().1 else {
            fit(
                ui.painter(),
                r.shrink(16.),
                l.t(
                    "Felddatei fehlt oder wurde geändert. Erneut rechnen.",
                    "File assente o modificato. Ricalcolare.",
                ),
                font(14.),
                WARM,
            );
            return;
        };
        let Ok(axes) = serde_json::from_value::<[Vec<f64>; 3]>(data.project["axes"].clone()) else {
            return;
        };
        let rh = self.quantity == 0;
        let unit = if rh { "%" } else { "°C" };
        let field = |frame: &crate::engine::hygro::Frame, i: usize| {
            frame
                .fields
                .get(i)?
                .as_ref()
                .map(|q| if rh { q.rh } else { q.t })
        };
        let side=r.width()>600. && r.height()>260.;
        let graph=side || r.height()>340.;
        let mut map=r;
        let mut plot=r;
        if side {
            map.max.x=r.left()+r.width()*0.55;
            plot.min.x=map.right()+10.;
        }else if graph{
            plot.min.y=r.bottom()-(r.height()*0.34).min(180.);
            map.max.y=plot.top()-8.;
        }
        map.max.y-=34.;
        let frame=&data.frames[self.frame];
        let label=frame.time.format("%d.%m.%Y %H:%M UTC").to_string();
        let values=frame.fields.iter().map(|q|q.as_ref().map(|f|if rh{f.rh}else{f.t})).collect();
        let grid=crate::engine::light::Map{cols:axes[0].len()-1,rows:axes[1].len()-1,values};
        plots::heatmap(ui,map,&grid,&mut self.cell,l,&label,unit,2,"joint-section",Some((&axes[0],&axes[1],false)));
        let slider = boxat(map.left() + 6., map.bottom() + 4., map.width() - 12., 24.);
        ui.put(
            slider,
            Slider::new(&mut self.frame, 0..=data.frames.len() - 1)
                .show_value(false)
                .text(l.t("Zeit", "Tempo")),
        );
        if graph {
            let series = data
                .frames
                .iter()
                .filter_map(|f| field(f, self.cell))
                .collect::<Vec<_>>();
            let labels = data
                .frames
                .iter()
                .map(|f| f.time.format("%d.%m.%y %Hh").to_string())
                .collect::<Vec<_>>();
            if series.len() == labels.len()
                && let Some(i) = plots::graph(
                    ui,
                    plot,
                    l,
                    &format!("{} {}", l.t("Zelle", "Cella"), self.cell + 1),
                    unit,
                    &[("", &series, PET)],
                    &labels,
                    Some(self.frame),
                    false,
                    "ham-cell",
                )
            {
                self.frame = i;
            }
        }
    }
}
fn building(ui: &mut Ui, area: Rect, l: Lang, s: &Survey, index: &mut usize, rh: bool) -> bool {
    let p = ui.painter().with_clip_rect(area);
    panel(&p, area);
    let xy = |[x, y, z]: [f64; 3]| vec2((x - 0.65 * y) as f32, (0.32 * x + 0.49 * y - z) as f32);
    let mut bounds = Rect::NOTHING;
    for row in &s.rows {
        for q in [row.line.a, row.line.b] {
            bounds.extend_with(xy(q).to_pos2());
        }
    }
    let k = ((area.width() - 48.) / bounds.width().max(0.1))
        .min((area.height() - 82.) / bounds.height().max(0.1))
        .max(0.01);
    let at = |q| area.center() + (xy(q) - bounds.center().to_vec2()) * k;
    let val = |r: &ham::Reading| if rh { r.rh } else { r.t };
    let range = s
        .rows
        .iter()
        .filter_map(|r| r.reading().map(val))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
    let response = ui.interact(area, ui.id().with("ham-building"), Sense::click());
    let mut near = (9f32, None);
    for (i, row) in s.rows.iter().enumerate() {
        let a = at(row.line.a);
        let b = at(row.line.b);
        let col = row.reading().map_or(LINE, |r| {
            plots::scale((val(r) - range.0) / (range.1 - range.0).max(1e-8))
        });
        if i == *index {
            p.line_segment([a, b], Stroke::new(6_f32, NAV));
        }
        p.line_segment([a, b], Stroke::new(3_f32, col));
        if let Some(q) = response.hover_pos() {
            let v = b - a;
            let dist = q.distance(a + v * ((q - a).dot(v) / v.length_sq().max(1e-6)).clamp(0., 1.));
            if dist < near.0 {
                near = (dist, Some(i));
            }
        }
    }
    let unit = if rh { "%" } else { "°C" };
    let legend = if range.0.is_finite() {
        format!(
            "{} {}   →   {} {}    ·    {}",
            l.num(range.0, 1),
            unit,
            l.num(range.1, 1),
            unit,
            l.t("Grau ohne Ergebnis", "Grigio senza risultato")
        )
    } else {
        l.t("Noch keine Ergebnisse", "Nessun risultato").to_string()
    };
    for i in 0..60 {
        p.rect_filled(
            boxat(
                area.left() + 14. + i as f32 * 1.6,
                area.top() + 13.,
                1.7,
                10.,
            ),
            0.,
            plots::scale(i as f64 / 59.),
        );
    }
    fit(
        &p,
        boxat(
            area.left() + 120.,
            area.top() + 6.,
            area.width() - 132.,
            24.,
        ),
        &legend,
        font(12.),
        DIM,
    );
    let i = near.1.unwrap_or(*index);
    let row = &s.rows[i];
    let info = format!(
        "{} · {} · {}",
        row.line.label(),
        row.line.kind.name(l == Lang::It),
        opt(l, row.reading().map(val), 2, unit)
    );
    fit(
        &p,
        boxat(
            area.left() + 14.,
            area.bottom() - 32.,
            area.width() - 28.,
            24.,
        ),
        &info,
        bold(14.),
        INK,
    );
    if let Some(i) = near.1
        && response.clicked()
    {
        *index = i;
        return row.reading().is_some();
    }
    false
}
