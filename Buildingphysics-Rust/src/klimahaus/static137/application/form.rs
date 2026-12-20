//! Write an incremental revision of the exact blank agency PDF. Never
//! accept a previously filled/signed PDF and never execute PDF actions.
use super::*;
use crate::pdf::forms::Appearance;
use lopdf::{
    Dictionary, IncrementalDocument as Pdf, Object, decode_text_string, dictionary, text_string,
};
pub const VERSION: &str = "2026.11.2";
pub fn original() -> Result<(String, String)> {
    source("1299")
}
pub(super) fn source(id: &str) -> Result<(String, String)> {
    let data: Vec<serde_json::Value> =
        serde_json::from_slice(include_bytes!("../../../../KlimaHaus-Quellen.json"))?;
    let f = &data
        .iter()
        .find(|x| x["id"] == id)
        .with_context(|| id.to_owned())?["files"][0];
    let sha = f["sha256"].as_str().context("SHA-256")?;
    ensure!(
        sha.len() == 64 && sha.bytes().all(|v| v.is_ascii_hexdigit()),
        "SHA-256"
    );
    Ok((sha.into(), f["url"].as_str().context("URL")?.into()))
}
pub(super) fn path(hash: &str) -> PathBuf {
    store::local()
        .join("KlimaHaus")
        .join("Formulare")
        .join(format!("{hash}.pdf"))
}
fn read() -> Result<Vec<u8>> {
    let (hash, _) = original()?;
    let bytes = store::read(&path(&hash), 2)?;
    ensure!(
        store::hash(&bytes) == hash,
        "Ansuchen / Domanda · {VERSION}"
    );
    Ok(bytes)
}
pub fn registered() -> bool {
    read().is_ok()
}
pub fn register(source: &Path) -> Result<String> {
    let raw = store::read(source, 2)?;
    let (hash, _) = original()?;
    ensure!(
        store::hash(&raw) == hash,
        "Leeres Ansuchen / Modulo vuoto · {VERSION} · SHA-256"
    );
    let p = path(&hash);
    fs::create_dir_all(p.parent().context("Formulare / Moduli")?)?;
    if !p.exists() {
        store::write(&p, &raw)?;
    }
    read()?;
    Ok(hash)
}
#[derive(Default)]
pub struct Draft {
    pub bytes: Vec<u8>,
    pub skipped: Vec<Field>,
    pub fields: usize,
    pub suap: bool,
}
pub(super) fn widget(doc: &Pdf, x: u32) -> Result<&Dictionary> {
    let d = doc.get_prev_documents().get_object((x, 0))?.as_dict()?;
    ensure!(
        d.get(b"Subtype")?.as_name()? == b"Widget"
            && d.get(b"Ff").and_then(Object::as_i64).unwrap_or_default() & 1 == 0,
        "Widget {x}"
    );
    Ok(d)
}
pub(super) fn update(doc: &mut Pdf, x: u32) -> Result<&mut Dictionary> {
    doc.opt_clone_object_to_new_document((x, 0))?;
    Ok(doc.new_document.get_object_mut((x, 0))?.as_dict_mut()?)
}
pub(super) fn put(
    doc: &mut Pdf,
    font: &mut Appearance,
    x: u32,
    value: &str,
    choice: Option<(usize, Object)>,
    multi: bool,
) -> Result<bool> {
    let src = widget(doc, x)?;
    let owner = match src.get(b"Parent") {
        Ok(p) => {
            let (id, gen_num) = p.as_reference()?;
            let parent = doc
                .get_prev_documents()
                .get_object((id, gen_num))?
                .as_dict()?;
            let kids = parent.get(b"Kids")?.as_array()?;
            ensure!(
                gen_num == 0 && kids.len() == 1 && kids[0].as_reference()? == (x, 0),
                "PDF · {x}"
            );
            id
        }
        Err(_) => x,
    };
    let field = doc.get_prev_documents().get_object((owner, 0))?.as_dict()?;
    ensure!(
        field
            .get(b"Ff")
            .and_then(Object::as_i64)
            .unwrap_or_default()
            & 1
            == 0,
        "PDF · {owner}"
    );
    if let Ok(max) = field.get(b"MaxLen").and_then(Object::as_i64)
        && max > 0
        && value.encode_utf16().count() > max as usize
    {
        return Ok(false);
    }
    let rect = src.get(b"Rect")?.as_array()?;
    ensure!(rect.len() == 4, "PDF · Rect");
    let width = rect[2].as_float()? - rect[0].as_float()?;
    let height = rect[3].as_float()? - rect[1].as_float()?;
    let center = src.get(b"Q").and_then(Object::as_i64).ok() == Some(1);
    let Some(stream) = font.draw(
        &mut doc.new_document,
        width,
        height,
        value,
        multi,
        center,
        choice.is_some(),
    )?
    else {
        return Ok(false);
    };
    update(doc, x)?.set("AP", dictionary! {"N"=>stream});
    let dst = update(doc, owner)?;
    if let Some((i, option)) = choice {
        ensure!(dst.get(b"FT")?.as_name()? == b"Ch", "PDF · Ch");
        dst.set("I", vec![(i as i64).into()]);
        dst.set("V", option);
        // Resetting the working copy should never silently select B2.
        dst.remove(b"DV");
    } else {
        ensure!(dst.get(b"FT")?.as_name()? == b"Tx", "PDF · Tx");
        let mut encoded = text_string(value);
        if let Object::String(_, ref mut style) = encoded {
            *style = lopdf::StringFormat::Hexadecimal
        }
        dst.set("V", encoded);
    }
    Ok(true)
}
fn select(doc: &mut Pdf, font: &mut Appearance, code: Code) -> Result<()> {
    let x = 1067;
    let src = widget(doc, x)?;
    let mut selections = Vec::new();
    for (i, q) in src.get(b"Opt")?.as_array()?.iter().enumerate() {
        let title = decode_text_string(q)?;
        if title.split_whitespace().next() == Some(code.id()) {
            selections.push((i, q.clone(), title))
        }
    }
    ensure!(selections.len() == 1, "PDF · {}", code.id());
    let (i, item, title) = selections.pop().context("PDF")?;
    ensure!(
        put(doc, font, x, &title, Some((i, item)), false)?,
        "PDF · {}",
        code.id()
    );
    Ok(())
}
fn radio(doc: &mut Pdf, parent: u32, buttons: [u32; 2], name: Option<&str>) -> Result<()> {
    let mut count = 0;
    for x in buttons {
        let b = widget(doc, x)?;
        ensure!(
            b.get(b"Parent")?.as_reference()? == (parent, 0),
            "PDF · Btn"
        );
        let states = b.get(b"AP")?.as_dict()?.get(b"N")?.as_dict()?;
        ensure!(states.has(b"Off"), "PDF · Off");
        let active = name.is_some_and(|s| states.has(s.as_bytes()));
        if active {
            count += 1;
        }
        update(doc, x)?.set(
            "AS",
            Object::Name(
                if active { name.unwrap() } else { "Off" }
                    .as_bytes()
                    .to_vec(),
            ),
        );
    }
    ensure!(count == usize::from(name.is_some()), "PDF · Btn");
    let dst = update(doc, parent)?;
    ensure!(dst.get(b"FT")?.as_name()? == b"Btn", "PDF · Btn");
    dst.set("V", Object::Name(name.unwrap_or("Off").as_bytes().to_vec()));
    Ok(())
}
pub fn fill(cfg: &Settings, fields: &Fields) -> Result<Draft> {
    let a = &cfg.application;
    a.validate()?;
    let code = a
        .code
        .filter(|c| c.standard())
        .context("Ansuchen / Domanda")?;
    ensure!(a.form.as_ref() == Some(&original()?.0), "PDF · {VERSION}");
    let bytes = read()?;
    let mut doc = Pdf::load_from(bytes.as_slice())?;
    let mut font = Appearance::new(&mut doc.new_document)?;
    let mut draft = Draft::default();
    select(&mut doc, &mut font, code)?;
    let date = cfg.audit.legal.date();
    let suap = a
        .suap
        .filter(|&s| date.is_none_or(|d| Suap::date(d) == Some(s)));
    draft.suap = suap.is_some();
    radio(
        &mut doc,
        138,
        [1070, 1076],
        suap.map(|s| match s {
            Suap::Before => "16",
            Suap::After => "6",
        }),
    )?;
    radio(
        &mut doc,
        139,
        [105, 109],
        a.recipient.map(|p| match p {
            Recipient::Private => "PersPrivata",
            _ => "PersGiuridica",
        }),
    )?;
    // Form 2026.11.2 has inverted stored values for the public split
    // payment buttons. Both remain untouched, even for public recipients.
    for &f in Field::ALL {
        if !f.group().active(a.contact, a.recipient) {
            continue;
        }
        let mut value = a.field(fields, f);
        if value.is_empty() {
            continue;
        }
        if f.is_date() {
            value = date_value(&value)?;
        }
        value = value.replace("\r\n", "\n").replace('\r', "\n");
        if put(
            &mut doc,
            &mut font,
            f.xref(),
            &value,
            None,
            f == Field::Note,
        )? {
            draft.fields += 1
        } else {
            draft.skipped.push(f)
        }
    }
    font.finish(&mut doc.new_document)?;
    doc.save_to(&mut draft.bytes)?;
    ensure!(draft.bytes.starts_with(&bytes), "PDF · {VERSION}");
    Ok(draft)
}
fn date_value(text: &str) -> Result<String> {
    Ok(date(text)
        .context("Datum / Data")?
        .format("%d/%m/%Y")
        .to_string())
}
