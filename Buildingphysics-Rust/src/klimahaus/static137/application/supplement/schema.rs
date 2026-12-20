use super::*;
#[derive(Clone, Debug)]
pub struct Choice {
    pub id: &'static str,
    pub title: &'static str,
    pub widget: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    Text,
    Year,
    Date,
    Count,
    Positive,
    Amount,
    Percent,
    Angle,
    Mark,
    Choice,
}
#[derive(Clone, Debug)]
pub struct Spec {
    pub key: String,
    pub title: String,
    pub group: usize,
    pub control: Control,
    pub widget: u32,
    pub options: Vec<Choice>,
    pub unit: &'static str,
    pub required: bool,
    pub default: Option<Field>,
}
impl Spec {
    pub fn validate(&self, s: &str) -> Result<()> {
        use Control::*;
        ensure!(
            s.chars().count() <= 240 && !s.chars().any(|c| c.is_control()),
            "Text / Testo"
        );
        let v = s.trim();
        if v.is_empty() {
            return Ok(());
        }
        match self.control {
            Text if matches!(self.key.as_str(), "pec" | "email") => {
                ensure!(
                    !v.chars().any(|q| q.is_whitespace())
                        && v.split_once('@').is_some_and(|(x, y)| !x.is_empty()
                            && y.contains('.')
                            && !y.contains('@')
                            && !y.starts_with('.')
                            && !y.ends_with('.')),
                    "E-Mail"
                );
            }
            Text if self.key == "zip" => ensure!(
                v.len() == 5 && v.bytes().all(|q| q.is_ascii_digit()),
                "PLZ / CAP"
            ),
            Text => {}
            Year => ensure!(
                v.len() == 4 && v.parse::<i32>().is_ok_and(|n| (1000..=2200).contains(&n)),
                "JJJJ / AAAA"
            ),
            Date => ensure!(date(v).is_some(), "JJJJ-MM-TT / AAAA-MM-GG"),
            Mark => ensure!(matches!(v, "yes" | "no"), "yes / no"),
            Choice => ensure!(self.options.iter().any(|o| o.id == v), "Auswahl / Scelta"),
            _ => {
                ensure!(
                    v.chars()
                        .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.')),
                    "Zahl / Numero"
                );
                let n: f64 = v.replace(',', ".").parse()?;
                ensure!(n.is_finite() && (0.0..1e10).contains(&n), "Zahl / Numero");
                match self.control {
                    Count => ensure!(n.fract() == 0., "Ganze Zahl / Numero intero"),
                    Positive => ensure!(n > 0., "> 0"),
                    Percent => ensure!(n <= 100., "0–100 %"),
                    Angle => ensure!(n <= 90., "0–90°"),
                    _ => {}
                }
            }
        }
        Ok(())
    }
    pub fn value(&self, s: &Sheet, a: &Application, plan: &Fields) -> String {
        let v = s.get(&self.key);
        if v.is_empty()
            && let Some(src) = self.default
        {
            return a.field(plan, src);
        }
        v.to_string()
    }
    pub fn display(&self, s: &str, l: Lang) -> String {
        match self.control {
            Control::Choice => self
                .options
                .iter()
                .find(|q| q.id == s)
                .map_or_else(|| s.to_owned(), |q| q.title.into()),
            Control::Mark if s == "yes" => l.t("Ja", "Sì").into(),
            Control::Mark if s == "no" => l.t("Nein", "No").into(),
            Control::Date => date(s)
                .map(|d| d.format("%d/%m/%Y").to_string())
                .unwrap_or_default(),
            Control::Positive
            | Control::Percent
            | Control::Angle
            | Control::Amount
            | Control::Count => s.replace('.', ","),
            _ => s.into(),
        }
    }
}
pub(super) struct List {
    pub lang: Lang,
    pub index: usize,
    pub entries: Vec<Spec>,
}
impl List {
    pub fn section(&mut self, group: usize) {
        self.index = group;
    }
    pub fn add(
        &mut self,
        k: &str,
        x: u32,
        de: &str,
        it: &str,
        control: Control,
        unit: &'static str,
        required: bool,
    ) {
        self.entries.push(Spec {
            key: k.into(),
            title: self.lang.t(de, it).into(),
            group: self.index,
            control,
            widget: x,
            options: Vec::new(),
            required,
            unit,
            default: None,
        });
    }
    pub fn text(&mut self, k: &str, x: u32, de: &str, it: &str, required: bool) {
        self.add(k, x, de, it, Control::Text, "", required);
    }
    pub fn mark(&mut self, k: &str, x: u32, de: &str, it: &str) {
        self.add(k, x, de, it, Control::Mark, "", false)
    }
    pub fn default(&mut self, src: Field) {
        self.entries.last_mut().unwrap().default = Some(src);
    }
    pub fn choice(
        &mut self,
        k: &str,
        de: &str,
        it: &str,
        options: &[(&'static str, u32, &'static str, &'static str)],
        required: bool,
    ) {
        self.add(k, 0, de, it, Control::Choice, "", required);
        self.entries.last_mut().unwrap().options = options
            .iter()
            .map(|&(id, widget, d, t)| Choice {
                id,
                widget,
                title: self.lang.t(d, t),
            })
            .collect();
    }
    pub fn yesno(&mut self, k: &str, de: &str, it: &str, yes: u32, no: u32, required: bool) {
        self.choice(
            k,
            de,
            it,
            &[("yes", yes, "Ja", "Sì"), ("no", no, "Nein", "No")],
            required,
        );
    }
}
pub fn fields(k: Kind, l: Lang) -> Vec<Spec> {
    let mut list = List {
        lang: l,
        index: 0,
        entries: vec![],
    };
    match k {
        Kind::B3 => b3::schema(&mut list),
        Kind::B4 => b4::schema(&mut list),
        Kind::Renewal => renewal::schema(&mut list),
        Kind::Concrete => concrete::schema(&mut list),
        Kind::CertificateData => word::certificate(&mut list),
        Kind::M2 | Kind::M2It => word::restrictions(&mut list),
    }
    list.entries
}
