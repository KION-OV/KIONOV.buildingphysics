//! Write only widget IDs reviewed against the SHA-bound blank PDF.
//! Parent fields contain the editable value, their children the appearance.
use super::*;
use crate::pdf::forms::Appearance;
use lopdf::{IncrementalDocument as Pdf, Object};

pub fn original(k: Kind) -> Result<(String, String)> {
    form::source(k.source())
}
fn read(k: Kind) -> Result<Vec<u8>> {
    let (hash, _) = original(k)?;
    let data = store::read(&form::path(&hash).with_extension(k.extension()), 2)?;
    ensure!(store::hash(&data) == hash, "SHA-256 · {}", k.key());
    Ok(data)
}
pub fn registered(k: Kind) -> bool {
    read(k).is_ok()
}
pub fn register(k: Kind, path: &Path) -> Result<String> {
    let raw = store::read(path, 2)?;
    let (hash, _) = original(k)?;
    ensure!(
        store::hash(&raw) == hash,
        "Leeres Formular / Modulo vuoto · {} · SHA-256",
        k.source()
    );
    let dst = form::path(&hash).with_extension(k.extension());
    fs::create_dir_all(dst.parent().context("Formulare / Moduli")?)?;
    if !dst.exists() {
        store::write(&dst, &raw)?;
    }
    read(k)?;
    Ok(hash)
}
#[derive(Default)]
pub struct Draft {
    pub bytes: Vec<u8>,
    pub widgets: BTreeMap<u32, String>,
    pub skipped: Vec<String>,
}
struct Page {
    doc: Pdf,
    font: Appearance,
    written: BTreeSet<u32>,
    draft: Draft,
}
impl Page {
    fn text(&mut self, key: &str, x: u32, val: &str) -> Result<()> {
        if x == 0 || val.is_empty() {
            return Ok(());
        }
        ensure!(!self.draft.widgets.contains_key(&x), "PDF · {key}");
        if form::put(&mut self.doc, &mut self.font, x, val, None, false)
            .with_context(|| format!("PDF · {x} · {key}"))?
        {
            self.draft.widgets.insert(x, key.into());
        } else {
            self.draft.skipped.push(key.into());
        }
        Ok(())
    }
    fn button(&mut self, key: &str, x: u32) -> Result<()> {
        if x == 0 {
            return Ok(());
        }
        let b = form::widget(&self.doc, x)?;
        let owner = if let Ok(parent) = b.get(b"Parent") {
            let (id, generation) = parent.as_reference()?;
            let owner = self
                .doc
                .get_prev_documents()
                .get_object((id, generation))?
                .as_dict()?;
            ensure!(
                generation == 0
                    && owner
                        .get(b"Kids")?
                        .as_array()?
                        .iter()
                        .any(|q| q.as_reference().ok() == Some((x, 0))),
                "PDF · {key}"
            );
            id
        } else {
            x
        };
        let states = b.get(b"AP")?.as_dict()?.get(b"N")?.as_dict()?;
        let on = states
            .iter()
            .filter(|(k, _)| k.as_slice() != b"Off")
            .map(|(k, _)| k.clone())
            .collect::<Vec<_>>();
        ensure!(
            states.has(b"Off") && on.len() == 1 && self.written.insert(owner),
            "PDF · {x} · {key}"
        );
        let name = Object::Name(on[0].clone());
        let field = form::update(&mut self.doc, owner)?;
        ensure!(
            field.get(b"FT")?.as_name()? == b"Btn"
                && field
                    .get(b"Ff")
                    .and_then(Object::as_i64)
                    .unwrap_or_default()
                    & 1
                    == 0,
            "PDF · Btn {x}"
        );
        field.set("V", name.clone());
        form::update(&mut self.doc, x)?.set("AS", name);
        self.draft.widgets.insert(x, key.into());
        Ok(())
    }
    fn b3(&mut self, a: &Application, plan: &Fields, s: &Sheet) -> Result<()> {
        for (field, id) in b3::project(a) {
            self.text(&format!("{field:?}"), id, &a.field(plan, field))?;
        }
        if let Some(y) = a.built {
            self.text("built", 183, &y.to_string())?;
        }
        if let Some(recipient) = a.recipient {
            self.button(
                "recipient",
                if recipient == Recipient::Private {
                    5028
                } else {
                    5034
                },
            )?;
        }
        for (key, x) in b3::PREVIOUS {
            if s.marked(key) {
                self.button(key, x)?;
            }
        }
        Ok(())
    }
    fn concrete(&mut self, c: &Concrete) -> Result<()> {
        fn number(v: Option<f64>) -> Result<String> {
            let n = v.context("kg")?;
            ensure!(n.is_finite(), "kg");
            Ok(format!("{n:.8}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ","))
        }
        for r in &c.rows {
            let x = 423 + (r.row - 1) * 5;
            if r.reference {
                self.text(&format!("density_{}", r.row), x + 3, "2300")?;
            }
            self.text(&format!("mass_{}", r.row), x + 4, &number(r.mass)?)?;
        }
        self.text("kg", 483, &number(c.mass)?)?;
        self.text("t", 484, &number(c.mass.map(|m| m / 1000.))?)?;
        self.text("recycled", 485, &number(c.share)?)?;
        Ok(())
    }
}
pub fn fill(k: Kind, a: &Application, plan: &Fields) -> Result<Draft> {
    a.validate()?;
    let s = a.sheets.get(&k).context(k.format())?;
    ensure!(
        s.form.as_ref() == Some(&original(k)?.0),
        "{} · {}",
        k.format(),
        k.key()
    );
    let check = assess(k, s, a, plan);
    ensure!(
        check.may_fill(),
        "Formular prüfen / Verificare modulo · {}",
        k.key()
    );
    let bytes = read(k)?;
    if k.word() {
        return word::fill(k, s, a, plan, &bytes);
    }
    let mut doc = Pdf::load_from(bytes.as_slice())?;
    let font = Appearance::new(&mut doc.new_document)?;
    let mut page = Page {
        doc,
        font,
        written: BTreeSet::new(),
        draft: Draft::default(),
    };
    for f in fields(k, Lang::De) {
        let raw = f.value(s, a, plan);
        if raw.is_empty() || (k == Kind::B4 && b4::historic(&f.key) && s.get("basis") != "filed") {
            continue;
        }
        match f.control {
            Control::Mark if raw == "yes" => page.button(&f.key, f.widget)?,
            Control::Mark => {}
            Control::Choice => {
                let c = f.options.iter().find(|q| q.id == raw).context("PDF")?;
                page.button(&f.key, c.widget)?;
            }
            _ => page.text(&f.key, f.widget, &f.display(&raw, Lang::De))?,
        }
    }
    match k {
        Kind::B3 => page.b3(a, plan, s)?,
        Kind::B4 => {
            for (key, x) in [("thermal_angle", 78), ("pv_angle", 86)] {
                if s.marked(key) {
                    page.button(key, x)?;
                }
            }
        }
        Kind::Renewal => {}
        Kind::CertificateData | Kind::M2 | Kind::M2It => anyhow::bail!("DOCX"),
        Kind::Concrete => page.concrete(check.concrete.as_ref().context("kg")?)?,
    }
    page.font.finish(&mut page.doc.new_document)?;
    page.doc.save_to(&mut page.draft.bytes)?;
    ensure!(page.draft.bytes.starts_with(&bytes), "PDF · {}", k.source());
    Ok(page.draft)
}
