//! Shared pressure diagram for a dry start and the KlimaHaus monthly balance.
use super::{
    frame::{App, Page},
    pages::split_layer,
    style::*,
};
use crate::{
    klimahaus::static137::review::moisture::{Climate, Layer, Month, Section, saturation},
    model::{Case, Lang},
};
use egui::{Align2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

#[derive(Default)]
pub(super) struct Settings {
    climate: Option<Climate>,
    month: usize,
    depth: bool,
}
fn initial(c: &Case) -> Climate {
    Climate {
        ti: c.fabric.inside,
        te: c.fabric.outside,
        rh_i: c.moisture.room_rh,
        rh_e: 80.,
    }
}
fn section(c: &Case) -> Option<Section> {
    let f = &c.fabric;
    Section::new(
        1.,
        f.rsi,
        f.rse,
        f.layers
            .iter()
            .map(|x| Layer {
                name: x.name.clone(),
                material: x.origin.clone().unwrap_or_default(),
                mm: x.mm,
                lambda: x.conductivity,
                mu: x.mu,
            })
            .collect(),
    )
}
pub(super) fn label(l: Lang) -> &'static str {
    l.t("Glaserdiagramm", "Diagramma di Glaser")
}
impl App {
    pub(super) fn in_glaser(&self) -> bool {
        self.page == Page::Hygro && !self.show_archive && self.moisture_joints.mode == 2
    }
    pub(super) fn inspect_glaser(&mut self, ui: &mut Ui) {
        self.section_choice(ui);
        let l = self.lang();
        let c = self.study.case();
        let g = &mut self.moisture_joints.glaser;
        let mut b = g.climate.unwrap_or_else(|| initial(c));
        heading(ui, l.t("Prüfklima", "Clima di verifica"));
        text(
            ui,
            l.t(
                "Ein Monat, trockener Start. Die Werte gelten nur in dieser Ansicht.",
                "Un mese con partenza asciutta. Valori validi solo in questa vista.",
            ),
        );
        let days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let name = |i: usize| {
            format!(
                "{} {:02} · {} {}",
                l.t("Monat", "Mese"),
                i + 1,
                days[i],
                l.t("Tage", "giorni")
            )
        };
        egui::ComboBox::from_id_salt("glaser-month")
            .selected_text(name(g.month))
            .show_ui(ui, |ui| {
                for i in 0..12 {
                    ui.selectable_value(&mut g.month, i, name(i));
                }
            });
        let mut change = false;
        for (title, t, h, min) in [
            (l.t("Außen", "Esterno"), &mut b.te, &mut b.rh_e, -80.),
            (l.t("Innen", "Interno"), &mut b.ti, &mut b.rh_i, -50.),
        ] {
            heading(ui, title);
            change |= val(ui, l.t("Temperatur", "Temperatura"), t, min, 70., 0.5, "°C");
            change |= val(
                ui,
                l.t("Rel. Feuchte", "Umidità rel."),
                h,
                0.,
                100.,
                1.,
                "%",
            );
        }
        if change {
            g.climate = Some(b);
        }
        if ui
            .button(l.t("Vorgaben laden", "Ripristina valori"))
            .clicked()
        {
            g.climate = None;
            g.month = 0;
        }
        text(ui,l.t("Vorgaben aus Wärmeschutz und Raumfeuchte. Außen 80 % als Annahme. Der Monat legt nur die Dauer fest.","Valori termici e umidità interna dal progetto. Esterno 80 % ipotizzato. Il mese determina solo la durata."));
        pair(
            ui,
            "Rsi / Rse",
            format!(
                "{} / {} m²K/W",
                l.num(c.fabric.rsi, 2),
                l.num(c.fabric.rse, 2)
            ),
        );
    }
    pub(super) fn draw_glaser(&mut self, ui: &mut Ui, r: Rect) {
        let l = self.lang();
        let c = self.study.case();
        let g = &mut self.moisture_joints.glaser;
        let mut panel = sub(ui, r, "glaser-panel");
        egui::ScrollArea::vertical().id_salt("glaser-scroll").show(&mut panel,|ui|{
            let Some(s)=section(c) else {note(ui,l.t("Schichtdicken, λ, μ und Übergangswiderstände prüfen.","Verificare spessori, λ, μ e resistenze superficiali."),true);return};
            let Some(m)=s.dry_month(g.month+1,g.climate.unwrap_or_else(||initial(c))) else {note(ui,l.t("Prüfklima prüfen.","Verificare i dati climatici."),true);return};
            let b=m.boundary;
            ui.horizontal_wrapped(|ui|{
                tag(ui,l.t("1D · Prüfmonat","1D · Mese di prova"));
                for (title,t,h) in [(l.t("Außen","Esterno"),b.te,b.rh_e),(l.t("Innen","Interno"),b.ti,b.rh_i)]{
                    ui.label(format!("{title}  {} °C · {} %",l.num(t,1),l.num(h,1)));
                }
            });
            heading(ui,&format!("{} {:02}    ·    {} {} g/m²",l.t("Monat","Mese"),m.month,l.t("Tauwasser im Aufbau","Condensa interstiziale"),l.num(m.total,2)));
            pressure(ui,l,&s,&m,&mut g.depth);
            if c.fabric.strip.is_some() || !c.fabric.extra_strips.is_empty(){
                note(ui,l.t("Nur Hauptschichten. Holzanteile und parallele Pfade sind hier nicht erfasst.","Solo strati principali. Travetti e percorsi paralleli esclusi."),true);
            }
            text(ui,l.t("Stationäre Diffusion mit konstantem μ. Ohne Schlagregen, Luftströmung und kapillaren Transport. Keine Jahresbilanz oder Freigabe.","Diffusione stazionaria con μ costante. Esclusi pioggia battente, flussi d’aria e trasporto capillare. Nessun bilancio annuale o certificazione."));
        });
    }
}
pub(crate) fn pressure(ui: &mut Ui, l: Lang, s: &Section, m: &Month, depth: &mut bool) {
    let nodes = &s.nodes;
    let last = nodes.len() - 1;
    let x = |i: usize, d: bool| if d { nodes[i].mm } else { nodes[i].sd };
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(
            depth,
            false,
            format!("Σ sd  {} m", l.num(nodes[last].sd, 3)),
        );
        ui.selectable_value(
            depth,
            true,
            format!(
                "{}  {} mm",
                l.t("Dicke", "Spessore"),
                l.num(nodes[last].mm, 1)
            ),
        );
    });
    let wet = m.stores.iter().any(|v| *v > 1e-8);
    let free = |i: usize| {
        m.pressure[0] + (m.pressure[last] - m.pressure[0]) * nodes[i].sd / nodes[last].sd
    };
    ui.horizontal_wrapped(|ui| {
        for (label, color) in [
            (l.t("Dampfdruck", "Pressione di vapore"), PET),
            (l.t("Sättigungsdruck", "Saturazione"), WARN),
        ] {
            ui.label(RichText::new(label).font(bold(12.)).color(color));
        }
        if wet {
            ui.label(RichText::new(l.t("· · · ohne Begrenzung", "· · · senza limite")).color(DIM));
            ui.label(RichText::new(l.t("● Tauwasser", "● Condensa")).color(INK));
        }
    });
    let max = m
        .temperature
        .iter()
        .map(|&t| saturation(t))
        .chain(m.pressure.iter().copied())
        .fold(100., f64::max);
    let ymax = (max / 400.).ceil() * 400.;
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 208.), Sense::hover());
    let p = ui.painter();
    let r = boxat(
        outer.left() + 54.,
        outer.top() + 12.,
        (outer.width() - 69.).max(1.),
        164.,
    );
    let at = |i: usize, v: f64| {
        pos2(
            r.left() + r.width() * (x(i, *depth) / x(last, *depth)) as f32,
            r.bottom() - r.height() * (v / ymax) as f32,
        )
    };
    let mut left = r.left();
    let ends = |i: usize| i == last || nodes[i + 1].layer != nodes[i].layer;
    for i in (1..=last).filter(|&i| ends(i)) {
        let right = at(i, 0.).x;
        let k = nodes[i].layer;
        p.rect_filled(
            boxat(left, r.top(), right - left, r.height()),
            0,
            if k % 2 == 1 { PAPER } else { PALE },
        );
        if right - left > 21. {
            middle(
                p,
                pos2((left + right) * 0.5, r.top() + 10.),
                k.to_string(),
                bold(11.),
                DIM,
            );
        }
        left = right;
    }
    for k in 0..=4 {
        let v = ymax * k as f64 / 4.;
        let a = at(0, v);
        p.line_segment([a, at(last, v)], Stroke::new(1_f32, LINE));
        p.text(
            a - vec2(5., 0.),
            Align2::RIGHT_CENTER,
            format!("{v:.0}"),
            font(11.),
            DIM,
        );
    }
    p.text(outer.left_top(), Align2::LEFT_TOP, "Pa", bold(11.), DIM);
    for (i, align, caption) in [
        (0, Align2::LEFT_TOP, l.t("Außen", "Esterno")),
        (last, Align2::RIGHT_TOP, l.t("Innen", "Interno")),
    ] {
        p.text(at(i, 0.) + vec2(0., 6.), align, caption, font(12.), DIM);
    }
    middle(
        p,
        pos2(r.center().x, r.bottom() + 13.),
        if *depth { "mm" } else { "sd · m" },
        font(12.),
        DIM,
    );
    for k in 1..4 {
        let v = x(last, *depth) * k as f64 / 4.;
        let px = r.left() + r.width() * k as f32 / 4.;
        if r.width() > 340. && k != 2 {
            middle(
                p,
                pos2(px, r.bottom() + 13.),
                l.num(v, if *depth { 1 } else { 2 }),
                font(11.),
                DIM,
            );
        }
    }
    if wet {
        let points = (0..=last).map(|i| at(i, free(i))).collect::<Vec<_>>();
        p.extend(egui::Shape::dashed_line(
            &points,
            Stroke::new(1.3_f32, DIM),
            5.,
            4.,
        ));
    }
    for i in 1..=last {
        for (values, col) in [
            (
                [
                    saturation(m.temperature[i - 1]),
                    saturation(m.temperature[i]),
                ],
                WARM,
            ),
            ([m.pressure[i - 1], m.pressure[i]], PET),
        ] {
            p.line_segment(
                [at(i - 1, values[0]), at(i, values[1])],
                Stroke::new(2_f32, col),
            );
        }
    }
    for i in 0..=last {
        if m.stores[i] > 1e-8 {
            p.circle_filled(at(i, m.pressure[i]), 4., INK);
        }
    }
    if let Some(pos) = response.hover_pos().filter(|pos| r.contains(*pos)) {
        let i = (0..=last)
            .min_by(|&a, &b| {
                (at(a, 0.).x - pos.x)
                    .abs()
                    .total_cmp(&(at(b, 0.).x - pos.x).abs())
            })
            .unwrap();
        p.line_segment([at(i, 0.), at(i, ymax)], Stroke::new(1_f32, DIM));
        p.circle_filled(at(i, m.pressure[i]), 4., PET);
        response.on_hover_text(format!(
            "{}\n{} mm · sd {} m · {} °C\np {} Pa · ps {} Pa · {} g/m²",
            s.plane(i, l),
            l.num(nodes[i].mm, 2),
            l.num(nodes[i].sd, 3),
            l.num(m.temperature[i], 2),
            l.num(m.pressure[i], 1),
            l.num(saturation(m.temperature[i]), 1),
            l.num(m.stores[i], 2)
        ));
    }
    for (side, risk) in [
        (l.t("Außen", "Esterno"), m.outside_surface),
        (l.t("Innen", "Interno"), m.inside_surface),
    ] {
        if risk {
            note(
                ui,
                &format!(
                    "{side} · {}",
                    l.t(
                        "Oberflächenkondensation möglich",
                        "Possibile condensa superficiale"
                    )
                ),
                true,
            );
        }
    }
    egui::ScrollArea::horizontal()
        .id_salt("glaser-values")
        .show(ui, |ui| {
            egui::Grid::new("glaser-table")
                .striped(true)
                .spacing(vec2(12., 5.))
                .show(ui, |ui| {
                    for h in [
                        l.t("Schichtende", "Fine strato"),
                        "mm",
                        "Σ sd · m",
                        "°C",
                        "p · Pa",
                        "ps · Pa",
                        "g/m²",
                    ] {
                        ui.label(RichText::new(h).font(bold(12.)));
                    }
                    ui.end_row();
                    for i in 0..=last {
                        if i > 0 && !ends(i) && m.stores[i] <= 1e-8 {
                            continue;
                        }
                        let n = &nodes[i];
                        let name = if i == 0 {
                            l.t("Außen", "Esterno").into()
                        } else {
                            format!(
                                "{}{}  {}",
                                n.layer,
                                if ends(i) { "" } else { "*" },
                                split_layer(&s.layers[n.layer - 1].name, l)
                            )
                        };
                        ui.add_sized([145., 18.], egui::Label::new(&name).truncate())
                            .on_hover_text(name);
                        for (v, d) in [
                            (n.mm, 1),
                            (n.sd, 3),
                            (m.temperature[i], 1),
                            (m.pressure[i], 0),
                            (saturation(m.temperature[i]), 0),
                            (m.stores[i], 2),
                        ] {
                            ui.label(RichText::new(l.num(v, d)).color(if m.stores[i] > 1e-8 {
                                WARN
                            } else {
                                INK
                            }));
                        }
                        ui.end_row();
                    }
                });
        });
    if (1..last).any(|i| !ends(i) && m.stores[i] > 1e-8) {
        text(
            ui,
            l.t(
                "* Tauwasser innerhalb der Schicht",
                "* Condensa nello strato",
            ),
        );
    }
}
