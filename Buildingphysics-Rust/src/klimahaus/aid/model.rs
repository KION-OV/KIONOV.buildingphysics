//! Take the source at the point where it is related to a facade or
//! floor panel. A value or a repeated wall number alone is not unique.
use super::*;

fn boundary(r: &Row) -> Option<Boundary> {
    use Boundary::*;
    Some(match (r.kind, r.boundary.as_str()) {
        (Kind::Wall, "outside") => Wall,
        (Kind::Wall, "ground") => Buried,
        (Kind::Wall, "unheated") => Partition,
        (Kind::Deck, "roof") if r.tilt_deg > 1e-8 => Slope,
        (Kind::Deck, "roof") => Roof,
        (Kind::Deck, "overhang") => Overhang,
        (Kind::Deck, "ground") => Soil,
        (Kind::Deck, "unheated") if r.tilt_deg < 90. => Above,
        (Kind::Deck, "unheated") => Below,
        _ => return None,
    })
}

// Code 11 covers several kinds of ground contact. Only use the label
// supported by both the selected calculation and the geometry.
fn ground_type(inv: &Inventory, cfg: &Settings, b: Boundary, material: &str) -> Option<u8> {
    use geometry::Foundation::*;
    let detail = static137::ground::lines()
        .filter_map(|row| {
            let static137::Input::Text(name) = cfg
                .fields
                .get(&format!("{}!B{row}", static137::ground::SHEET))?
            else {
                return None;
            };
            if name != &format!("BP {material}") && name != &format!("BP {material} · 11") {
                return None;
            }
            Some(match row {
                14 | 15 | 24 | 25 => 12,
                19 | 20 => 13,
                _ => 20,
            })
        })
        .collect::<Vec<_>>();
    let derived = if b == Boundary::Below {
        Some(20)
    } else {
        match inv
            .exterior
            .as_ref()
            .map(|q| q.gauge.foundation)
            .unwrap_or_default()
        {
            Ventilated | Insulated => Some(13),
            Strip | FoamGlass | Raft => Some(12),
            Unspecified => None,
        }
    };
    match detail.as_slice() {
        [] => derived,
        [v] if derived.is_none_or(|q| q == *v) => Some(*v),
        _ => None,
    }
}

impl Aid {
    fn allocation(&mut self, vertical: bool, id: &str, code: u8) -> Option<u8> {
        let available = |r: &&Layer| (r.number <= 15) == vertical;
        if let Some(entry) = self
            .layers
            .iter()
            .filter(available)
            .find(|r| r.material.as_deref() == Some(id) && r.code == Some(code))
        {
            return Some(entry.number);
        }
        let empty = self
            .layers
            .iter_mut()
            .find(|r| (r.number <= 15) == vertical && r.material.is_none())?;
        empty.code = Some(code);
        empty.material = Some(id.into());
        empty.description = Some(static137::boundary::title(code, self.language));
        Some(empty.number)
    }

    fn component(
        &mut self,
        c: &Case,
        cfg: &Settings,
        inv: &Inventory,
        r: &Row,
        assignment: &str,
    ) -> Element {
        let l = self.language;
        let vertical = r.kind == Kind::Wall;
        let no = if vertical {
            self.vertical.len()
        } else {
            self.horizontal.len()
        } + 1;
        let id = format!("{}{no:03}", if vertical { "V" } else { "H" });
        let b = boundary(r);
        let material = c.parts.assignments.get(assignment).cloned();
        let code = b.and_then(|boundary| {
            let id = material.as_ref()?;
            if !boundary.accepts(c.parts.products.get(id)?.part.kind) {
                return None;
            }
            if !cfg.example && boundary.choices().len() > 1 && boundary.setting(id, cfg).is_none() {
                return None;
            }
            boundary.code(id, cfg).ok()
        });
        let direction = r
            .azimuth
            .filter(|v| v.is_finite())
            .map(static137::review::sun::direction);
        let mapped = code.and_then(|k| {
            if k == 11 {
                ground_type(inv, cfg, b?, material.as_deref()?)
            } else {
                Some(k)
            }
        });
        let category = mapped.and_then(|k| labels::category(k, direction, l));
        let layer = code.and_then(|k| self.allocation(vertical, material.as_deref()?, k));
        let cause = if b.is_none() {
            Some(l.t(
                "Kein Typ in der Zeichenhilfe",
                "Tipologia non disponibile nella guida",
            ))
        } else if code.is_none() {
            Some(l.t("Aufbau und Typ prüfen", "Verificare stratigrafia e tipo"))
        } else if category.is_none() {
            Some(l.t(
                "Ausrichtung oder Randbedingung prüfen",
                "Verificare orientamento o condizione al contorno",
            ))
        } else if layer.is_none() {
            Some(l.t(
                "Mehr als 15 Aufbauten in dieser Gruppe",
                "Più di 15 stratigrafie nel gruppo",
            ))
        } else {
            None
        };
        if let Some(cause) = cause {
            self.warnings.push(format!("{id} · {} · {cause}", r.id))
        }
        Element {
            id,
            floor: r.floor,
            row: no + 1,
            vertical,
            surface: r.id.clone(),
            source: r.source.clone(),
            key: r.key.clone(),
            material,
            code,
            category,
            layer,
            azimuth: r.azimuth,
            gross_m2: r.gross_m2,
            openings_m2: r.openings_m2,
            downward: r.tilt_deg > 90.,
            slope_deg: r.tilt_deg.min(180. - r.tilt_deg),
            projected_m2: None,
            checked: r.checked() && r.gross_m2 > 0.,
            stair_check: None,
            drawn: false,
        }
    }
    pub(super) fn collect(&mut self, c: &Case, cfg: &Settings, inv: &Inventory, q: &Sheets) {
        let l = self.language;
        if self.example {
            self.warnings.push(
                l.t(
                    "Beispiel mit angenommenen Angaben",
                    "Esempio con dati ipotizzati",
                )
                .into(),
            )
        }
        if self.north_deg.is_none() || self.north_assumed {
            self.warnings
                .push(l.t("Nordrichtung prüfen", "Verificare il nord").into())
        }
        if !q.shell.equal {
            self.warnings.push(
                l.t(
                    "Summe der Hüllflächen prüfen",
                    "Verificare la somma delle superfici disperdenti",
                )
                .into(),
            )
        }
        let mut wall = String::new();
        let mut opening = 0;
        for r in &q.shell.rows {
            match r.kind {
                Kind::Wall => {
                    let facet = inv.facets.get(self.vertical.len());
                    let source = facet.map_or(r.key.as_str(), |v| v.construction.as_str());
                    let mut e = self.component(c, cfg, inv, r, source);
                    e.drawn = r.checked();
                    if !e.drawn {
                        self.warnings.push(format!(
                            "{} · {}",
                            e.id,
                            l.t("Wandansicht prüfen", "Verificare il prospetto")
                        ))
                    }
                    wall = e.id.clone();
                    self.vertical.push(e);
                    opening = 0;
                }
                Kind::Door | Kind::Window => {
                    opening += 1;
                    let drawn = r.checked()
                        && self
                            .vertical
                            .len()
                            .checked_sub(1)
                            .and_then(|i| inv.facets.get(i))
                            .and_then(|v| v.shapes.get(opening))
                            .is_some_and(|s| s.label == r.id && s.key == r.source);
                    if !drawn {
                        self.warnings.push(format!(
                            "{} · {}",
                            r.id,
                            l.t("Öffnung prüfen", "Verificare l’apertura")
                        ))
                    }
                    self.apertures.push(Aperture {
                        id: r.id.clone(),
                        floor: r.floor,
                        wall: wall.clone(),
                        source: r.source.clone(),
                        door: r.kind == Kind::Door,
                        area_m2: r.area_m2,
                        drawn,
                    });
                }
                Kind::Deck | Kind::Shaft => {
                    let mut e = self.component(c, cfg, inv, r, &r.source);
                    let panel = q.volumes.iter().find(|v| v.floor == r.floor).and_then(|v| {
                        v.decks
                            .iter()
                            .find(|p| p.id == r.id && p.source == r.source)
                    });
                    e.projected_m2 = panel.and_then(|p| p.projection_m2);
                    e.checked &= panel.is_some_and(|p| p.equal && close(p.slope_deg, e.slope_deg));
                    if !e.checked {
                        self.warnings.push(format!(
                            "{} · {}",
                            e.id,
                            l.t(
                                "Projektion und Neigung prüfen",
                                "Verificare proiezione e inclinazione"
                            )
                        ))
                    }
                    self.horizontal.push(e);
                }
            }
        }
        self.levels_and_drawings(c, inv, q);
        for (used, max, name) in [
            (self.levels.len(), 17, l.t("Geschosse", "Piani")),
            (self.vertical.len(), 299, l.t("Vertikal", "Verticali")),
            (self.horizontal.len(), 299, l.t("Horizontal", "Orizzontali")),
        ] {
            if used > max {
                self.warnings.push(format!(
                    "{name} · {} {}–{} · {}",
                    l.t("Zeilen", "Righe"),
                    max + 2,
                    used + 1,
                    l.t("außerhalb der Vorlage", "oltre il modello")
                ))
            }
        }
        if self.levels.len() > 5 && self.ready_levels() {
            self.warnings.push(l.t("Mehr als fünf Geschosse. Volumen nur als Festwert in einer Arbeitskopie übernehmen.","Più di cinque piani. Trasferire il volume come valore fisso in una copia di lavoro.").into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_boundaries_do_not_invent_a_dropdown_value() {
        assert_eq!(labels::category(11, None, Lang::De), None);
        assert!(labels::category(31, None, Lang::It).is_some());
        assert_eq!(labels::category(50, Some(0), Lang::De), None);
    }
}
