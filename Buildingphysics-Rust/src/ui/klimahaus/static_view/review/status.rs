//! Start with outstanding checks from the annual result. Preserve the active
//! filter and original check ID when opening and closing an evidence record.
use super::*;
use review::{Item, Review, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Filter {
    #[default]
    All,
    Pending,
    Open,
    Exact(Outcome),
}

impl Filter {
    const CHOICES: [Self; 9] = [
        Self::All,
        Self::Pending,
        Self::Exact(Outcome::Failed),
        Self::Open,
        Self::Exact(Outcome::Missing),
        Self::Exact(Outcome::Document),
        Self::Exact(Outcome::Review),
        Self::Exact(Outcome::Exception),
        Self::Exact(Outcome::Met),
    ];

    fn accepts(self, outcome: Outcome) -> bool {
        match self {
            Self::All => true,
            Self::Pending => outcome != Outcome::Met,
            Self::Open => !matches!(outcome, Outcome::Met | Outcome::Failed),
            Self::Exact(wanted) => outcome == wanted,
        }
    }

    fn caption(self, l: Lang, totals: Status) -> String {
        let (label, n) = match self {
            Self::All => (
                l.t("Alle Prüfpunkte", "Tutte le verifiche"),
                totals.met + totals.pending(),
            ),
            Self::Pending => (l.t("Handlungsbedarf", "Da risolvere"), totals.pending()),
            Self::Open => (l.t("Offen", "Aperte"), totals.open()),
            Self::Exact(outcome) => (outcome.label(l), totals.count(outcome)),
        };
        format!("{label} · {n}")
    }
}

#[derive(Default)]
pub(super) struct List {
    filter: Filter,
    query: String,
}

impl List {
    fn matching<'a>(&self, checks: &'a [Item], l: Lang) -> Vec<&'a Item> {
        let query = self.query.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        let mut selected: Vec<_> = checks
            .iter()
            .filter(|q| {
                self.filter.accepts(q.outcome)
                    && (terms.is_empty() || {
                        let key = [
                            q.label(l),
                            &q.value,
                            &q.section,
                            &q.source,
                            &q.id,
                            q.outcome.label(l),
                        ]
                        .join(" ")
                        .to_lowercase();
                        terms.iter().all(|word| key.contains(*word))
                    })
            })
            .collect();
        if self.filter == Filter::Pending {
            selected.sort_by_key(|item| match item.outcome {
                Outcome::Failed => 0,
                Outcome::Missing => 1,
                Outcome::Document => 2,
                Outcome::Review => 3,
                Outcome::Exception => 4,
                Outcome::Met => 5,
            });
        }
        selected
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        mut r: Rect,
        l: Lang,
        report: &Review,
        totals: Status,
    ) -> Option<String> {
        let mut bar = sub(
            ui,
            boxat(r.left(), r.top(), r.width(), 34.),
            "kh-rule-filter",
        );
        bar.horizontal_centered(|ui| {
            let width = (r.width() * 0.43).clamp(162., 224.);
            ComboBox::from_id_salt("kh-rule-result")
                .selected_text(self.filter.caption(l, totals))
                .width(width)
                .truncate()
                .height(310.)
                .show_ui(ui, |ui| {
                    for f in Filter::CHOICES {
                        ui.selectable_value(&mut self.filter, f, f.caption(l, totals));
                    }
                });
            let has_text = !self.query.is_empty();
            let clear = l.t("Zurücksetzen", "Azzera");
            let space = if has_text {
                if r.width() >= 510. { 111. } else { 38. }
            } else {
                0.
            };
            let w = (ui.available_width() - space - 3.).max(50.);
            let rect = boxat(
                ui.next_widget_position().x,
                ui.max_rect().center().y - 15.,
                w,
                30.,
            );
            ui.painter().rect_filled(rect, 7, WHITE);
            icon(
                ui.painter(),
                rect.left_center() + egui::vec2(16., 0.),
                "Search",
                16.,
                DIM,
            );
            let search = ui.add_sized(
                [w, 30.],
                egui::TextEdit::singleline(&mut self.query)
                    .frame(false)
                    .margin(egui::Margin {
                        left: 31,
                        right: 7,
                        top: 6,
                        bottom: 6,
                    })
                    .hint_text(
                        egui::RichText::new(
                            l.t("Prüfpunkt, Wert oder Abschnitt", "Voce, valore o sezione"),
                        )
                        .color(DIM),
                    )
                    .char_limit(180),
            );
            edge(
                ui.painter(),
                rect,
                7,
                if search.has_focus() { PET } else { LINE },
            );
            if has_text
                && ui
                    .button(if r.width() >= 510. { clear } else { "×" })
                    .on_hover_text(clear)
                    .clicked()
            {
                self.query.clear()
            }
        });
        r.min.y += 43.;
        if r.height() < 68. {
            return None;
        }
        let selected = self.matching(&report.checks, l);
        if selected.is_empty() {
            empty(
                ui,
                r,
                "ClipboardList",
                l.t("Keine passenden Prüfpunkte", "Nessuna verifica trovata"),
                l.t(
                    "Status oder Suchbegriff ändern.",
                    "Modificare lo stato o la ricerca.",
                ),
            );
            return None;
        }
        // A single-outcome filter already names the status. Keep the
        // width for the actual check when all values are placeholders.
        let has_values = selected
            .iter()
            .any(|q| !matches!(q.value.trim(), "" | "–" | "—" | "-"));
        let has_result = !matches!(self.filter, Filter::Exact(_));
        let with_section = r.width() >= 625. || !has_values || !has_result;
        let width = (r.width() - 28.).max(1.);
        let result = if has_result {
            (164. / width).clamp(0.17, 0.31)
        } else {
            0.
        };
        let section = if with_section {
            (112. / width).clamp(0.12, 0.23)
        } else {
            0.
        };
        let value = if has_values {
            ((1. - result - section) * 0.4).min(0.31)
        } else {
            0.
        };
        let mut cols = vec![(l.t("Prüfpunkt", "Voce"), 1. - value - section - result)];
        if has_values {
            cols.push((l.t("Wert", "Valore"), value));
        }
        if has_result {
            cols.push(("Status", result));
        }
        if with_section {
            cols.push((l.t("Abschnitt", "Sezione"), section));
        }
        let rows: Vec<_> = selected
            .iter()
            .map(|q| {
                let mut cells = vec![q.label(l).to_owned()];
                if has_values {
                    cells.push(q.value.clone());
                }
                if has_result {
                    cells.push(q.outcome.label(l).to_owned());
                }
                if with_section {
                    cells.push(q.section.clone());
                }
                cells
            })
            .collect();
        let id = format!("kh-137-review-{:?}-{}", self.filter, self.query.trim());
        let index = table(ui, r, &id, &cols, &rows, None)?;
        selected.get(index).map(|item| item.id.clone())
    }
}

impl ReviewEditor {
    pub(in super::super) fn annual(
        &mut self,
        ui: &mut Ui,
        r: &mut Rect,
        l: Lang,
        result: &kh::ResultSet,
    ) -> bool {
        let report = &result.review;
        if report.checks.is_empty() || r.height() < 100. {
            return false;
        }
        let totals = report.status();
        let label = l.t("Prüfpunkte", "Verifiche");
        let text = format!(
            "{} {}   ·   {} {}",
            totals.failed,
            l.t(
                "verfehlt",
                if totals.failed == 1 {
                    "non conforme"
                } else {
                    "non conformi"
                }
            ),
            totals.open(),
            l.t(
                "offen",
                if totals.open() == 1 {
                    "aperta"
                } else {
                    "aperte"
                }
            )
        );
        let rect = boxat(r.left(), r.top(), r.width(), 34.);
        r.min.y += 43.;
        let response = hit(
            ui,
            rect,
            "kh-137-review-start",
            &format!("{label} · {text}"),
        );
        let p = ui.painter();
        if response.hovered() {
            p.rect_filled(rect, 7, MINT);
        }
        let mid = rect.center().y;
        icon(
            p,
            egui::pos2(rect.left() + 12., mid),
            "ClipboardList",
            17.,
            PET,
        );
        icon(
            p,
            egui::pos2(rect.right() - 10., mid),
            "ArrowRight",
            15.,
            DIM,
        );
        let width = p.layout_no_wrap(text.clone(), bold(13.), INK).size().x;
        let x = rect.right() - 30.;
        let left = rect.left() + 29.;
        fit(
            p,
            boxat(left, rect.top(), (x - width - left - 15.).max(0.), 34.),
            label,
            bold(14.),
            INK,
        );
        right(
            p,
            x,
            mid,
            &text,
            bold(13.),
            if totals.pending() > 0 { WARN } else { INK },
        );
        let detail = format!(
            "{} {}  ·  {} {}  ·  {} {}  ·  {} {}",
            l.t("Wert fehlt", "Dato mancante"),
            totals.missing,
            l.t("Beleg fehlt", "Allegato mancante"),
            totals.documents,
            l.t("Zu prüfen", "Da verificare"),
            totals.review,
            l.t("Ausnahmen", "Deroghe"),
            totals.exceptions
        );
        if response.on_hover_text(detail).clicked() {
            self.tab = 0;
            self.focus = None;
            self.return_from = None;
            self.list = List {
                filter: if totals.pending() == 0 {
                    Filter::All
                } else {
                    Filter::Pending
                },
                query: String::new(),
            };
            return true;
        }
        if let Some(b) = report.joints.as_ref().and_then(|v| v.balance.as_ref())
            && details::balance::annual(ui, r, l, b, result)
        {
            self.tab = 8;
            self.focus = None;
            self.return_from = None;
            self.details.page = 5;
            self.details.start_at_top = true;
            return true;
        }
        if let Some(check) = result.cooling_check()
            && check.needs_review()
            && cooling(ui, r, l, &check)
        {
            self.tab = 0;
            self.focus = Some(check.item.id.clone());
            self.return_from = None;
            self.list = List::default();
            return true;
        }
        false
    }
}

fn cooling(ui: &mut Ui, r: &mut Rect, l: Lang, check: &review::sun::Cooling<'_>) -> bool {
    if r.height() < 90. {
        return false;
    }
    let title = match check.status {
        Some(true) => l.t("Sommer · laut Vorlage erfüllt", "Estate · esito positivo in G16"),
        Some(false) => l.t("Sommer · laut Vorlage nicht erfüllt", "Estate · esito negativo in G16"),
        None => l.t("Sommer · G16 offen", "Estate · G16 da verificare"),
    };
    let value = format!(
        "{} · {} · {}",
        l.t("Anlage 8", "Allegato 8"),
        check.value(),
        check.item.outcome.label(l)
    );
    let p = ui.painter();
    let space = r.width() - 64.;
    let right_width = p.layout_no_wrap(value.clone(), bold(13.), WARN).size().x;
    let left_width = p.layout_no_wrap(title.to_owned(), bold(14.), INK).size().x;
    let two = space < left_width + right_width + 12.;
    let h = if two { 50. } else { 32. };
    let area = boxat(r.left(), r.top(), r.width(), h);
    r.min.y += h + 6.;
    let response = hit(ui, area, "kh-137-summer", &format!("{title} · {value}"));
    if response.hovered() {
        p.rect_filled(area, 7, MINT);
    }
    let mid = area.center().y;
    icon(p, egui::pos2(area.left() + 12., mid), "sun", 17., PET);
    icon(
        p,
        egui::pos2(area.right() - 10., mid),
        "ArrowRight",
        15.,
        DIM,
    );
    let x = area.left() + 29.;
    let label = if two {
        boxat(x, area.top(), space, 24.)
    } else {
        boxat(x, area.top(), space - right_width, h)
    };
    fit(p, label, title, bold(14.), INK);
    if two {
        fit(
            p,
            boxat(x, area.top() + 24., space, 24.),
            &value,
            bold(13.),
            WARN,
        );
    } else {
        right(p, area.right() - 30., mid, &value, bold(13.), WARN);
    }
    response
        .on_hover_text(format!("{}\n{}", check.summary(l), check.explanation(l)))
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Outcome::{Document, Exception, Failed, Met, Missing, Review as ReviewState};

    fn report() -> Review {
        let mut r = Review::default();
        for (i, outcome) in [
            Missing,
            Met,
            Document,
            ReviewState,
            Exception,
            Failed,
            Missing,
        ]
        .into_iter()
        .enumerate()
        {
            r.checks.push(Item {
                id: format!("p-{i}"),
                de: "Gültige Unterlagen".into(),
                it: "Documenti validi".into(),
                value: format!("{i} m³"),
                source: "1327".into(),
                section: "4.6".into(),
                outcome,
            });
        }
        r
    }

    #[test]
    fn totals_match_every_filter_and_keep_failed_checks_separate() {
        let r = report();
        let totals = r.status();
        assert_eq!(
            (
                totals.met,
                totals.failed,
                totals.missing,
                totals.documents,
                totals.review,
                totals.exceptions
            ),
            (1, 1, 2, 1, 1, 1)
        );
        assert_eq!((totals.open(), totals.pending()), (5, 6));
        for filter in Filter::CHOICES {
            let list = List {
                filter,
                query: String::new(),
            };
            let n = list.matching(&r.checks, Lang::De).len();
            assert!(
                filter
                    .caption(Lang::It, totals)
                    .ends_with(&format!(" · {n}"))
            );
        }
        let list = List {
            filter: Filter::Pending,
            query: String::new(),
        };
        assert_eq!(
            list.matching(&r.checks, Lang::De)
                .iter()
                .map(|q| q.id.as_str())
                .collect::<Vec<_>>(),
            ["p-5", "p-0", "p-6", "p-2", "p-3", "p-4"]
        );
    }

    #[test]
    fn filter_uses_each_original_id_and_localized_words() {
        let r = report();
        let mut list = List {
            filter: Filter::Open,
            query: "  GÜLTIGE  4.6  BELEG   2 m³  ".into(),
        };
        let result = list.matching(&r.checks, Lang::De);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].id, "p-2");
        assert!(list.matching(&r.checks, Lang::It).is_empty());
        list.query = "validi 1327 p-5".into();
        assert!(list.matching(&r.checks, Lang::It).is_empty());
        list.filter = Filter::Pending;
        assert_eq!(list.matching(&r.checks, Lang::It)[0].outcome, Failed);
    }
}
