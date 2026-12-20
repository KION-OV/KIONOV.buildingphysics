use super::*;
use crate::klimahaus::static137::review::photos::Row;

pub(crate) fn write(variant: &str, items: &[Row], l: Lang) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "KlimaHaus    /    {variant}    /    {} 8 · 2.1",
            l.t("Anlage", "Allegato")
        ),
    )?;
    b.page(l.t("Fotoverzeichnis", "Elenco delle foto"));
    let copied = items.iter().filter(|v| v.issue.is_none()).count();
    b.para(
        &format!(
            "{}   {copied}    /    {}   {}",
            l.t(
                "Im Ordner Fotodokumentation",
                "Nella cartella Fotodokumentation"
            ),
            l.t("Zurückgestellt", "Escluse"),
            items.len() - copied
        ),
        PET,
    );
    b.para(l.t("Die Positionsnummer führt über den Lageplan zum Anschlusstyp in Anschluesse.pdf. Eine Typzuordnung ohne Position ist kein Beleg für weitere Ausführungsorte. Inhalt, Maßband und Bauteildicken fachlich prüfen.",
 "Il numero di posizione rimanda alla tavola e al dettaglio in Anschluesse.pdf. L’associazione al tipo non documenta gli altri punti di posa. Verificare contenuto, metro e spessori dei materiali."),SLATE);
    let head = [
        l.t("Aufnahme", "Foto"),
        l.t("Bezug", "Riferimento"),
        l.t("Lageplan", "Tavola"),
        l.t("Maßband", "Metro"),
        l.t("Bauteile oder Notiz", "Elementi o nota"),
    ];
    let cols = [109., 104., 86., 57., 161.];
    if copied > 0 {
        b.sub(l.t("Zugeordnete Aufnahmen", "Foto associate"));
        b.row(&head, &cols, true);
        for q in items.iter().filter(|r| r.issue.is_none()) {
            let mut refs = q
                .surfaces
                .iter()
                .map(|id| crate::klimahaus::static137::review::photos::surface(id).to_owned())
                .collect::<Vec<_>>();
            refs.extend_from_slice(&q.rooms);
            if let Some(binding) = &q.binding
                && !binding.note.is_empty()
            {
                refs.push(binding.note.clone())
            }
            b.wrapped_row(
                &head,
                &cols,
                &[
                    &q.filename,
                    &q.target(l),
                    &q.sheets.join(" / "),
                    q.ruler(l),
                    &refs.join(" · "),
                ],
                0.,
            );
        }
    }
    if copied < items.len() {
        b.space(107.);
        b.sub(l.t("Zurückgestellte Aufnahmen", "Foto escluse dal dossier"));
        let head = [
            l.t("Originalname", "Nome originale"),
            l.t("Zuordnung", "Riferimento"),
            l.t("Grund", "Motivo"),
        ];
        let cols = [192., 137., 188.];
        b.row(&head, &cols, true);
        for q in items.iter().filter(|r| r.issue.is_some()) {
            b.wrapped_row(&head, &cols, &[&q.name, &q.filename, q.status(l)], 0.);
        }
    }
    b.para(
        l.t(
            "Originalnamen, Dateiprüfsummen und Zuordnungen stehen in Fotoverzeichnis.csv.",
            "Nomi originali, impronte dei file e riferimenti sono in Fotoverzeichnis.csv.",
        ),
        SLATE,
    );
    b.finish()
}
