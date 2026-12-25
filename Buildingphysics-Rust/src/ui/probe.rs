//! Render the same egui meshes without a GPU, using only local resources.
//! These tests exercise normal controls and keyboard shortcuts, not a mock UI.
#[cfg(test)]
mod roundtrip;
#[cfg(test)]
mod annual_weather;
#[cfg(test)]
mod contributions;
#[cfg(test)]
mod station;
#[cfg(test)]
mod seasonal;
#[cfg(test)]
mod plan_copies;
use super::{App, Page, building::Pick, frame::Dialog};
use crate::{engine::Cancel, model::*, report, store, study::*};
use anyhow::{Context as _, Result, ensure};
use egui::*;
use std::collections::HashMap;
use std::path::Path;
pub fn png_file(dir: &Path, s: &str, w: usize, h: usize, data: &[u8]) -> Result<()> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(data)?;
    }
    store::write(&dir.join(s), &bytes)
}
pub fn shot(img: &ColorImage, path: &Path) -> Result<()> {
    let (w, h) = (img.width(), img.height());
    let data = img
        .pixels
        .iter()
        .flat_map(|q| q.to_srgba_unmultiplied())
        .collect::<Vec<_>>();
    png_file(
        path.parent().unwrap_or_else(|| Path::new(".")),
        path.file_name().unwrap().to_str().context("png")?,
        w,
        h,
        &data,
    )
}
#[derive(Default)]
struct Texture {
    w: usize,
    h: usize,
    data: Vec<Color32>,
}
impl Texture {
    fn update(&mut self, delta: &egui::epaint::ImageDelta) {
        let [w, h] = delta.image.size();
        let src = match &delta.image {
            ImageData::Color(c) => c.pixels.clone(),
            ImageData::Font(f) => f.srgba_pixels(None).collect::<Vec<_>>(),
        };
        if let Some([x, y]) = delta.pos {
            for j in 0..h {
                let start = (y + j) * self.w + x;
                self.data[start..start + w].copy_from_slice(&src[j * w..(j + 1) * w])
            }
        } else {
            self.w = w;
            self.h = h;
            self.data = src
        }
    }
    fn sample(&self, uv: Pos2) -> [f32; 4] {
        let fx = (uv.x * self.w as f32 - 0.5).clamp(0., (self.w - 1) as f32);
        let fy = (uv.y * self.h as f32 - 0.5).clamp(0., (self.h - 1) as f32);
        let x = fx as usize;
        let y = fy as usize;
        let u = fx - x as f32;
        let v = fy - y as f32;
        let get = |i: usize, j: usize| {
            self.data[j.min(self.h - 1) * self.w + i.min(self.w - 1)].to_array()
        };
        let a = get(x, y);
        let b = get(x + 1, y);
        let c = get(x, y + 1);
        let d = get(x + 1, y + 1);
        std::array::from_fn(|i| {
            ((1. - u) * a[i] as f32 + u * b[i] as f32) * (1. - v)
                + ((1. - u) * c[i] as f32 + u * d[i] as f32) * v
        })
    }
}
#[derive(Default)]
pub struct Software {
    textures: HashMap<TextureId, Texture>,
}
impl Software {
    pub fn render(
        &mut self,
        ctx: &Context,
        output: FullOutput,
        w: usize,
        h: usize,
        save: bool,
    ) -> Vec<u8> {
        for (id, delta) in &output.textures_delta.set {
            self.textures.entry(*id).or_default().update(delta)
        }
        let mut pixels = if save {
            vec![255u8; w * h * 4]
        } else {
            Vec::new()
        };
        if save {
            let scale = output.pixels_per_point;
            let primitives = ctx.tessellate(output.shapes, scale);
            for item in primitives {
                let epaint::Primitive::Mesh(mesh) = item.primitive else {
                    continue;
                };
                let Some(tex) = self.textures.get(&mesh.texture_id) else {
                    continue;
                };
                let a = item.clip_rect.min * scale;
                let b = item.clip_rect.max * scale;
                let clip = Rect::from_min_max(a, b)
                    .intersect(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32)));
                if !clip.is_positive() {
                    continue;
                }
                for tri in mesh.indices.chunks_exact(3) {
                    let v0 = &mesh.vertices[tri[0] as usize];
                    let v1 = &mesh.vertices[tri[1] as usize];
                    let v2 = &mesh.vertices[tri[2] as usize];
                    let a = v0.pos * scale;
                    let b = v1.pos * scale;
                    let c = v2.pos * scale;
                    let min = a.min(b).min(c).max(clip.min);
                    let max = a.max(b).max(c).min(clip.max);
                    let ba = b - a;
                    let ca = c - a;
                    let det = ba.x * ca.y - ca.x * ba.y;
                    if det.abs() < 1e-8 {
                        continue;
                    }
                    let base = v0.color.to_array();
                    let tb = v1.color.to_array();
                    let tc = v2.color.to_array();
                    let plain = v0.uv == Pos2::ZERO && v1.uv == Pos2::ZERO && v2.uv == Pos2::ZERO;
                    for j in (min.y + 0.5) as usize..(max.y + 0.5) as usize {
                        let py = (j as f32 + 0.5) - a.y;
                        for i in (min.x + 0.5) as usize..(max.x + 0.5) as usize {
                            let px = (i as f32 + 0.5) - a.x;
                            let u = (px * ca.y - ca.x * py) / det;
                            let v = (ba.x * py - px * ba.y) / det;
                            let r = 1. - u - v;
                            if u < -0.00001 || v < -0.00001 || r < -0.00001 {
                                continue;
                            }
                            let sample = if plain {
                                [255.; 4]
                            } else {
                                tex.sample(v0.uv + (v1.uv - v0.uv) * u + (v2.uv - v0.uv) * v)
                            };
                            let rgba = |k: usize| {
                                (base[k] as f32 * r + tb[k] as f32 * u + tc[k] as f32 * v)
                                    * sample[k]
                                    / 255.
                            };
                            let alpha = rgba(3) / 255.;
                            let off = (j * w + i) * 4;
                            for k in 0..3 {
                                pixels[off + k] =
                                    (rgba(k) + pixels[off + k] as f32 * (1. - alpha) + 0.5) as u8
                            }
                        }
                    }
                }
            }
        }
        for id in output.textures_delta.free {
            self.textures.remove(&id);
        }
        pixels
    }
}
struct Rig {
    ctx: Context,
    app: App,
    width: usize,
    height: usize,
    sw: Software,
    time: f64,
    events: Vec<String>,
    labels: Vec<(String, Pos2)>,
}
impl Rig {
    fn new(s: Study) -> Self {
        let ctx = Context::default();
        let app = App::new(&ctx, s, None);
        Self {
            ctx,
            app,
            width: 1440,
            height: 900,
            sw: Software::default(),
            time: 0.,
            events: vec![],
            labels: vec![],
        }
    }
    fn feed(&mut self, events: Vec<Event>, save: bool) -> Vec<u8> {
        self.time += 0.125;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(self.width as f32, self.height as f32),
            )),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let out = self.ctx.run(raw, |ctx| self.app.paint(ctx));
        self.labels.clear();
        fn gather(s: &egui::Shape, labels: &mut Vec<(String, Pos2)>) {
            match s {
                Shape::Text(t) => {
                    labels.push((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
                }
                Shape::Vec(group) => {
                    for item in group {
                        gather(item, labels)
                    }
                }
                _ => {}
            }
        }
        for s in &out.shapes {
            gather(&s.shape, &mut self.labels)
        }
        self.sw
            .render(&self.ctx, out, self.width, self.height, save)
    }
    fn idle(&mut self) {
        self.feed(vec![], false);
    }
    fn click(&mut self, x: f32, y: f32) {
        let pos = pos2(x, y);
        self.feed(vec![Event::PointerMoved(pos)], false);
        for pressed in [true, false] {
            self.feed(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                false,
            );
        }
        self.idle();
    }
    fn click_label(&mut self, text: &str) -> Result<()> {
        self.idle();
        self.idle();
        let (_, at) = self
            .labels
            .iter()
            .rev()
            .find(|(t, _)| t.trim() == text)
            .with_context(|| format!("Beschriftung / Etichetta · {text}"))?;
        self.click(at.x, at.y);
        Ok(())
    }
    fn key(&mut self, key: Key, ctrl: bool) {
        let modifiers = if ctrl {
            Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            }
        } else {
            Modifiers::NONE
        };
        for pressed in [true, false] {
            self.feed(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                false,
            );
        }
        self.idle()
    }
    fn save(&mut self, dir: &Path, name: &str) -> Result<()> {
        self.app.note = None;
        self.feed(vec![Event::PointerGone], false);
        self.idle();
        let data = self.feed(vec![], true);
        let h = self.height;
        let w = self.width;
        ensure!(
            data.len() == 4 * w * h && data.chunks_exact(4).filter(|q| q[0] < 90).count() > w * 10,
            "Blank frame · {name}"
        );
        self.events
            .push(format!("{name} · {w} × {h} · {:?}", self.app.page));
        png_file(dir, &format!("{name}.png"), w, h, &data)?;

        // Capture the same room, slice, view and dialog in both user languages.
        // Leave the active language, project and file selection untouched afterwards.
        let original = self.app.lang();
        let other = if original == Lang::De {
            Lang::It
        } else {
            Lang::De
        };
        self.app.study.lang = other;
        self.idle();
        self.idle();
        let alternate = self.feed(vec![], true);
        self.app.study.lang = original;
        self.idle();
        self.idle();
        ensure!(
            alternate.len() == data.len() && alternate != data,
            "Unchanged language view · {name}"
        );
        let other_dir = dir.join(other.t("DE", "IT"));
        std::fs::create_dir_all(&other_dir)?;
        png_file(&other_dir, &format!("{name}.png"), w, h, &alternate)
    }
    fn expect(&mut self, ok: bool, name: &str) -> Result<()> {
        ensure!(ok, "Bedienprüfung / Prova · {name}");
        self.events.push(format!("OK · {name}"));
        Ok(())
    }
    fn nav(&mut self, page: Page) -> Result<()> {
        let i = page as usize;
        let h = self.height as f32 - 60.;
        let small = self.app.compact;
        let gap = if small {
            8.
        } else {
            (h * 0.042).clamp(25., 39.)
        };
        let step = ((h - 67. - gap * 3.) / Page::ALL.len() as f32).min(46.);
        let y = 63.
            + gap
                * if i >= 13 {
                    3.
                } else if i >= 5 {
                    2.
                } else {
                    1.
                }
            + step * (i as f32 + 0.5)
            - 1.;
        self.click(38., y);
        self.expect(
            self.app.page == page,
            &format!("{} · {:?}", page.name(self.app.lang()), self.app.lang()),
        )
    }
}


#[cfg(test)]
#[test]
fn moisture_batch_from_plan() -> Result<()> {
    use crate::library::components::{Catalogue,Bindings};
    use crate::weather::Weather;
    use serde_json::{Value,json};
    use std::{fs,thread::sleep,time::{Duration,Instant}};
    let dir=store::local().join("tests").join(store::unique());
    fs::create_dir_all(&dir)?;
    let path=dir.join("Test.bp-plan.json");
    let mut plan:Value=serde_json::from_slice(include_bytes!("../../fixtures/Plan-BZ-Synthetisch.json"))?;
    plan["meta"]=json!({"uid":"ham-ui","project":"Hof","code":"BP"});
    plan["commit"]=json!({"number":1});
    let catalog=Catalogue::parse(include_bytes!("../../fixtures/Hygro-Aufbauten.json")).unwrap();
    let mut b=Bindings::default();
    for q in Study::sample().case().model.slots().iter().filter(|q|q.key.starts_with("W-")){
        b.set(&q.key,&catalog[0]).unwrap();
    }
    plan["parts"]=json!(b);
    fs::write(&path,serde_json::to_vec(&plan)?)?;
    let mut s=Study::open(&path)?;
    s.project.site.oriented=true;
    s.project.weather=Weather::example();
    s.project.weather_site=s.project.weather_key();
    s.project.cases[0].moisture.hours=3;
    let mut q=Rig::new(s);
    q.idle();
    q.nav(Page::Hygro)?;
    q.click_label("Anschlüsse aus Plan")?;
    ensure!(q.app.in_joint_hygro());
    q.click_label("Bei Planänderung neu rechnen")?;
    ensure!(q.app.moisture_joints.follow==Some(0));
    q.click_label("Anschlüsse untersuchen")?;
    let finish=|q:&mut Rig|->Result<String>{
        ensure!(q.app.job.is_some());
        let start=Instant::now();
        while q.app.job.is_some() && start.elapsed().as_secs()<90{
            sleep(Duration::from_millis(100));q.idle();
        }
        let s=q.app.study.survey(0).context("missing batch")?;
        ensure!(s.count()==12,"{} · {:?}",s.count(),s.rows[0].status);
        Ok(s.stamp.clone())
    };
    let old=finish(&mut q)?;
    plan["commit"]["number"]=json!(2);
    b.set("W-2",&catalog[1]).unwrap();
    plan["parts"]=json!(b);
    fs::write(&path,serde_json::to_vec(&plan)?)?;
    sleep(Duration::from_millis(2150));
    q.idle();
    let new=finish(&mut q)?;
    ensure!(new!=old);
    ensure!(q.app.study.case().parts.get("W-2")==Some(&catalog[1]));
    q.app.study.lang=Lang::It;
    q.idle();
    q.click_label("Analizza nodi")?;
    q.click_label("Interrompi calcolo")?;
    for _ in 0..50{q.idle();if q.app.job.is_none(){break}sleep(Duration::from_millis(40));}
    ensure!(q.app.job.is_none() && q.app.study.survey(0).unwrap().stamp==new);
    Ok(())
}

/// Test the public app entry with two locales, live controls and project files.
pub fn run(dir: &Path, solve: bool) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut s = Study::sample();
    s.preset()?;
    if solve {
        for case in 0..2 {
            let m = &mut s.project.cases[case].moisture;
            m.three_d = case == 1;
            m.cut = case == 1;
            let rec = crate::study::calculate(
                &s.project,
                case,
                s.zone,
                Method::Hygro,
                &dir.join("Laeufe"),
                &Cancel::default(),
            )?;
            ensure!(s.insert(rec), "Hygro3D");
        }
    }
    let mut q = Rig::new(s);
    q.idle();
    q.idle();
    let small = q.ctx.style().text_styles[&TextStyle::Small].size;
    q.expect(
        small >= 12. && q.labels.iter().any(|(t, _)| t == "Thermische Zonen"),
        "Lesbarer Hinweis zur Berechnungsgeometrie",
    )?;
    q.save(dir, "01-Gebaeude")?;
    q.app.view.zoom = 1.75;
    q.idle();
    q.click_label("F-21 zeigen")?;
    q.expect(
        q.app.view.zoom == 1. && q.app.study.opening == Some(21),
        "F-21 im eingepassten Gebäude zeigen",
    )?;
    q.click(32., 29.);
    q.expect(q.app.compact, "Menü einklappen")?;
    q.save(dir, "Kompakt")?;
    q.click(32., 29.);
    q.expect(!q.app.compact, "Menü ausklappen")?;
    q.key(Key::F1, false);
    q.expect(q.app.dialog == Some(Dialog::Help), "Hilfe F1")?;
    q.save(dir, "Hilfe")?;
    q.expect(
        q.labels.iter().any(|(s, _)| s == "Lizenz und Quellcode")
            && !q.labels.iter().any(|(s, _)| s.starts_with("SHA-256 · ")),
        "Hilfe zeigt die Lizenz und blendet lokale Pfade zunächst aus",
    )?;
    q.click_label("Lokale Pfade und Datenquellen")?;
    q.idle();
    q.idle();
    q.expect(
        q.labels.iter().any(|(s, _)| s.starts_with("SHA-256 · ")),
        "Hilfe zeigt die Prüfsumme nach dem Aufklappen",
    )?;
    q.key(Key::Escape, false);
    q.key(Key::K, true);
    q.expect(
        q.app.query.is_empty() && q.app.dialog == Some(Dialog::Search),
        "Suche ohne Eingabe",
    )?;
    q.feed(vec![Event::Text("zzzz-nicht-vorhanden-125".into())], false);
    q.key(Key::Enter, false);
    q.expect(
        q.app.dialog == Some(Dialog::Search),
        "Kein Treffer öffnet kein Projekt",
    )?;
    q.save(dir, "Suche-leer")?;
    q.key(Key::Escape, false);
    q.key(Key::K, true);
    q.feed(vec![Event::Text("F-2".into())], false);
    q.key(Key::ArrowDown, false);
    q.key(Key::Enter, false);
    q.expect(
        q.app.study.opening == Some(24),
        "Suche · zweiter Treffer F-24",
    )?;
    q.app.view.choose(&mut q.app.study, Pick::Opening(21));
    q.click(1398., 123.);
    q.expect(q.app.dialog == Some(Dialog::Edit), "Stift aus Plan A")?;
    q.key(Key::Escape, false);
    q.expect(q.app.study.selected == 0, "Esc bleibt auf A")?;
    q.click(364., 826.);
    q.expect(q.app.view.tab == 1, "Grundriss per Klick")?;
    q.save(dir, "02-Grundriss")?;
    q.click(290., 826.);
    q.click(1008., 124.);
    q.expect(q.app.study.selected == 1, "Variante B")?;
    q.save(dir, "03-Entwurf")?;
    q.click(1398., 123.);
    q.expect(q.app.dialog == Some(Dialog::Edit), "Öffnung bearbeiten")?;
    q.save(dir, "04-Masse")?;
    q.key(Key::Escape, false);
    q.expect(q.app.dialog.is_none(), "Escape")?;
    q.key(Key::K, true);
    q.expect(q.app.dialog == Some(Dialog::Search), "Ctrl K")?;
    q.feed(vec![Event::Text("Akustik".into())], false);
    q.save(dir, "05-Suche")?;
    q.key(Key::Enter, false);
    q.expect(
        q.app.page == Page::Sound && q.app.dialog.is_none(),
        "Suche und Eingabe",
    )?;
    let names = [
        "Modell",
        "Bauteile",
        "Materialien",
        "Zonen",
        "Standort",
        "Waerme",
        "Bruecke",
        "Wetter",
        "Hygro",
        "Energie",
        "Raumklima",
        "Licht",
        "Akustik",
        "Varianten",
        "Pruefstand",
        "Nachweise",
        "Bericht",
        "KlimaHaus",
    ];
    for (i, p) in Page::ALL.into_iter().enumerate() {
        q.nav(p)?;
        if p == Page::Bridge {
            q.app.joint.mode=0;
            q.save(dir,"Anschluesse")?;
            q.app.joint.mode=1;
            q.save(dir,"Anschluesse-3D")?;
            q.app.joint.mode=2;
            q.app.slice = usize::MAX;
            q.app.cell = usize::MAX
        }
        if p == Page::Hygro {
            q.app.slice = 2;
            q.app.variable = 1
        }
        if p == Page::Climate {
            // The default result pane depends on the local workbook and may still be loading.
            // Show model data that is available on every installation.
            q.click_label("Hülle")?;
            q.idle();
            q.expect(
                q.labels.iter().any(|(s, _)| s.contains("Konturvolumen")),
                "KlimaHaus · Hüllflächen und Konturvolumen",
            )?;
        }
        q.save(dir, &format!("{:02}-{}", i + 6, names[i]))?;
        if p == Page::Review {
            for id in ["north", "materials", "use"] {
                let message = crate::model::question_text(id, q.app.lang());
                q.expect(
                    message != id && q.labels.iter().any(|(s, _)| s == message)
                        && !q.labels.iter().any(|(s, _)| s == id),
                    &format!("Prüfstand · {message}"),
                )?;
            }
        }
        if p == Page::Materials {
            for (k, (label, name)) in [
                ("Retention", "Retention"),
                ("Flüssigtransport", "Fluessigtransport"),
                ("Dampf", "Dampf"),
            ]
            .into_iter()
            .enumerate()
            {
                q.click_label(label)?;
                q.expect(q.app.subtab == k + 1, name)?;
                q.save(dir, name)?;
            }
        }
        if p == Page::Bridge {
            q.app.chart = 3;
            q.save(dir, "3D-Bruecke")?;
        }
        if p == Page::Climate {
            q.click_label("Pläne")?;
            for (tab, prefix, name) in [
                ("Grundriss", "KH-02-0", "KH-Grundriss"),
                ("Schnitt", "KH-04-", "KH-Schnitt"),
                ("Fassade", "KH-05-", "KH-Fassade"),
            ] {
                q.click_label(tab)?;
                q.idle();
                q.expect(
                    q.labels.iter().any(|(s, _)| s.contains(prefix)),
                    &format!("KlimaHaus · {tab} · {prefix}"),
                )?;
                q.save(dir, name)?;
            }
        }
        if p == Page::Hygro && solve {
            q.app.chart = 3;
            q.save(dir, "3D-Hygro")?;
            q.app.chart = 0;
            q.app.frame = 3;
            q.app.variable = 1;
            q.app.cell = 4;
            q.app.slice = 1;
            q.nav(Page::Weather)?;
            q.nav(Page::Hygro)?;
            q.expect(
                q.app.frame == 3 && q.app.variable == 1 && q.app.cell == 4 && q.app.slice == 1,
                "Hygro Rückkehr",
            )?;
        }
        if p == Page::Sound {
            for k in 0..6 {
                let x = 252. + 3. + ((800. - 6.) / 6.) * (k as f32 + 0.5);
                q.click(x, 174.);
                q.expect(q.app.sound_case == k, &format!("Akustik {k}"))?;
                q.save(dir, &format!("Schall-{}", k + 1))?;
            }
            q.click(288., 175.);
            q.click(910., 224.);
            q.expect(q.app.subtab == 3, "Schallwege")?;
            q.save(dir, "Schall-3D")?;
            q.click(300., 224.);
        }
    }
    q.click(1169., 29.);
    q.expect(q.app.lang() == Lang::It, "Italiano")?;
    q.save(dir, "CasaClima")?;
    q.nav(Page::Report)?;
    q.save(dir, "Relazione")?;
    q.width = 1280;
    q.height = 720;
    q.idle();
    for p in Page::ALL {
        q.nav(p)?;
        if matches!(p, Page::Model | Page::Bridge | Page::Sound) {
            q.save(dir, &format!("IT-{p:?}"))?
        }
    }
    q.width = 720;
    q.height = 680;
    q.idle();
    q.nav(Page::Model)?;
    q.save(dir, "Schmal")?;
    q.click(585., 87.);
    q.expect(q.app.show_details, "Eigenschaften im schmalen Fenster")?;
    q.save(dir, "Schmal-Details")?;
    q.key(Key::Escape, false);
    q.width = 660;
    q.height = 540;
    q.idle();
    q.save(dir, "Minimum")?;
    q.nav(Page::Sound)?;
    q.app.sound_case = 0;
    q.app.subtab = 3;
    q.idle();
    q.save(dir, "Minimum-Schall")?;
    q.nav(Page::Weather)?;
    q.nav(Page::Sound)?;
    q.expect(q.app.subtab == 3, "Schallwege erhalten")?;
    q.nav(Page::Model)?;
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.key(Key::S, true);
    q.expect(q.app.dialog == Some(Dialog::Save), "Ctrl S")?;
    let file = dir.join("Esempio.kionovbp");
    q.app.filename = file.display().to_string();
    q.key(Key::Enter, false);
    q.expect(file.exists() && q.app.dialog.is_none(), "Projekt speichern")?;
    q.key(Key::N, true);
    q.expect(q.app.dialog == Some(Dialog::New), "Ctrl N")?;
    q.key(Key::Escape, false);
    q.key(Key::O, true);
    q.expect(q.app.dialog == Some(Dialog::Project), "Ctrl O")?;
    q.key(Key::Escape, false);
    q.feed(vec![], false);
    let reopen = Study::open(&file)?;
    q.app.receive(file);
    q.expect(
        q.app.study.records.len() == reopen.records.len() && q.app.lang() == Lang::It,
        "Ergebnisse und Sprache nach Öffnen",
    )?;
    for (lang, name) in [(Lang::De, "Deutsch"), (Lang::It, "Italiano")] {
        let dir = dir.join(name);
        report::export(&reopen, &dir, lang)?;
        let prefix = lang.t("Arbeitsbericht-DE", "Relazione-IT");
        let joints = lang.t("Anschluesse-DE.csv", "Nodi-IT.csv");
        q.expect(dir.read_dir()?.count() == 4 && dir.join(joints).is_file()
            && ["csv","pdf","json"].iter().all(|ext| dir.join(format!("{prefix}.{ext}")).is_file()), name)?
    }
    q.app.study.lang = Lang::De;
    q.app.view.choose(&mut q.app.study, Pick::Opening(21));
    q.app.choose_case(1);
    q.nav(Page::Model)?;
    q.click(1398., 123.);
    q.expect(
        q.app.dialog == Some(Dialog::Edit),
        "F-21 für Geometrieprüfung öffnen",
    )?;
    q.click_label("2200 mm")?;
    q.key(Key::A, true);
    q.feed(vec![Event::Text("2100".into())], false);
    q.key(Key::Enter, false);
    q.expect(
        (q.app.edit[0] - 2100.).abs() < 1e-6,
        &format!("F-21 Tastatureingabe · {} mm", q.app.edit[0]),
    )?;
    q.click_label("Änderung übernehmen")?;
    q.expect(
        q.app.dialog.is_none()
            && q.app.dirty
            && ((q.app.study.case().model.opening(21).unwrap().1.area - 3.15).abs() < 1e-9),
        "F-21 per Dialog auf 2,10 m ändern",
    )?;
    q.expect(
        (q.app.study.project.cases[0]
            .model
            .opening(21)
            .unwrap()
            .1
            .area
            - 3.)
            .abs()
            < 1e-9,
        "Referenz A unverändert",
    )?;
    q.expect(
        q.app.study.output(Method::Heat).is_none() && q.app.study.output(Method::Bridge).is_some(),
        "Nur betroffene Werte ungültig",
    )?;
    q.nav(Page::Heat)?;
    q.click(1245., 831.);
    let start = std::time::Instant::now();
    while q.app.job.is_some() && start.elapsed().as_secs() < 15 {
        q.idle();
        std::thread::sleep(std::time::Duration::from_millis(5))
    }
    q.expect(
        q.app.study.output(Method::Heat).is_some(),
        "Neu berechnen per Schaltfläche",
    )?;
    q.key(Key::N, true);
    q.key(Key::Enter, false);
    q.expect(
        q.app.dialog == Some(Dialog::Replace),
        "Schutz bei ungespeicherten Änderungen",
    )?;
    q.key(Key::Escape, false);
    q.expect(
        q.app.dialog.is_none() && q.app.dirty && q.app.study.project.sample,
        "Abbrechen erhält den alten Stand",
    )?;
    q.nav(Page::Model)?;
    q.click_label("W-05")?;
    q.expect(matches!(q.app.view.pick, Pick::Wall(5)), "Außenwand wählen")?;
    q.click_label("Fenster einsetzen")?;
    q.expect(
        q.app.add_window.is_some() && q.app.dialog == Some(Dialog::Edit),
        "Zusätzliches Fenster anlegen",
    )?;
    q.save(dir, "Fenster-Einsetzen")?;
    let before = q.app.study.case().model.openings().count();
    q.click_label("Änderung übernehmen")?;
    q.expect(
        q.app.dialog.is_none() && q.app.study.case().model.openings().count() == before + 1,
        "Freier Wandabschnitt und neue Öffnung",
    )?;
    q.save(dir, "Fenster-Neu")?;
    q.events.push("Ende · OK".into());
    store::write(
        &dir.join("Bedienpruefung.txt"),
        q.events.join("\n").as_bytes(),
    )?;
    Ok(())
}

#[cfg(test)]
mod library_flow {
    use super::*;
    fn prefix(q: &mut Rig, starts: &str) -> Result<()> {
        q.idle();
        q.idle();
        let text = q
            .labels
            .iter()
            .rev()
            .find(|(t, _)| t.starts_with(starts))
            .with_context(|| format!("Label {starts}"))?
            .0
            .clone();
        q.click_label(&text)
    }
    fn capture(q: &mut Rig, name: &str) -> Result<()> {
        if let Some(path) = std::env::var_os("BP_COMPONENT_SHOTS") {
            let folder = std::path::PathBuf::from(path);
            std::fs::create_dir_all(&folder)?;
            q.save(&folder, name)?;
        }
        Ok(())
    }
    #[test]
    fn assign_by_object_save_reload_and_cancel() -> Result<()> {
        let mut s = Study::sample();
        s.selected = 1;
        s.zone = 0;
        let mut q = Rig::new(s);
        q.idle();
        q.idle();
        q.nav(Page::Parts)?;
        q.click_label("Bibliothek öffnen")?;
        ensure!(q.app.parts_ui.is_some(), "Bibliothek");
        q.click_label("Passende Maße")?;
        q.click_label("Zuordnen")?;
        let n = q.app.parts_ui.as_ref().unwrap().draft.assignments.len();
        ensure!(n == 12, "Wände {n}");
        prefix(&mut q, "W-01 · ")?;
        prefix(&mut q, "AW01 · ")?;
        prefix(&mut q, "AW02 · ")?;
        q.click_label("Zuordnen")?;
        ensure!(
            q.app.study.case().parts.is_empty(),
            "Nicht vorzeitig übernehmen"
        );
        capture(&mut q, "Wandmix")?;
        for (prefix_text, name) in [
            ("Geschossdecke (", "Decken"),
            ("Dach (", "Dach"),
            ("Bodenplatte (", "Boden"),
            ("Fenster (", "Fenster"),
            ("Innenwand (", "Innen"),
            ("Tür (", "Tueren"),
        ] {
            prefix(&mut q, prefix_text)?;
            q.click_label("Alle Treffer")?;
            q.click_label("Zuordnen")?;
            capture(&mut q, name)?;
        }
        q.click_label("Übernehmen")?;
        ensure!(q.app.parts_ui.is_none(), "Übernahme");
        let s = &q.app.study;
        ensure!(s.project.cases[0].parts.is_empty(), "Referenz");
        ensure!(
            s.case().parts.get("W-1").context("W-1")?.part.id == "AW02",
            "W-1"
        );
        ensure!(
            s.case().parts.get("W-2").context("W-2")?.part.id == "AW01",
            "W-2"
        );
        ensure!(
            s.case().parts.assignments.len() == s.case().model.inventory().0.len(),
            "Vollständigkeit"
        );
        let temp = std::env::temp_dir().join(format!("{}.kionovbp", store::unique()));
        s.save(&temp)?;
        let reopened = Study::open(&temp)?;
        ensure!(s.case().parts == reopened.case().parts, "Zuordnungen");
        std::fs::remove_file(temp)?;
        let r = crate::study::calculate(
            &s.project,
            1,
            0,
            Method::Heat,
            Path::new("."),
            &Cancel::default(),
        )?;
        ensure!(q.app.study.insert(r), "Berechnung");
        capture(&mut q, "Bauteilliste")?;
        q.click_label("Schallwerte")?;
        ensure!(q.app.subtab == 3, "Schallwerte");
        q.click_label("125 Hz")?;
        ensure!(q.app.band == 1, "Oktave");
        capture(&mut q, "Schallwerte")?;
        q.click_label("Bibliothek öffnen")?;
        ensure!(q.app.parts_ui.is_some(), "Zuordnung aus der Oktavtabelle");
        q.key(Key::Escape, false);
        q.nav(Page::Heat)?;
        capture(&mut q, "Waermebilanz")?;
        q.click_label("Wand im Detail")?;
        capture(&mut q, "Detail")?;
        q.app.study.lang = Lang::It;
        q.key(Key::K, true);
        q.feed(vec![Event::Text("libreria".into())], false);
        q.key(Key::Enter, false);
        ensure!(q.app.parts_ui.is_some(), "Ricerca");
        q.click_label("Rimuovi")?;
        q.key(Key::Escape, false);
        q.click_label("Scarta")?;
        ensure!(
            q.app.parts_ui.is_none() && q.app.study.case().parts == reopened.case().parts,
            "Annulla"
        );
        Ok(())
    }

    #[test]
    fn editor_duplicate_and_exchange_revision() -> Result<()> {
        use crate::library::components::Catalogue;
        let mut study = Study::new(crate::model::Project::new_room("Dicken", 6., 4., 3.)?);
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.idle();
        q.nav(Page::Parts)?;
        q.click_label("Bibliothek öffnen")?;
        q.click_label("Alle Treffer")?;
        q.click_label("Zuordnen")?;
        prefix(&mut q, "W-01 · ")?;
        q.click_label("Eigene Fassung anlegen")?;
        q.click_label("Duplizieren")?;
        let source = q
            .labels
            .iter()
            .rev()
            .find(|(t, _)| t == "Quelle")
            .context("Quelle")?
            .1;
        q.click(source.x + 100., source.y);
        q.feed(
            vec![Event::Text(
                "Synthetischer Aufbau / Esempio sintetico".into(),
            )],
            false,
        );
        q.idle();
        q.idle();
        capture(&mut q, "Eigene-Fassung")?;
        q.click_label("Fassung anlegen")?;
        ensure!(
            q.app.parts_ui.as_ref().unwrap().error.is_empty(),
            "{}",
            q.app.parts_ui.as_ref().unwrap().error
        );
        q.click_label("Zuordnen")?;
        q.click_label("Gleicher Aufbau")?;
        let draft = &q.app.parts_ui.as_ref().unwrap().draft;
        let new = draft.get("W-1").context("W-1")?.clone();
        ensure!(
            new.part.revision == 2 && new.part.layers.len() == 5 && new.part.r_db.is_none(),
            "Version"
        );
        ensure!(draft.get("W-2").context("W-2")?.part.revision == 1, "W-2");
        q.click_label("Datei")?;
        q.idle();
        q.idle();
        let file = std::env::temp_dir().join(format!("Test KIONOV {}.json", store::unique()));
        let select = q
            .labels
            .iter()
            .rev()
            .find(|(t, _)| t == "Lokale Datei (.json)")
            .context("Pfad")?
            .1;
        q.click(select.x, select.y);
        q.feed(vec![Event::Text(file.display().to_string())], false);
        q.idle();
        q.click_label("Speichern")?;
        let products = Catalogue::load(&file).map_err(anyhow::Error::msg)?;
        ensure!(products == vec![new], "Datei");
        std::fs::remove_file(file)?;
        q.click_label("Übernehmen")?;
        let case = q.app.study.case();
        let slots = case.model.inventory();
        ensure!(
            (slots.0["W-1"].mm.unwrap() - 370.).abs() < 1e-8,
            "W-1 Stärke"
        );
        ensure!(
            (slots.0["W-2"].mm.unwrap() - 360.).abs() < 1e-8,
            "W-2 Stärke"
        );
        ensure!(
            q.app.study.project.cases[0].parts.is_empty(),
            "A bleibt frei"
        );
        Ok(())
    }
    #[test]
    fn desktop_and_compact_library_controls() -> Result<()> {
        let mut q = Rig::new(Study::sample());
        q.idle();
        q.nav(Page::Parts)?;
        q.click_label("Bibliothek öffnen")?;
        ensure!(q.app.parts_ui.is_some(), "Bibliothek A");
        q.idle();
        q.idle();
        ensure!(
            !q.labels.iter().any(|(t, _)| t == "Zuordnen"),
            "A darf nicht bearbeitet werden"
        );
        q.key(Key::Escape, false);
        q.click_label("In B zuordnen")?;
        ensure!(
            q.app.study.selected == 1 && q.app.parts_ui.is_some(),
            "B fehlt"
        );
        q.app.study.lang = Lang::It;
        for (w, h) in [
            (1440, 900),
            (1280, 720),
            (1024, 640),
            (720, 680),
            (660, 540),
        ] {
            q.width = w;
            q.height = h;
            q.feed(vec![Event::PointerGone], false);
            for _ in 0..4 {
                q.idle();
            }
            let pos = q
                .labels
                .iter()
                .rev()
                .find(|(t, _)| t == "Applica")
                .context("Applica")?
                .1;
            ensure!(
                pos.x > 0. && pos.y > 0. && pos.x < w as f32 - 22. && pos.y < h as f32 - 10.,
                "{w} {h} {pos:?}"
            );
            capture(&mut q, &format!("Libreria-{w}"))?;
        }
        q.click_label("Tipo")?;
        q.idle();
        q.idle();
        capture(&mut q, "Libreria-compatto")?;
        ensure!(
            q.labels.iter().any(|(t, _)| t.starts_with("AW01")),
            "Anteprima"
        );
        q.click_label("Chiudi")?;
        ensure!(q.app.parts_ui.is_none(), "Chiudi");
        Ok(())
    }
}
#[test]
fn localized_plan_questions_keep_the_original_inputs() -> Result<()> {
    let study = Study::sample();
    let original = study.case().model.questions.clone();
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Review)?;
    for linked in [false, true] {
        q.app.study.project.plan_inputs = linked.then(|| serde_json::json!({}));
        for lang in [Lang::De, Lang::It] {
            q.app.study.lang = lang;
            q.idle();
            q.idle();
            let report = crate::report::checks(&q.app.study, lang);
            for id in ["north", "materials", "use"] {
                let message = crate::model::question_text(id, lang);
                ensure!(message != id);
                let mut labels = q.labels.iter().filter(|(s, _)| s == message);
                let (_, pos) = labels.next().with_context(|| format!("{lang:?} · {id}"))?;
                ensure!(pos.y < q.height as f32 - 40. && labels.next().is_none());
                ensure!(!q.labels.iter().any(|(s, _)| s == id));
                ensure!(report.iter().filter(|s| *s == message).count() == usize::from(linked));
                ensure!(!report.iter().any(|s| s == id));
            }
            let custom = "Plan 03 · Maß 2,10 m";
            ensure!(crate::model::question_text(custom, lang) == custom);
            ensure!(q.app.study.case().model.questions == original);
        }
    }
    Ok(())
}

#[test]
fn klimahaus_drawings() -> Result<()> {
    let path=std::env::var_os("KIONOV_KH_TEST_STUDY");
    let study=if let Some(file)=&path{Study::open(Path::new(file))?}else{Study::sample()};
    let mut q=Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    let save=|q:&mut Rig,name:&str|->Result<()>{
        if let Some(dir)=std::env::var_os("KIONOV_KH_TEST_DIR"){
            let dir=Path::new(&dir);
            std::fs::create_dir_all(dir)?;
            q.save(dir,name)?;
        }
        Ok(())
    };
    for (lang,labels) in [(Lang::De,["Grundriss","Schnitt","Fassade","Positionen","Details","Zur Position"]),
                         (Lang::It,["Pianta","Sezione","Facciata","Posizioni","Dettagli","Torna alla posizione"])] {
        q.app.study.lang=lang;
        q.app.study.selected=usize::from(lang==Lang::It);
        for (i,prefix) in ["KH-02-0","KH-04-","KH-05-","KH-08-"].into_iter().enumerate(){
            q.click_label(labels[i])?;
            q.idle();
            if path.is_none()&&i==3{break;}
            ensure!(q.labels.iter().any(|(t,_)|t.contains(prefix)),"{prefix} {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            save(&mut q,&format!("Plan-{lang:?}-{i}"))?;
        }
        if path.is_some(){
            q.idle();
            let at=q.labels.iter().find(|(t,p)|t.starts_with("J-")&&p.x<1100.).context("Positionsnummer fehlt")?.1;
            q.click(at.x,at.y);
            q.idle();
            ensure!(q.labels.iter().any(|(s,_)|s==labels[5]),"Rückweg zum Plan");
            save(&mut q,&format!("Plan-{lang:?}-4"))?;
            q.click_label(labels[5])?;
            q.idle();
            ensure!(q.labels.iter().any(|(s,_)|s.contains("KH-08-")),"Positionsplan");
        }
    }
    q.width=980;q.height=720;
    q.idle();q.click_label("Pianta")?;q.idle();
    save(&mut q,"Plan-Kompakt")?;
    Ok(())
}
#[test]
fn klimahaus_tabs() -> Result<()> {
    let path=std::env::var_os("KIONOV_KH_TEST_STUDY");
    let study=match &path {
        Some(file)=>Study::open(Path::new(file))?,
        None=>Study::sample()
    };
    let mut q=Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    for (lang,labels,markers) in [
        (Lang::De,["Hülle","Schätzung","Anlagenkosten","Nachweise"],["Konturvolumen","Wetterjahr UTC","Kapitalwert","Quellenlink kopieren"]),
        (Lang::It,["Involucro","Stima","Costi impianti","Documenti"],["Volume contorno","Anno meteo UTC","VAN","Copia link alla fonte"])
    ]{
        q.app.study.lang=lang;
        for (i,label) in labels.iter().enumerate(){
            // The navigation rail also contains "Nachweise". Exercise the tab inside the page.
            q.idle();
            q.idle();
            let at=q.labels.iter().find(|(t,p)|t.trim()==*label && p.x>250. && p.y<if i==2{310.}else{210.}).context("KlimaHaus tab")?.1;
            q.click(at.x,at.y);
            q.idle();
            if path.is_none() && i == 0 {
                let inv = crate::klimahaus::derive(&q.app.study.project, q.app.study.case())?;
                for id in ["cap-thickness", "foundation", "north", "use"] {
                    let message = inv.issue_text(id, lang);
                    ensure!(message != id && q.labels.iter().any(|(s, _)| s == &message), "{lang:?} · {id}");
                }
                let volume = super::pages::n(lang, inv.totals.net_m3, 2, "m³");
                ensure!(q.labels.iter().any(|(s, _)| s == &volume), "{volume}");
            }
            if path.is_some()||i==0||i==3{
                ensure!(q.labels.iter().any(|(t,_)|t.contains(markers[i])),"{label} · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            }
            if let Some(dir)=std::env::var_os("KIONOV_KH_TEST_DIR"){
                let dir=Path::new(&dir);std::fs::create_dir_all(dir)?;
                q.save(dir,&format!("KH-{i}-{lang:?}"))?;
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires a study with a checked annual reference and the local 1.3.7 template"]
fn klimahaus_137_screen() -> Result<()> {
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let study=Study::open(Path::new(&source))?;
    let mut q=Rig::new(study);
    q.app.path=Some(source.into());
    q.app.study.lang=Lang::De;
    q.app.study.selected=0;
    q.idle();
    q.nav(Page::Climate)?;
    fn loaded(q:&mut Rig,marker:&str)->Result<()> {
        let start=std::time::Instant::now();
        loop {
            q.idle();
            if q.labels.iter().any(|(s,_)|s.contains(marker)){return Ok(())}
            ensure!(start.elapsed().as_secs()<60&&!q.labels.iter().any(|(s,_)|s=="Eingaben prüfen"),
                "missing {marker} · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
    }
    loaded(&mut q,"Rechenklasse")?;
    q.save(dir,"Statik-A")?;
    ensure!(q.labels.iter().any(|(s,_)|s=="ProCasaClima"),"reference");
    q.click_label("Klimastandort und Nutzung")?;
    loaded(&mut q,"Gebäudenutzung")?;
    q.save(dir,"Standort-A")?;
    q.click_label("Eingabefelder")?;
    q.save(dir,"Eingaben-A")?;
    q.click_label("Modell und Hinweise")?;
    q.save(dir,"Modell-A")?;
    let choices = q.labels.iter().filter(|(s,p)|s=="Typ bestätigen" && p.y<837.).map(|(_,p)|p.x).collect::<Vec<_>>();
    ensure!(choices.len()>=3 && choices.iter().all(|x|*x<1035.&&(*x-choices[0]).abs()<3.), "aligned type controls · {choices:?}");
    ensure!(q.labels.iter().any(|(s,p)|s=="Monatswerte" && p.y<784.), "monthly link above footer");
    q.click_label("Monatswerte")?;
    q.save(dir,"Monate-A")?;
    ensure!(q.labels.iter().any(|(s,_)|s=="Ergebnis"),"monthly link stayed in KlimaHaus");
    q.click_label("Ergebnis")?;
    q.app.study.selected=1;
    q.idle();
    loaded(&mut q,"Rechenklasse")?;
    q.save(dir,"Statik-B")?;
    q.click_label("Anforderungen")?;
    q.save(dir,"Regeln-B")?;
    q.click_label("Annahmen")?;
    q.save(dir,"Annahmen-B")?;
    q.click_label("Messwerte")?;
    q.save(dir,"Messwerte-B")?;
    q.click_label("Excel-Abgleich")?;
    q.save(dir,"Excel-B")?;
    q.click_label("ProCasaClima und XLSX")?;
    loaded(&mut q,"Antrag zuordnen")?;
    q.save(dir,"Uebergabe-B")?;
    q.app.study.lang=Lang::It;q.idle();q.idle();
    loaded(&mut q,"Associa alla domanda")?;
    q.save(dir,"Consegna-B")?;
    q.app.study.lang=Lang::De;q.idle();q.idle();
    q.click_label("Ergebnis")?;
    for (width,height) in [(1280,720),(940,720),(720,640)]{
        q.width=width;q.height=height;
        q.idle();q.idle();
        q.save(dir,&format!("Statik-B-{width}"))?;
    }
    q.width=1440;q.height=900;q.idle();q.idle();
    q.click_label("Eingabefelder")?;
    q.click_label("I6")?;
    loaded(&mut q,"plurifamiliare")?;
    q.save(dir,"Nutzung-B")?;
    let at=q.labels.iter().find(|(t,_)|t.contains("plurifamiliare")).context("Nutzung")?.1;
    q.click(at.x,at.y);
    q.click_label("Auswahl übernehmen")?;
    q.click_label("Ergebnis")?;
    loaded(&mut q,"Rechenklasse")?;
    ensure!(q.app.dirty&&q.app.study.case().kh_static.as_ref().and_then(|v|v.fields.get("Objektdaten - dati dell'oggetto!I6")).and_then(|v|v.number())==Some(3.),"Geänderte Nutzung");
    ensure!(!q.labels.iter().any(|(s,_)|s=="ProCasaClima"),"Alte Excel-Werte trotz Änderung");
    q.save(dir,"Nutzung-geaendert-B")?;
    q.click_label("Anlagen")?;
    loaded(&mut q,"Verteilungswirkungsgrad")?;
    fn ready(q:&mut Rig)->Result<()> {
        let start=std::time::Instant::now();
        q.idle();
        while q.app.waiting_for_static(){
            ensure!(start.elapsed().as_secs()<60,"Formular");
            std::thread::sleep(std::time::Duration::from_millis(50));
            q.idle();
        }
        q.idle();
        Ok(())
    }
    ready(&mut q)?;
    q.save(dir,"Anlagen-B")?;
    for (width,height) in [(1280,720),(940,720),(720,640)]{
        q.width=width;q.height=height;q.idle();q.idle();
        q.save(dir,&format!("Anlagen-B-{width}"))?;
    }
    q.width=1440;q.height=900;q.idle();q.idle();
    let before=q.app.study.case().kh_static.clone();
    fn distribution(q:&mut Rig,raw:&str)->Result<()>{
        let at=q.labels.iter().find(|(t,_)|t.trim()=="Verteilungswirkungsgrad").context("K8")?.1;
        let price=q.labels.iter().find(|(s,p)|s.trim()=="%"&&(at.y-p.y).abs()<22.&&p.x>at.x).context("Prozent")?.1;
        q.click(price.x-50.,price.y);
        q.key(Key::A,true);q.feed(vec![Event::Text(raw.into())],false);q.idle();q.idle();
        Ok(())
    }
    distribution(&mut q,"102")?;
    q.click_label("Übernehmen")?;
    ensure!(q.labels.iter().any(|(s,_)|s.contains("0–100 %"))&&q.app.study.case().kh_static==before,"invalid");
    q.save(dir,"Anlagen-Korrektur-B")?;
    distribution(&mut q,"91,5")?;
    q.click_label("Übernehmen")?;
    ready(&mut q)?;
    ensure!(q.app.study.case().kh_static.as_ref().and_then(|v|v.fields.get("Heizanlagen - Riscaldamento!K8")).and_then(|v|v.number())==Some(0.915),"Verteilung · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
    q.click_label("Heizung und Regelung")?;
    q.click_label("Wärmepumpe")?;
    ready(&mut q)?;
    q.save(dir,"Waermepumpe-B")?;
    q.click_label("Kosten ansetzen")?;
    ready(&mut q)?;
    q.save(dir,"Kosten-B")?;
    q.click_label("Preise und Annahmen")?;
    q.click_label("Investition")?;
    ready(&mut q)?;
    q.save(dir,"Investition-B")?;
    q.click_label("Kosten ansetzen")?;
    q.idle();q.idle();
    q.save(dir,"Statik-Seiten-B")?;
    q.click_label("Grundstück und Wasser")?;
    ready(&mut q)?;
    q.save(dir,"Wasser-B")?;
    q.app.study.lang=Lang::It;q.idle();q.idle();
    q.click_label("Impianti")?;
    ready(&mut q)?;
    q.save(dir,"Impianti-B")?;
    q.click_label("Calcolo")?;
    loaded(&mut q,"Classe di calcolo")?;
    q.app.study.lang=Lang::De;
    q.idle();q.idle();
    q.click_label("Anforderungen")?;
    let light=q.labels.iter().find(|(t,p)|t=="Tageslicht"&&p.x>250.).context("Raumlicht")?.1;
    q.click(light.x,light.y);
    q.click_label("R1 · 0.01 · Arbeitszimmer")?;
    q.click_label("R3 · 0.03 · Wohnen und Essen")?;
    q.click_label("Für Nature prüfen")?;
    q.click_label("Tageslichtfaktor berechnen")?;
    q.click_label("Übernehmen")?;
    ready(&mut q)?;
    loaded(&mut q,"Nature 6.1")?;
    q.save(dir,"Licht-B")?;
    q.click_label("Klimastandort und Nutzung")?;
    loaded(&mut q,"Gebäudenutzung")?;
    q.click_label("Eigene Klimadaten")?;
    ready(&mut q)?;
    q.save(dir,"Klima-Eigen-B")?;
    Ok(())
}

#[test]
#[ignore = "requires an example study with two attached 1.3.7 workbooks"]
fn klimahaus_137_comparison()->Result<()>{
    let source=std::env::var("KIONOV_KH_PIN")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let study=Study::open(Path::new(&source))?;
    let mut q=Rig::new(study);
    q.app.path=Some(source.into());
    q.app.study.lang=Lang::De;
    q.app.study.selected=0;
    q.idle();q.nav(Page::Climate)?;
    q.click_label("Vergleich")?;
    let start=std::time::Instant::now();
    loop{
        q.idle();
        if !q.app.waiting_for_static()&&q.labels.iter().any(|(s,_)|s=="Excel stimmt überein"){break}
        ensure!(start.elapsed().as_secs()<100,"Vergleich · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    q.save(dir,"Vergleich-137")?;
    ensure!(q.labels.iter().filter(|(s,_)|s=="2 / 2").count()==3,"Vergleich · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
    for (width,height) in [(1280,720),(940,720),(720,640)]{
        q.width=width;q.height=height;q.idle();q.idle();
        q.save(dir,&format!("Vergleich-137-{width}"))?;
    }
    q.width=1440;q.height=900;q.idle();q.idle();
    q.click_label("B · Heizwärme")?;
    ensure!(q.app.study.selected==1,"Vergleich B");
    Ok(())
}

#[test]
#[ignore = "requires the local study and 1.3.7 template"]
fn klimahaus_137_indoor()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Luft.json"))?;
    study.lang=Lang::De;
    study.selected=0;
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    for v in 0..2{
        if v>0{
            q.click_label("Ergebnis")?;
            q.app.choose_case(v);
        }
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s=="Rechenklasse"){break}
            ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        q.click_label("Anforderungen")?;
        q.idle();q.click_label("Raumluft")?;
        q.idle();
        if v==0{
            q.save(dir,"Luft-Einheiten")?;
            q.click_label("Produkte")?;
            q.idle();
            ensure!(q.labels.iter().any(|(s,_)|s.contains("W1 · Prüfmuster")),"Produkt anzeigen");
            q.save(dir,"Luft-Produkte")?;
            q.click_label("Produkt hinzufügen")?;
            q.idle();
            ensure!(q.labels.iter().any(|(s,_)|s.contains("P4 ·")),"Neues Produkt");
            q.click_label("Produkt aus Entwurf entfernen")?;
            q.idle();
            q.click_label("Einheiten")?;
        }else{
            ensure!(q.labels.iter().any(|(s,_)|s.contains("R3 · Wohnen")),"Messraum anzeigen");
            q.save(dir,"Luft-Messung")?;
            q.width=980;q.height=720;q.idle();q.idle();
            q.save(dir,"Luft-Kompakt")?;
        }
    }
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_pressure()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Luftdichtheit.json"))?;
    study.lang=Lang::De;
    study.selected=0;
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    let start=std::time::Instant::now();
    loop{
        q.idle();
        if q.labels.iter().any(|(s,_)|s=="Rechenklasse"){break}
        ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    q.click_label("Anforderungen")?;
    q.idle();q.click_label("BDT")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("BDT 1 ·")),"Messung auswählen");
    q.save(dir,"BDT-Messung")?;
    q.click_label("Umfang und Mittelwert")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("2,2000 1/h")),"BDT 2,2");
    q.save(dir,"BDT-Mittel")?;
    q.width=980;q.height=720;q.idle();q.idle();
    q.save(dir,"BDT-Kompakt")?;
    q.width=1440;q.height=900;q.idle();q.idle();
    q.click_label("Pläne")?;
    q.idle();q.click_label("BDT")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("KH-19-0")),"BDT · Grundriss");
    q.save(dir,"BDT-Plan")?;
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_sound()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Schall.json"))?;
    study.lang=Lang::De;
    study.selected=1;
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    let start=std::time::Instant::now();
    loop{
        q.idle();
        if q.labels.iter().any(|(s,_)|s=="Rechenklasse"){break}
        ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    q.click_label("Anforderungen")?;
    q.idle();q.click_label("Schall")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("M1 · Fassade")),"Messung auswählen");
    q.save(dir,"Schall-Messung")?;
    q.click_label("Messung hinzufügen")?;
    q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("M12 ·")),"Messung hinzufügen");
    q.click_label("Messung aus Entwurf entfernen")?;
    q.idle();
    q.click_label("Umfang und Bericht")?;
    q.idle();q.idle();
    q.save(dir,"Schall-Umfang")?;
    q.width=980;q.height=720;q.idle();q.idle();
    q.save(dir,"Schall-Kompakt")?;
    q.width=1440;q.height=900;q.idle();q.idle();
    q.click_label("Pläne")?;
    q.click_label("Nature")?;
    q.idle();q.idle();
    let choose=q.labels.iter().find(|(t,p)|t.starts_with("KH-")&&p.x<1000.&&p.y<300.).context("Blatt")?.1;
    q.click(choose.x,choose.y);q.idle();q.idle();
    let at=q.labels.iter().find(|(t,_)|t.contains("KH-18-1")).with_context(||format!("Schallblatt {:?}",q.labels.iter().filter(|(s,_)|s.starts_with("KH-")).collect::<Vec<_>>()))?.1;
    q.click(at.x,at.y);q.idle();q.idle();
    ensure!(q.labels.iter().any(|(t,_)|t.contains("KH-18-1")),"Schallplan");
    q.save(dir,"Schall-Plan")?;
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_nature_plans()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    use crate::klimahaus as kh;
    kh::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Prueffaelle.json"))?;
    study.lang=Lang::De;
    study.selected=1;
    let sheets=kh::nature::derive(&study.project,study.case(),&kh::derive(&study.project,study.case())?,Lang::De)?;
    ensure!(sheets.iter().map(|q|q.code.as_str()).eq(["KH-15-0","KH-15-1","KH-16-0","KH-16-1","KH-17-0","KH-24-0","KH-24-1"]),"Nature und Öffnungen");
    ensure!(!sheets[0].rows.is_empty()&&sheets[2].rows.len()==1&&sheets[4].rows.len()==5,"Nature");
    ensure!(sheets[5].rows.len()+sheets[6].rows.len()==16,"Fenster und Türen");
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    q.click_label("Nature")?;
    for (i,key) in ["KH-15-0","KH-16-0","KH-17-0"].into_iter().enumerate(){
        if i>0{
            let choose=q.labels.iter().find(|(t,p)|t.starts_with("KH-")&&p.x<1000.&&p.y<300.).context("Blatt")?.1;
            q.click(choose.x,choose.y);
            q.idle();q.idle();
            let at=q.labels.iter().find(|(t,_)|t.contains(key)).context("Blattsuche")?.1;
            q.click(at.x,at.y);
        }
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(t,_)|t.contains(key)),"{key}");
        q.save(dir,&format!("Nature-{i}"))?;
    }
    q.app.choose_case(0);q.idle();q.idle();
    ensure!(q.labels.iter().any(|(t,_)|t.contains("KH-02-0")),"Zurück zum Grundriss");
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_sun()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Sonnenschutz.json"))?;
    study.lang=Lang::De;
    study.selected=0;
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    let start=std::time::Instant::now();
    loop{
        q.idle();
        if q.labels.iter().any(|(s,_)|s=="Rechenklasse"){break}
        ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    q.click_label("Anforderungen")?;
    q.idle();q.click_label("Sonnenschutz")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("F-20 ·")),"Fenster auswählen");
    q.save(dir,"Sonne-System")?;
    q.click_label("Überstände")?;
    q.idle();q.idle();
    q.save(dir,"Sonne-Masse")?;
    q.click_label("Fensterwerte")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("0,3124")),"gtot");
    q.save(dir,"Sonne-Werte")?;
    q.click_label("Wände und Dach")?;
    q.idle();q.idle();
    q.save(dir,"Sommer-Wand")?;
    q.click_label("Kennwerte")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("13,3643")),"Phasenverschiebung");
    q.save(dir,"Sommer-Kennwerte")?;
    q.click_label("Fensterwerte")?;q.idle();q.idle();
    q.width=980;q.height=720;q.idle();q.idle();
    q.save(dir,"Sonne-Kompakt")?;
    q.width=1440;q.height=900;q.idle();q.idle();
    q.click_label("Pläne")?;
    q.idle();q.click_label("Sonne")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("KH-20-0")),"Sonne · Grundriss");
    q.save(dir,"Sonne-Plan")?;
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_details()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Details.json"))?;
    study.lang=Lang::De;
    study.selected=0;
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    let start=std::time::Instant::now();
    loop{
        q.idle();
        if q.labels.iter().any(|(s,_)|s=="Rechenklasse"){break}
        ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    q.click_label("Anforderungen")?;
    q.idle();q.click_label("Details")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("F-18 ·")),"Fensterliste");
    q.save(dir,"Details-Kasten")?;
    q.click_label("Eingangstüren")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s=="Verfehlt"),"Schwelle");
    q.save(dir,"Details-Tuer")?;
    q.click_label("Anschlüsse")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("J-0001 · KH-09-001")),"Positionsliste");
    q.save(dir,"Details-Anschluss")?;
    q.click_label("Temperaturen")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s=="Kältester Monat"),"Standort");
    q.save(dir,"Details-Temperatur")?;
    q.width=980;q.height=720;q.idle();q.idle();
    q.save(dir,"Details-Kompakt")?;
    q.click_label("U-Werte")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s=="Korrekturfaktor fi"),"Öffnungsbilanz");
    q.save(dir,"Details-U-Wert")?;
    Ok(())
}

#[test]
#[ignore="uses the separate synthetic A.10 study when supplied"]
fn klimahaus_137_buffer()->Result<()>{
    let Ok(source)=std::env::var("KIONOV_KH_BUFFER_TEST") else{return Ok(())};
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang,name) in [(Lang::De,"Pufferraum"),(Lang::It,"Vano-freddo")]{
        let mut study=Study::open(Path::new(&source))?;
        study.lang=lang;
        study.selected=1;
        let mut q=Rig::new(study);
        q.idle();q.nav(Page::Climate)?;
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s==lang.t("Rechenklasse","Classe di calcolo")){break}
            ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        q.click_label(lang.t("Anforderungen","Requisiti"))?;
        q.idle();q.click_label(lang.t("Details","Nodi"))?;
        q.idle();q.click_label(lang.t("U-Werte","Valori U"))?;
        q.idle();q.idle();q.click_label(lang.t("Pufferraum · 3","Vano non riscaldato · 3"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.starts_with("T-14 · R3 · I-7")),"I-7 / T-14");
        q.click_label("T-14 · R3 · I-7 · TI01@1")?;
        q.idle();q.idle();
        q.click_label("F-91 · R3 · I-7 · FD01@1")?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.starts_with("A.10 ·")),"A.10");
        q.save(dir,name)?;
        q.width=980;q.height=720;q.idle();q.idle();
        q.save(dir,&format!("{name}-kompakt"))?;
        ensure!(q.labels.iter().any(|(s,_)|s==lang.t("Uw laut Leistungserklärung","Uw da DoP")),"Uw");
        q.click_label(lang.t("Pläne","Tavole"))?;
        q.idle();q.click_label(lang.t("Öffnungen","Aperture"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.starts_with("KH-24-0")),"KH-24");
        q.save(dir,&format!("{name}-Plan"))?;
    }
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_ground()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Erdreich.json"))?;
    study.lang=Lang::De;
    study.selected=0;
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    let start=std::time::Instant::now();
    loop{
        q.idle();
        if q.labels.iter().any(|(s,_)|s=="Rechenklasse"){break}
        ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    q.click_label("Modell und Hinweise")?;
    q.idle();q.click_label("Erdreich im Detail")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("95,3296 / 95,3296")),"Erdreichfläche · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
    q.save(dir,"Erdreich-Flaeche")?;
    q.width=980;q.height=720;q.idle();q.idle();
    q.save(dir,"Erdreich-Kompakt")?;
    q.width=1440;q.height=900;q.idle();q.idle();
    q.click_label("Pläne")?;
    q.idle();q.click_label("Erdreich")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("KH-21-0")),"Erdreichplan");
    q.save(dir,"Erdreich-Plan")?;
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_phase()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study=Study::open(Path::new(&source))?;
    use crate::klimahaus as kh;
    kh::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Bauphasen.json"))?;
    study.lang=Lang::De;
    study.selected=1;
    let file=kh::cad::working(&study,"KH-22-0",&dir.join(format!("Phase-{}",chrono::Utc::now().timestamp_micros())),Lang::De)?;
    ensure!(file.ends_with("KH-22-0.json"),"Plan");
    let mut q=Rig::new(study);
    q.idle();q.nav(Page::Climate)?;
    let start=std::time::Instant::now();
    loop{
        q.idle();
        if q.labels.iter().any(|(s,_)|s=="Rechenklasse"){break}
        ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    q.click_label("Modell und Hinweise")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.contains("Rot-Gelb-Plan")),"Bauphasen");
    q.save(dir,"Bauphasen-Auswahl")?;
    q.click_label("Pläne")?;
    q.idle();q.click_label("Bauphasen")?;
    q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("KH-22-0")),"Phasen");
    q.save(dir,"Bauphasen-Grundriss")?;
    let choose=q.labels.iter().find(|(t,p)|t.starts_with("KH-")&&p.x<1000.&&p.y<300.).context("Blatt")?.1;
    q.click(choose.x,choose.y);
    q.idle();q.idle();
    let at=q.labels.iter().find(|(t,_)|t.starts_with("KH-23-0-5")).context("Wand")?.1;
    q.click(at.x,at.y);
    q.width=980;q.height=720;q.idle();q.idle();
    ensure!(q.labels.iter().any(|(s,_)|s.starts_with("KH-23-0-5")),"Wandabwicklung");
    q.save(dir,"Bauphasen-Wand")?;
    let mut study=Study::open(Path::new(&source))?;
    kh::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Erdreich.json"))?;
    study.selected=0;
    let file=kh::cad::working(&study,"KH-21-0",&dir.join(format!("Boden-{}",chrono::Utc::now().timestamp_micros())),Lang::De)?;
    ensure!(file.ends_with("KH-21-0.json"),"Erdreich");
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_moisture()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang,name) in [(Lang::De,"Feuchte"),(Lang::It,"Umidita")]{
        let mut study=Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Feuchte.json"))?;
        study.lang=lang;
        study.selected=1;
        let mut q=Rig::new(study);
        q.idle();q.nav(Page::Climate)?;
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s==lang.t("Rechenklasse","Classe di calcolo")){break}
            ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        q.click_label(lang.t("Anforderungen","Requisiti"))?;
        q.idle();q.click_label(lang.t("Feuchte","Umidità"))?;
        q.idle();q.idle();
        let wdvs=lang.t("ETA des Systems, empfohlen","ETA del sistema, consigliata");
        ensure!(q.labels.iter().any(|(s,_)|s==wdvs),"ETA {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        q.save(dir,&format!("{name}-WDVS"))?;
        q.click_label(lang.t("Monatsklima","Clima mensile"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s=="Ti [°C]"),"Innenklima");
        q.save(dir,&format!("{name}-Klima"))?;
        q.click_label(lang.t("Monatsbilanz","Bilancio mensile"))?;
        q.idle();q.idle();
        let first=q.labels.iter().find(|(s,_)|s.starts_with("AW01@1 ·")).ok_or_else(||anyhow::anyhow!("AW01"))?.0.clone();
        q.click_label(&first)?;q.idle();q.idle();
        let roof=q.labels.iter().find(|(s,_)|s.starts_with("DA02@1 ·")).ok_or_else(||anyhow::anyhow!("DA02"))?.0.clone();
        q.click_label(&roof)?;q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("4,85")),"Restfeuchte {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        q.save(dir,&format!("{name}-Bilanz"))?;
        q.width=980;q.height=720;q.idle();q.idle();
        q.save(dir,&format!("{name}-kompakt"))?;
    }
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_generator()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang,name) in [(Lang::De,"Erzeuger"),(Lang::It,"Generatori")]{
        let mut study=Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Waermeerzeuger.json"))?;
        study.lang=lang;
        study.selected=1;
        let mut q=Rig::new(study);
        q.idle();q.nav(Page::Climate)?;
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s==lang.t("Rechenklasse","Classe di calcolo")){break}
            ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        q.click_label(lang.t("Anlagen","Impianti"))?;
        q.idle();q.idle();
        q.click_label(lang.t("Anlagenprüfung","Verifica impianti"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.starts_with("WP-H · ")),"WP-H {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        q.save(dir,&format!("{name}-Pruefung"))?;
        q.click_label(lang.t("Gerätedaten","Dati apparecchio"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("30 %")),"Abzug");
        q.save(dir,&format!("{name}-Daten"))?;
        q.click_label(lang.t("Betriebspunkte","Punti di lavoro"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s=="3,150"),"Punkt 7/35");
        q.save(dir,&format!("{name}-Kennlinie"))?;
        q.width=980;q.height=720;q.idle();q.idle();
        q.save(dir,&format!("{name}-kompakt"))?;
        q.click_label(lang.t("Eingriff","Intervento"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.starts_with("7 ·")),"§7");
        q.save(dir,&format!("{name}-Eingriff"))?;
    }
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_supply()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang,name) in [(Lang::De,"Hilfsenergie"),(Lang::It,"Ausiliari")]{
        let mut study=Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Hilfsenergie.json"))?;
        study.lang=lang;
        study.selected=1;
        let mut q=Rig::new(study);
        q.idle();q.nav(Page::Climate)?;
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s==lang.t("Rechenklasse","Classe di calcolo")){break}
            ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Anlagen","Impianti"))?;
        q.idle();q.idle();
        q.click_label(lang.t("Hilfsenergie","Energia ausiliaria"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s==lang.t("Detailliert","Dettagliato")),"L5 {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        q.save(dir,&format!("{name}-Methode"))?;
        q.click_label(lang.t("Anlagenprüfung","Verifica impianti"))?;
        q.idle();q.idle();
        q.click_label(lang.t("Verteilung","Distribuzione"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("245,28")),"J103 {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        q.save(dir,&format!("{name}-Bilanz"))?;
        q.click_label(lang.t("Speicher","Accumuli"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("70,0 mm")),"F12");
        q.save(dir,&format!("{name}-Speicher"))?;
        q.width=980;q.height=720;q.idle();q.idle();
        q.click_label(lang.t("Hilfsgeräte","Ausiliari"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.starts_with("E18 · ")),"E18");
        q.save(dir,&format!("{name}-kompakt"))?;
    }
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_mechanical()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang,name) in [(Lang::De,"Lueftung"),(Lang::It,"Ventilazione")]{
        let mut study=Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Lueftung.json"))?;
        study.lang=lang;
        study.selected=1;
        let mut q=Rig::new(study);
        q.idle();q.nav(Page::Climate)?;
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s==lang.t("Rechenklasse","Classe di calcolo")){break}
            ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Anlagen","Impianti"))?;
        q.idle();q.idle();
        q.click_label(lang.t("Anlagenprüfung","Verifica impianti"))?;
        q.idle();q.idle();
        q.click_label(lang.t("Lüftung","VMC"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("0,409")),"Bilanz {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        q.save(dir,&format!("{name}-Bilanz"))?;
        q.click_label(lang.t("Messpunkt","Punto di prova"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("0,40 Wh/m³")),"B.2");
        q.save(dir,&format!("{name}-Messpunkt"))?;
        q.width=980;q.height=720;q.idle();q.idle();
        q.click_label(lang.t("Luftmenge","Portata"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("180,0 m³/h")),"qvd");
        q.save(dir,&format!("{name}-kompakt"))?;
        q.click_label(lang.t("Ausstattung","Dotazione"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains(lang.t("Geschwindigkeitsstufen","Livelli di velocità"))),"VMC");
        q.save(dir,&format!("{name}-Geraet"))?;
    }
    Ok(())
}

#[test]
#[ignore="uses the pinned Haus am Hof and a real launcher import"]
fn klimahaus_137_import_check()->Result<()>{
    let Ok(import)=std::env::var("KIONOV_KH_XLSM_BASELINE")else{return Ok(())};
    let source=std::env::var("KIONOV_KH_PIN")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let study=Study::open(Path::new(&source))?;
    let mut q=Rig::new(study);
    q.app.path=Some(source.into());
    q.app.study.lang=Lang::De;
    q.app.study.selected=0;
    q.idle();q.nav(Page::Climate)?;
    fn loaded(q:&mut Rig,marker:&str)->Result<()>{
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s==marker){return Ok(())}
            ensure!(start.elapsed().as_secs()<150,"missing {marker} · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    loaded(&mut q,"Rechenklasse")?;
    q.click_label("Excel-Abgleich")?;
    q.idle();q.idle();
    q.click_label("ProCasaClima und XLSX")?;
    loaded(&mut q,"Import prüfen · Antrag")?;
    q.save(dir,"Import-Auswahl")?;
    q.app.test_import_view(import.into())?;
    loaded(&mut q,"Alle verglichenen Felder")?;
    q.save(dir,"Import-Abgleich")?;
    q.click_label("Alle verglichenen Felder")?;
    loaded(&mut q,"Nur Abweichungen und offene Felder")?;
    for (width,height) in [(1280,720),(980,720),(720,640)]{
        q.width=width;q.height=height;q.idle();q.idle();
        q.save(dir,&format!("Import-Abgleich-{width}"))?;
    }
    q.width=1440;q.height=900;q.app.study.lang=Lang::It;q.idle();q.idle();
    loaded(&mut q,"Solo differenze e dati da verificare")?;
    q.save(dir,"Import-Verifica")?;
    q.click_label("Dati progetto")?;
    loaded(&mut q,"Tutti i campi confrontati")?;
    q.save(dir,"Import-Progetto")?;
    q.click_label("Risultati")?;
    q.idle();q.idle();
    q.click_label("Tutti i campi confrontati")?;
    loaded(&mut q,"Solo differenze e dati da verificare")?;
    q.save(dir,"Import-Risultati")?;
    q.app.study.lang=Lang::De;
    q.width=1280;q.height=720;q.idle();q.idle();
    loaded(&mut q,"Rechenwerte")?;
    q.save(dir,"Import-Rechenwerte")?;
    q.click_label("Projektfelder")?;
    q.idle();q.idle();
    q.save(dir,"Import-Projektfelder")?;
    q.click_label("XLSX → Import")?;
    loaded(&mut q,"Nur Abweichungen und offene Felder")?;
    q.app.study.lang=Lang::It;q.idle();q.idle();
    q.click_label("Torna a ProCasaClima e XLSX")?;
    loaded(&mut q,"Verifica importazione · domanda")?;
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_automation()->Result<()>{
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang,name) in [(Lang::De,"Automation"),(Lang::It,"Automazione")]{
        let mut study=Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(&mut study,include_bytes!("../../Beispiel/KlimaHaus-Automation.json"))?;
        study.lang=lang;
        study.selected=1;
        let mut q=Rig::new(study);
        q.idle();q.nav(Page::Climate)?;
        let start=std::time::Instant::now();
        loop{
            q.idle();
            if q.labels.iter().any(|(s,_)|s==lang.t("Rechenklasse","Classe di calcolo")){break}
            ensure!(start.elapsed().as_secs()<80,"{:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Anlagen","Impianti"))?;
        q.idle();q.idle();
        q.click_label(lang.t("Gebäudeautomation","Automazione edificio"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.starts_with("B    /")),"BACS · {:?}",q.labels.iter().map(|(s,_)|s).collect::<Vec<_>>());
        q.save(dir,&format!("{name}-Klassen"))?;
        q.click_label(lang.t("Anlagenprüfung","Verifica impianti"))?;
        q.idle();q.idle();
        q.click_label("BACS")?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("2027-12-31")),"DLH");
        q.save(dir,&format!("{name}-Frist"))?;
        q.click_label(lang.t("Nichtwohnbau","Non residenziale"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains(lang.t("Beleuchtungssteuerung","dell’illuminazione"))),"Art. 4.9 c");
        q.save(dir,&format!("{name}-Funktionen"))?;
        q.width=980;q.height=720;q.idle();q.idle();
        q.click_label(lang.t("Geltung","Ambito"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains(lang.t("Prüftag","Data verifica"))),"Art. 4.9");
        q.save(dir,&format!("{name}-kompakt"))?;
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_mobility() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Mobilitaet"), (Lang::It, "Mobilita")] {
        let mut study = Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(
            &mut study,
            include_bytes!("../../Beispiel/KlimaHaus-Mobilitaet.json"),
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Rechenklasse", "Classe di calcolo"))
            {
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 80,
                "{:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Anforderungen", "Requisiti"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Mobilität", "Mobilità"))?;
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(s, _)| s.contains("2027-01-01")),
            "DLH · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.save(dir, &format!("{name}-Frist"))?;
        q.click_label(lang.t("Stellplätze", "Parcheggio"))?;
        q.idle();
        q.idle();
        ensure!(q.labels.iter().any(|(s, _)| s.contains("C5")), "Art. 5.1");
        q.save(dir, &format!("{name}-Parkplatz"))?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.click_label(lang.t("Fahrräder", "Bici"))?;
        q.idle();
        q.idle();
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains(lang.t("Durchschnittliche Belegung", "Utenza media"))),
            "Art. 5.4"
        );
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Ausnahmen", "Deroghe"))?;
        q.idle();
        q.idle();
        ensure!(q.labels.iter().any(|(s, _)| s.contains("5.8")), "Art. 5.8");
    }
    Ok(())
}

#[test]
#[ignore="uses the synthetic annual test study"]
fn klimahaus_137_photos()->Result<()>{
    use crate::klimahaus::static137::{Settings,review::photos};
    let source=std::env::var("KIONOV_KH_REFERENCE")?;
    let out=std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir=Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let fixture=dir.join("Foto-Dummy.pdf");
    std::fs::write(&fixture,crate::pdf::photos::write("TEST", &[], Lang::De)?)?;
    for (lang,name) in [(Lang::De,"Foto"),(Lang::It,"Fotografia")]{
        let mut study=Study::open(Path::new(&source))?;
        study.lang=lang;
        study.selected=0;
        photos::attach(&mut study,&[("A".into(),"J-0001".into(),"A.N1a#1".into(),fixture.clone())])?;
        let mut q=Rig::new(study);
        q.idle();q.nav(Page::Climate)?;
        q.idle();q.idle();
        let key=lang.t("Nachweise","Documenti");
        let p=q.labels.iter().find(|(t,p)|t==key&&p.x>255.).context("Nachweise")?.1;
        q.click(p.x,p.y);q.idle();q.idle();
        q.click_label(lang.t("Baustellenfotos","Foto cantiere"))?;
        q.idle();q.idle();
        q.save(dir,&format!("{name}-Liste"))?;
        q.click_label("A.N1a#1.pdf")?;
        q.idle();q.idle();
        q.save(dir,&format!("{name}-Position"))?;
        ensure!(q.labels.iter().any(|(s,_)|s.contains("J-0001")),"Position");
        q.click_label(lang.t("Prüfsumme vergleichen","Verifica impronta"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("SHA256")),"SHA");
        q.click_label(lang.t("Ja","Sì"))?;
        q.click_label(lang.t("Zuordnung übernehmen","Applica collegamento"))?;
        q.idle();q.idle();
        let read=|s:&Study|Settings::for_case(&s.project,s.case()).audit.evidence.remove(photos::KEY).unwrap_or_default();
        let items=read(&q.app.study);
        ensure!(items.len()==1&&items[0].photo.as_ref().and_then(|b|b.ruler)==Some(true),"Ruler");
        q.width=980;q.height=720;q.idle();q.idle();
        q.click_label(lang.t("Anschlussliste","Elenco nodi"))?;
        q.save(dir,&format!("{name}-Typen"))?;
        q.click_label("KH-09-001")?;
        q.idle();q.idle();
        q.save(dir,&format!("{name}-kompakt"))?;
        q.click_label(lang.t("Zuordnung übernehmen","Applica collegamento"))?;
        q.idle();q.idle();
        ensure!(q.labels.iter().any(|(s,_)|s.contains("Datei wählen")),"Missing file");
        q.key(Key::Escape,false);q.idle();q.idle();
        q.click_label("A.N1a#1.pdf")?;
        q.click_label(lang.t("Zuordnung lösen","Scollega documento"))?;
        q.idle();q.idle();
        ensure!(read(&q.app.study).is_empty()&&items[0].file()?.is_file()&&fixture.is_file());
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_atria() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Galerie"), (Lang::It, "Galleria")] {
        let mut study = Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(
            &mut study,
            include_bytes!("../../Beispiel/KlimaHaus-Luftraum.json"),
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Rechenklasse", "Classe di calcolo"))
            {
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 80,
                "{:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Lufträume", "Doppie altezze"))?;
        q.idle();
        q.idle();
        let summary = |q: &Rig| {
            q.labels
                .iter()
                .any(|(s, _)| s.contains("186,659") || s.contains("186.659"))
        };
        ensure!(
            summary(&q),
            "UI · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.save(dir, &format!("{name}-Plan"))?;
        q.click_label(lang.t("Entfernen", "Rimuovi"))?;
        q.idle();
        ensure!(!summary(&q), "preview should have no opening");
        let has = |q: &Rig, label: &str| q.labels.iter().any(|(s, _)| s == label);
        ensure!(
            !has(&q, lang.t("Projektmappe mit Belegen", "Dossier con allegati")),
            "Dossier vor der Übernahme"
        );
        let h = q.height;
        q.height = 1240;
        q.idle();
        q.idle();
        q.click_label(lang.t("ProCasaClima und XLSX", "ProCasaClima e XLSX"))?;
        let back = lang.t("Entwurf öffnen · Lufträume", "Apri bozza · Doppie altezze");
        kh_wait_for(&mut q, back, 60)?;
        ensure!(!has(&q, lang.t("Antrag zuordnen", "Associa alla domanda")), "XLSX");
        q.click_label(back)?;
        q.height = h;
        q.idle();
        q.idle();
        ensure!(!summary(&q), "Entwurf nach Rückkehr");
        ensure!(
            q.app.study.case().kh_static.as_ref().unwrap().voids.len() == 1,
            "premature change"
        );
        q.click_label(lang.t("Verwerfen", "Annulla"))?;
        q.idle();
        ensure!(summary(&q), "reset opening");
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.width = 1280;
        q.idle();
        q.idle();
        q.click_label(lang.t("Entfernen", "Rimuovi"))?;
        q.idle();
        q.click_label(lang.t("Hinzufügen", "Aggiungi"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Entwurf"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        q.idle();
        let input = q.app.study.case().kh_static.as_ref().unwrap();
        ensure!(
            !input.surfaces_confirmed && input.voids.len() == 1 && input.voids[0].points.len() == 4,
            "draft"
        );
        ensure!(
            q.app.study.project.cases[0]
                .kh_static
                .as_ref()
                .unwrap()
                .surfaces_confirmed,
            "variant"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic inclined-roof study"]
fn klimahaus_volume_pages() -> Result<()> {
    let source = std::env::var_os("KIONOV_KH_HEAT_HEIGHT_STUDY").context("Haus am Hof · Dach")?;
    for (lang, w, h) in [(Lang::De, 1440, 900), (Lang::It, 1280, 720)] {
        let mut q = Rig::new(Study::open(Path::new(&source))?);
        q.width = w;
        q.height = h;
        q.app.study.lang = lang;
        q.app.study.selected = usize::from(lang == Lang::It);
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label(lang.t("Pläne", "Tavole"))?;
        q.click_label(lang.t("Flächen", "Superfici"))?;
        kh_wait_for(&mut q, "KH-03-0", 25)?;
        q.idle();
        let k = q
            .labels
            .iter()
            .find(|(t, p)| t.starts_with("KH-03-0") && p.x < (w as f32) * 0.7)
            .context("Flächenauswahl")?
            .1;
        q.click(k.x, k.y);
        q.idle();
        let pos = q
            .labels
            .iter()
            .find(|(t, _)| t.starts_with("KH-03-V1"))
            .context("Volumenplan")?
            .1;
        q.click(pos.x, pos.y);
        q.idle();
        q.idle();
        for word in [
            "KH-03-V1",
            "V01",
            "V02",
            lang.t("Geschossvolumen", "Volume del piano"),
            lang.t("Projektion", "Proiezione"),
            lang.t("Luftvolumen", "Volume d’aria"),
            "95,330",
        ] {
            ensure!(q.labels.iter().any(|(s, _)| s.contains(word)), "{word}");
        }
        if let Some(dir) = std::env::var_os("KIONOV_KH_TEST_DIR") {
            std::fs::create_dir_all(&dir)?;
            q.save(Path::new(&dir), &format!("Volumen-{lang:?}"))?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "uses the two-storey Haus am Hof example"]
fn klimahaus_envelope_pages() -> Result<()> {
    let source = std::env::var_os("KIONOV_KH_TEST_STUDY").context("Haus am Hof")?;
    let mut q = Rig::new(Study::open(Path::new(&source))?);
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    for (lang, w, h) in [(Lang::De, 1440, 900), (Lang::It, 1280, 720)] {
        q.width = w;
        q.height = h;
        q.app.study.lang = lang;
        q.app.study.selected = usize::from(lang == Lang::It);
        q.click_label(lang.t("Flächen", "Superfici"))?;
        kh_wait_for(&mut q, "KH-03-0", 25)?;
        q.idle();
        let k = q
            .labels
            .iter()
            .find(|(t, p)| t.starts_with("KH-03-0") && p.x < (w as f32) * 0.7)
            .context("Flächenauswahl")?
            .1;
        q.click(k.x, k.y);
        q.idle();
        let pos = q
            .labels
            .iter()
            .find(|(t, _)| t.starts_with("KH-06-0"))
            .context("Hüllflächenplan")?
            .1;
        q.click(pos.x, pos.y);
        q.idle();
        q.idle();
        for word in [
            "KH-06-0",
            "W-1",
            "F-19",
            "12,00",
            "8,00",
            "4,00",
            lang.t("Geschossbilanz", "Bilancio del piano"),
            lang.t("Wände brutto", "Pareti lorde"),
        ] {
            ensure!(q.labels.iter().any(|(s, _)| s.contains(word)), "{word}");
        }
        if let Some(dir) = std::env::var_os("KIONOV_KH_TEST_DIR") {
            std::fs::create_dir_all(&dir)?;
            q.save(Path::new(&dir), &format!("Huelle-{lang:?}"))?;
        }
        q.click_label(lang.t("Maßketten prüfen", "Verifica quote"))?;
        q.idle();
        ensure!(
            q.labels.iter().any(|(s, _)| s.contains("W-1"))
                && q.labels.iter().any(|(s, _)| s.contains(" mm"))
        );
        q.key(Key::Escape, false);
        q.idle();
        let back = q
            .labels
            .iter()
            .find(|(t, p)| t.starts_with("KH-06-0") && p.x < (w as f32) * 0.7)
            .context("Hüllenauswahl")?
            .1;
        q.click(back.x, back.y);
        q.idle();
        let first = q
            .labels
            .iter()
            .find(|(t, _)| t.starts_with("KH-03-0"))
            .context("Grundfläche")?
            .1;
        q.click(first.x, first.y);
        q.idle();
        q.click_label(lang.t("Grundriss", "Pianta"))?;
        q.idle();
    }
    Ok(())
}

#[test]
#[ignore = "uses the two-storey Haus am Hof example"]
fn klimahaus_areas() -> Result<()> {
    let source = std::env::var_os("KIONOV_KH_TEST_STUDY").context("Haus am Hof")?;
    let mut q = Rig::new(Study::open(Path::new(&source))?);
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    for (lang, w, h) in [(Lang::De, 1440, 900), (Lang::It, 1280, 720)] {
        q.width = w;
        q.height = h;
        q.app.study.lang = lang;
        q.app.study.selected = usize::from(lang == Lang::It);
        q.click_label(lang.t("Flächen", "Superfici"))?;
        q.idle();
        for word in ["KH-03-0", "A01", "A02", "88,000", "264,000"] {
            ensure!(q.labels.iter().any(|(t, _)| t.contains(word)), "{}", word);
        }
        ensure!(
            !q.labels
                .iter()
                .any(|(t, _)| t.contains("zurücklesen") || t.contains("Rückgabe"))
        );
        if let Some(dir) = std::env::var_os("KIONOV_KH_TEST_DIR") {
            std::fs::create_dir_all(&dir)?;
            q.save(Path::new(&dir), &format!("Flaechen-{lang:?}"))?;
        }
        q.click_label(lang.t("Maßketten prüfen", "Verifica quote"))?;
        q.idle();
        ensure!(q.labels.iter().any(|(s, _)| s.contains(" mm")));
        q.key(Key::Escape, false);
        q.click_label(lang.t("Grundriss", "Pianta"))?;
        q.idle();
        ensure!(q.labels.iter().any(|(s, _)| s.contains("KH-02-0")));
    }
    Ok(())
}

#[test]
#[ignore = "uses the two-storey Haus am Hof example"]
fn klimahaus_measurements() -> Result<()> {
    let source = std::env::var_os("KIONOV_KH_TEST_STUDY").context("Haus am Hof")?;
    let mut q = Rig::new(Study::open(Path::new(&source))?);
    let save = |q: &mut Rig, name: &str| -> Result<()> {
        if let Some(dir) = std::env::var_os("KIONOV_KH_TEST_DIR") {
            std::fs::create_dir_all(&dir)?;
            q.save(Path::new(&dir), name)?;
        }
        Ok(())
    };
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    for (lang, w, h) in [(Lang::De, 1440, 900), (Lang::It, 1280, 720)] {
        q.width = w;
        q.height = h;
        q.app.study.lang = lang;
        q.app.study.selected = usize::from(lang == Lang::It);
        let inspect = lang.t("Maßketten prüfen", "Verifica quote");
        let leave = lang.t("Zurück zum Plan", "Torna alla tavola");
        q.click_label(lang.t("Grundriss", "Pianta"))?;
        q.click_label(inspect)?;
        q.idle();
        let door = q
            .labels
            .iter()
            .find(|(t, p)| t.starts_with("T-") && p.x > w as f32 - 306. && p.y < h as f32)
            .context("Tür in der unteren Maßkette")?
            .clone();
        q.click(door.1.x, door.1.y);
        q.idle();
        ensure!(
            q.labels
                .iter()
                .any(|(t, _)| t.contains(&door.0) && t.contains(" mm")),
            "Öffnungsmaß {}",
            door.0
        );
        save(&mut q, &format!("Mass-{lang:?}"))?;
        q.click_label(leave)?;
        q.idle();
        ensure!(q.labels.iter().any(|(t, _)| t == inspect));
        let pt = q
            .labels
            .iter()
            .filter(|(t, p)| t == "8,00" && p.x < w as f32 - 310.)
            .max_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .context("Unteres Maß am Gebäude")?
            .1;
        q.click(pt.x, pt.y);
        q.idle();
        ensure!(q.labels.iter().any(|(t, _)| t == leave), "Direkte Auswahl");
        q.key(Key::Escape, false);
        q.idle();
        ensure!(q.labels.iter().any(|(t, _)| t == inspect), "Escape");
        q.click_label(lang.t("Fassade", "Facciata"))?;
        q.click_label(inspect)?;
        q.idle();
        for level in [0,1] {
            let code = format!("{} {level}", lang.t("G", "P"));
            ensure!(q.labels.iter().any(|(t, _)| t == &code), "{code}");
        }
        save(&mut q, &format!("Mass-Fassade-{lang:?}"))?;
        q.click_label(leave)?;
    }
    Ok(())
}

#[test]
fn header_search_remains_readable_on_narrow_windows() {
    let mut q = Rig::new(Study::sample());
    for l in [Lang::De, Lang::It] {
        q.app.study.lang = l;
        for (width, label) in [
            (540, l.t("Suchen", "Cerca")),
            (
                1440,
                l.t("Projekt oder Bereich suchen", "Cerca progetto o sezione"),
            ),
        ] {
            q.width = width;
            q.idle();
            q.idle();
            assert!(
                q.labels.iter().any(|(s, at)| at.y < 60. && s.trim() == label),
                "{label} · {width}"
            );
        }
    }
}

#[cfg(test)]
fn kh_wait_for(q: &mut Rig, needle: &str, seconds: u64) -> Result<()> {
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s.trim() == needle) {
            q.idle();
            return Ok(());
        }
        ensure!(
            start.elapsed().as_secs() < seconds,
            "{needle} · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}

#[cfg(test)]
fn kh_scroll(q: &mut Rig, x: f32, y: f32, amount: f32) {
    q.feed(vec![Event::PointerMoved(pos2(x, y))], false);
    q.feed(
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., amount),
            modifiers: Modifiers::NONE,
        }],
        false,
    );
    for _ in 0..15 {
        q.idle();
    }
}

#[test]
#[ignore = "Uses a local synthetic kplan and its matching analysis"]
fn klimahaus_137_storeys_preview() -> Result<()> {
    use crate::klimahaus::static137::Settings;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let snap = std::path::PathBuf::from(std::env::var("KIONOV_KH_PLAN_SNAPSHOTS")?)
        .join("floor-A.bp-plan.json");
    let file =
        std::path::PathBuf::from(std::env::var("KIONOV_KH_PLAN_COPIES")?).join("floor-A.kplan");
    let mut study = Study::open(&snap)?;
    study.lang = Lang::De;
    study.selected = 0;
    for l in [Lang::De, Lang::It] {
        let mut q = Rig::new(study.clone());
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label("Pläne")?;
        q.app.study.lang = l;
        q.idle();
        q.idle();
        let apply = l.t("Geschosse übernehmen", "Applica piani");
        let back = l.t("Zurück zu den Plänen", "Torna alle tavole");
        let code = |q: &Rig| Settings::for_case(&q.app.study.project, q.app.study.case()).cad;
        ensure!(code(&q).is_none());
        q.app.stage_storeys(file.clone());
        kh_wait_for(&mut q, apply, 30)?;
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains(l.t("2 Geschosse · 1 Treppe", "2 piani · 1 scala"))),
            "Counts"
        );
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains(l.t("Revision 1", "Revisione 1"))),
            "Revision"
        );
        q.save(&dir, &format!("Geschosse-{l:?}"))?;
        ensure!(code(&q).is_none());
        q.app.study.selected = 1;
        q.idle();
        q.idle();
        ensure!(
            !q.labels.iter().any(|(s, _)| s == apply) && code(&q).is_none(),
            "Draft scope"
        );
        if q.labels.iter().any(|(s, _)| s == back) {
            q.click_label(back)?;
        }
        q.width = 1280;
        q.height = 720;
        q.idle();
        q.app.stage_storeys(file.clone());
        kh_wait_for(&mut q, apply, 30)?;
        q.save(&dir, &format!("Geschosse-{l:?}-720"))?;
        q.click_label(apply)?;
        q.idle();
        q.idle();
        let c = code(&q).context("Cad")?;
        ensure!(
            c.count() == (2, 1) && c.revision.as_ref().is_some_and(|r| r.number == 1),
            "Selected"
        );
        let p = &q.app.study.project;
        ensure!(
            Settings::for_case(p, &p.cases[0]).cad.is_none(),
            "Other variant"
        );
        let disconnect = l.t("Planzuordnung entfernen", "Scollega il piano");
        kh_scroll(&mut q, 1090., 555., -2200.);
        q.click_label(disconnect)?;
        q.idle();
        q.idle();
        ensure!(code(&q).is_none(), "Disconnect");
    }
    Ok(())
}

#[test]
#[ignore = "Licensed local template and synthetic study with signed offsets"]
fn klimahaus_137_site_elevation() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let source = std::env::var("KIONOV_KH_HEAT_HEIGHT_STUDY")?;
    let key = format!("{}!G18", kh::OBJECT);
    for (l, i, h) in [(Lang::De, 1, 1520.), (Lang::It, 0, 262.)] {
        let mut s = Study::open(Path::new(&source))?;
        s.selected = i;
        s.lang = Lang::De;
        s.project.cases[i]
            .kh_static
            .as_mut()
            .unwrap()
            .fields
            .insert(key.clone(), kh::Input::Number(h));
        let other = s.project.cases[1 - i].kh_static.clone();
        let mut q = Rig::new(s);
        q.width = 1440;
        q.height = 980;
        q.idle();
        q.nav(Page::Climate)?;
        kh_wait_for(&mut q, "Rechenklasse", 120)?;
        q.app.study.lang = l;
        q.idle();
        q.idle();
        q.click_label(l.t("Klimastandort und Nutzung", "Località climatica e uso"))?;
        let reset = l.t("Bezugshöhe verwenden", "Usa quota di riferimento");
        kh_wait_for(&mut q, reset, 15)?;
        q.save(&dir, &format!("Hoehe-{l:?}"))?;
        let at = q.labels.iter().find(|(t, _)| t == reset).unwrap().1;
        if at.y > 920. {
            kh_scroll(&mut q, at.x, 720., -350.);
        }
        q.click_label(reset)?;
        q.idle();
        q.idle();
        let apply = l.t("Übernehmen und berechnen", "Applica e calcola");
        ensure!(!q.labels.iter().any(|(s, _)| s == reset), "Reset");
        ensure!(
            q.app.study.case().kh_static.as_ref().unwrap().fields[&key].number() == Some(h),
            "Draft only"
        );
        q.width = 1280;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(&dir, &format!("Hoehe-{l:?}-720"))?;
        ensure!(
            q.labels.iter().any(|(s, at)| s == apply && at.y > 0. && at.y < 680.),
            "Apply without scrolling"
        );
        let expected = if l == Lang::It {
            let at = q.labels.iter().find(|(s, _)| s == "262 m").context("Altitude")?.1;
            q.click(at.x, at.y);
            q.key(Key::A, true);
            q.feed(vec![Event::Text("161,5".into())], false);
            q.key(Key::Enter, false);
            q.idle();
            q.idle();
            ensure!(
                q.labels.iter().any(|(s, _)| s.contains("G18") && s.contains("100,50")),
                "Signed decimal offset"
            );
            -100.5
        } else {
            0.
        };
        q.save(&dir, &format!("Hoehe-{l:?}-Apply"))?;
        q.click_label(apply)?;
        q.idle();
        q.idle();
        ensure!(
            q.app.study.case().kh_static.as_ref().unwrap().fields[&key].number() == Some(expected),
            "Explicit signed offset"
        );
        ensure!(
            q.app.study.project.cases[1 - i].kh_static == other,
            "Variant"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic hotel project and a local launcher export"]
fn klimahaus_137_check_export() -> Result<()> {
    let source = std::env::var_os("KIONOV_KH_USAGE_STUDY").context("KIONOV_KH_USAGE_STUDY")?;
    let export =
        std::env::var_os("KIONOV_KH_USAGE_EXPORT_B").context("KIONOV_KH_USAGE_EXPORT_B")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    study.selected = 1;
    study.lang = Lang::De;
    let digest = store::fingerprint(&study.project);
    let mut q = Rig::new(study);
    q.height = 970;
    q.width = 1440;
    let loaded = |q: &mut Rig, title: &str| -> Result<()> {
        let now = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels.iter().any(|(s, _)| s.contains(title)) {
                return Ok(());
            }
            if now.elapsed().as_secs() > 120 {
                q.save(dir, "Export-Stand")?;
                anyhow::bail!("missing {title}")
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    };
    q.idle();
    q.nav(Page::Climate)?;
    loaded(&mut q, "Rechenklasse")?;
    q.click_label("Excel-Abgleich")?;
    q.click_label("ProCasaClima und XLSX")?;
    q.click_label("XLSX mit Projektstand vergleichen")?;
    q.idle();
    q.key(Key::Escape, false);
    q.idle();
    q.click_label("XLSX mit Projektstand vergleichen")?;
    q.idle();
    q.app.test_export_file(export.into())?;
    q.idle();
    q.click_label("Export prüfen")?;
    loaded(&mut q, "Alle verglichenen Felder")?;
    q.idle();
    q.save(dir, "Export-Entwurf")?;
    for text in ["KIONOV Hof KWK Solar B", "!J40", "!C19", "95,3296 m²", "3,9 %", "B546"] {
        ensure!(
            q.labels.iter().any(|(s, _)| s.contains(text)),
            "missing {text}"
        );
    }
    q.click_label("Alle verglichenen Felder")?;
    q.idle();
    q.click_label("Nur Abweichungen und offene Felder")?;
    q.app.study.lang = Lang::It;
    for (width, height) in [(1440, 970), (720, 640)] {
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        for text in ["1 differenza", "1 errore in XLSX"] {
            ensure!(
                q.labels.iter().any(|(s, _)| s.contains(text)),
                "missing {text}"
            );
        }
        q.save(dir, &format!("Esportazione-{width}"))?;
    }
    q.click_label("Torna a ProCasaClima e XLSX")?;
    q.idle();
    ensure!(
        digest == store::fingerprint(&q.app.study.project),
        "evidence changed"
    );
    Ok(())
}

#[test]
#[ignore = "uses the synthetic non-residential study and local 1.3.7"]
fn klimahaus_137_assumptions() -> Result<()> {
    let source = std::path::PathBuf::from(
        std::env::var_os("KIONOV_KH_USAGE_STUDY").context("KIONOV_KH_USAGE_STUDY")?,
    );
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(&source)?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    study.selected = 1;
    study.lang = Lang::De;
    let mut q = Rig::new(study);
    q.height = 970;
    q.width = 1440;
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Vergleich")?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Ansätze") {
            break;
        }
        ensure!(start.elapsed().as_secs() < 150, "comparison timing");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.save(dir, "Ansaetze-Jahr")?;
    q.click_label("Ansätze")?;
    for (width, height) in [(1440, 970), (1100, 720), (720, 640)] {
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        q.save(dir, &format!("Ansaetze-{width}"))?;
        if width == 1440 {
            for word in ["Hotel", "12,00", "9,00", "Nov", "36,97", "Jahreslauf", "08–18"] {
                ensure!(
                    q.labels.iter().any(|(s, _)| s.contains(word)),
                    "missing {word}"
                );
            }
        }
    }
    q.app.study.lang = Lang::It;
    for (width, height) in [(720, 640), (1440, 970)] {
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        q.save(dir, &format!("Ipotesi-{width}"))?;
        if width == 1440 {
            for word in ["Albergo", "12,00", "Nov", "Anno intero"] {
                ensure!(
                    q.labels.iter().any(|(s, _)| s.contains(word)),
                    "missing {word}"
                );
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_monthly_usage() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    kh::apply(
        &mut study,
        &std::fs::read("Beispiel/KlimaHaus-Kraft-Waerme.json")?,
    )?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    let wait = |q: &mut Rig, needle: &str| -> Result<()> {
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels.iter().any(|(s, _)| s == needle) {
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 120,
                "{needle} · {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        q.idle();
        Ok(())
    };
    wait(&mut q, "Rechenklasse")?;
    q.click_label("Klimastandort und Nutzung")?;
    q.idle();
    q.idle();
    let open = "Monatsnutzung und Warmwasser · Betten";
    ensure!(
        q.labels.iter().any(|(s, _)| s == open),
        "{:?}",
        q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
    );
    q.click_label(open)?;
    wait(&mut q, "Warmwasser im Jahr")?;
    q.save(dir, "Hotel-Monatsnutzung")?;
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s == "3 Sterne · ohne Wäscherei")
    );
    let first = q
        .labels
        .iter()
        .find(|(s, _)| s == "75")
        .map(|(_, p)| *p)
        .context("Januar · Belegung")?;
    q.click(first.x, first.y);
    q.key(Key::A, true);
    q.feed(vec![Event::Text("110".into())], false);
    q.idle();
    q.idle();
    ensure!(
        !q.labels
            .iter()
            .any(|(s, _)| s == "Übernehmen und berechnen" || s == "Warmwasser im Jahr"),
        "invalid edit"
    );
    q.key(Key::A, true);
    q.feed(vec![Event::Text("0".into())], false);
    q.idle();
    q.idle();
    ensure!(
        !q.labels.iter().any(|(s, _)| s == "Warmwasser im Jahr"),
        "stale result"
    );
    q.save(dir, "Hotel-Geschlossen")?;
    q.width = 980;
    q.height = 720;
    q.idle();
    q.idle();
    q.save(dir, "Hotel-Kompakt")?;
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.idle();
    q.click_label("Änderungen verwerfen")?;
    q.idle();
    q.idle();
    q.click_label(open)?;
    wait(&mut q, "Warmwasser im Jahr")?;
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual study and local unmodified agency forms"]
fn klimahaus_137_word_forms() -> Result<()> {
    use crate::klimahaus::static137::{Settings, application as request};
    use request::supplement::Kind;
    let Some(forms) = std::env::var_os("KIONOV_KH_FORMS") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    for (lang, ix, name, active) in [
        (Lang::De, 0, "Ausweis", Kind::M2),
        (Lang::It, 1, "Certificato", Kind::M2It),
    ] {
        let mut study = Study::open(Path::new(&source))?;
        ensure!(
            study.project.sample && study.project.uid == "DEMO-HUELLE-6",
            "test study"
        );
        study.selected = ix;
        study.lang = lang;
        let mut sources = std::collections::BTreeMap::new();
        let docs = [Kind::CertificateData, active]
            .map(|kind| Path::new(&forms).join(format!("{}.docx", kind.source())));
        sources.insert(study.case().name.clone(), docs.to_vec());
        request::apply(
            &mut study,
            Some(Path::new("Beispiel/KlimaHaus-Erklaerungen.json")),
            &sources,
        )?;
        let before = Settings::for_case(&study.project, study.case()).application;
        let mut q = Rig::new(study);
        q.width = 1440;
        q.height = 1030;
        q.idle();
        q.nav(Page::Climate)?;
        let has = |q: &Rig, title: &str| q.labels.iter().any(|(s, _)| s.contains(title));
        let start = std::time::Instant::now();
        while !has(&q, lang.t("Rechenklasse", "Classe di calcolo")) {
            q.idle();
            ensure!(start.elapsed().as_secs() < 120, "Calculation");
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        let click = |q: &mut Rig, t: &str| -> Result<()> {
            q.click_label(t)?;
            q.idle();
            q.idle();
            Ok(())
        };
        click(&mut q, lang.t("Ansuchen", "Domanda"))?;
        click(&mut q, lang.t("Zusatzblätter", "Altri moduli"))?;
        q.save(dir, name)?;
        ensure!(has(&q, lang.t("TEST-137-A", "TEST-137-B")), "Project");
        click(&mut q, lang.t("Formular und DOCX", "Modulo e DOCX"))?;
        ensure!(has(&q, Kind::CertificateData.output()), "certificate");
        // The summary at the right repeats the titles of the current sheets.
        for title in [Kind::CertificateData.name(lang), active.name(lang)] {
            let at = q
                .labels
                .iter()
                .find(|(t, at)| t.trim() == title && at.x < 1070.)
                .map(|(_, at)| *at)
                .with_context(|| title)?;
            q.click(at.x, at.y);
            q.idle();
            q.idle();
        }
        q.save(dir, &format!("{name}-M2"))?;
        ensure!(
            has(&q, lang.t("Beispiel Eigentum A", "Proprietà di prova B")),
            "Owner"
        );
        click(&mut q, active.groups(lang)[0])?;
        click(&mut q, active.groups(lang)[1])?;
        q.save(dir, &format!("{name}-M2-1"))?;
        ensure!(
            has(&q, lang.t("Ensembleschutz", "Tutela degli insiemi")),
            "Restrictions"
        );
        click(&mut q, lang.t("Prüfung", "Verifica"))?;
        q.save(dir, &format!("{name}-M2-Check"))?;
        ensure!(has(&q, lang.t("Gutachten", "parere")), "Review");
        click(&mut q, lang.t("Formular und DOCX", "Modulo e DOCX"))?;
        q.save(dir, &format!("{name}-M2-DOCX"))?;
        ensure!(has(&q, active.output()), "M2");
        click(
            &mut q,
            lang.t(
                "DOCX-Entwurf in die Projektmappe aufnehmen",
                "Includi bozza DOCX nel dossier",
            ),
        )?;
        ensure!(has(&q, lang.t("Verwerfen", "Annulla")), "Draft");
        click(&mut q, lang.t("Verwerfen", "Annulla"))?;
        let s = &q.app.study;
        ensure!(
            Settings::for_case(&s.project, s.case()).application == before,
            "Cancel"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the pinned Haus am Hof two-dormer Nature study and 1.3.7"]
fn klimahaus_137_pv_proposal() -> Result<()> {
    let Some(source) = std::env::var_os("KIONOV_KH_SOLAR_NATURE") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    study.selected = 1;
    study.lang = Lang::De;
    let previous = study
        .project
        .cases
        .iter()
        .map(|a| a.kh_static.clone())
        .collect::<Vec<_>>();
    let mut q = Rig::new(study);
    q.height = 1160;
    q.width = 1440;
    q.idle();
    q.nav(Page::Climate)?;
    let has = |q: &Rig, title: &str| q.labels.iter().any(|(s, _)| s.contains(title));
    let wait = |q: &mut Rig, title: &str, name: &str| -> Result<()> {
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if has(q, title) {
                break;
            }
            if start.elapsed().as_secs() > 60 {
                q.save(dir, &format!("PV-Fehler-{name}"))?;
                anyhow::bail!("missing {title}")
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Ok(())
    };
    wait(&mut q, "PV-Leistung prüfen", "Einstieg")?;
    q.click_label("PV-Leistung prüfen")?;
    q.idle();
    q.idle();
    q.save(dir, "PV-Ziele")?;
    ensure!(
        has(&q, "1 Modul für Art. 4.4") && has(&q, "3 Module für Nature 1.2"),
        "PV option"
    );
    q.click_label("3 Module für Nature 1.2 einplanen")?;
    wait(&mut q, "6,050 kWp", "Entwurf")?;
    q.save(dir, "PV-Zubau")?;
    ensure!(q.app.study.case().kh_static == previous[1], "draft only");
    q.width = 720;
    q.height = 640;
    q.idle();
    q.idle();
    q.save(dir, "PV-Zubau-720")?;
    q.click_label("Verwerfen")?;
    ensure!(q.app.study.case().kh_static == previous[1], "discard");
    q.app.study.lang = Lang::It;
    q.width = 1440;
    q.height = 1160;
    q.idle();
    q.idle();
    q.click_label("Bilancio")?;
    q.idle();
    q.idle();
    q.save(dir, "FV-Obiettivi")?;
    q.click_label("Prova 3 moduli per Nature 1.2")?;
    wait(&mut q, "6,050 kWp", "Bozza")?;
    q.save(dir, "FV-Bozza")?;
    q.click_label("Applica")?;
    q.idle();
    ensure!(
        q.app.study.project.cases[0].kh_static == previous[0],
        "unchanged A"
    );
    let cfg = q.app.study.case().kh_static.as_ref().unwrap();
    let count = cfg
        .solar
        .arrays
        .iter()
        .filter(|a| a.kind == crate::klimahaus::static137::solar::Kind::Pv)
        .map(|a| a.count())
        .sum::<usize>();
    ensure!(count == 11 && !cfg.solar.confirmed, "B and evidence");
    q.click_label("Bilancio")?;
    wait(&mut q, "6,050 kWp", "Applicata")?;
    q.save(dir, "FV-Aggiunta")?;
    ensure!(!has(&q, "1,319776 kWp"), "old warning after re-calculation");
    Ok(())
}

#[test]
#[ignore = "uses the pinned Haus am Hof plinth study and 1.3.7"]
fn klimahaus_137_comparison_months() -> Result<()> {
    let Some(source) = std::env::var_os("KIONOV_KH_METHOD_STUDY") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    study.selected = 1;
    study.lang = Lang::De;
    let mut q = Rig::new(study);
    q.height = 970;
    q.width = 1440;
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Vergleich")?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Heizmonate") {
            break;
        }
        if start.elapsed().as_secs() > 150 {
            q.save(dir, "Methoden-Ladefehler")?;
            anyhow::bail!("comparison timing")
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let has = |q: &Rig, title: &str| q.labels.iter().any(|(s, _)| s.contains(title));
    q.save(dir, "Methoden-Jahr")?;
    q.click_label("Heizmonate")?;
    for (width, height) in [(1440, 970), (1100, 720), (720, 640)] {
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        q.save(dir, &format!("Methoden-Heizen-{width}"))?;
        ensure!(
            has(&q, "2022 UTC") && has(&q, "Stunden − Excel"),
            "source and year"
        );
        if width == 1440 {
            for s in ["-718,18", "-871,84", "+153,66", "-1,97", "6,45"] {
                ensure!(has(&q, s), "value {s}");
            }
        }
    }
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    q.click_label("Raffrescamento")?;
    q.save(dir, "Metodi-Freddo-720")?;
    q.width = 1440;
    q.height = 970;
    q.idle();
    q.idle();
    q.save(dir, "Metodi-Freddo")?;
    ensure!(has(&q, "+613,49") && has(&q, "Orario − Excel"), "cooling");
    q.click_label("A · Disegno")?;
    let changed = std::time::Instant::now();
    loop {
        q.idle();
        if has(&q, "Orario − Excel") && q.app.study.selected == 0 {
            break;
        }
        ensure!(changed.elapsed().as_secs() < 150, "variant change timing");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.save(dir, "Metodi-Freddo-A")?;
    ensure!(has(&q, "+388,88"), "outside cooling season");
    q.click_label("Anno")?;
    ensure!(has(&q, "Excel coincide"), "annual");
    Ok(())
}

#[test]
#[ignore = "uses the synthetic combined Nature example and 1.3.7"]
fn klimahaus_137_pv_warning() -> Result<()> {
    let Some(source) = std::env::var_os("KIONOV_KH_SOLAR_NATURE") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    study.selected = 1;
    study.lang = Lang::De;
    let mut q = Rig::new(study);
    q.height = 970;
    q.idle();
    q.nav(Page::Climate)?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Rechenklasse") {
            break;
        }
        ensure!(start.elapsed().as_secs() < 150, "calculation timing");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let notice = |q: &Rig| {
        q.labels
            .iter()
            .any(|(s, _)| s.contains("0,366480 kWp") && s.contains("1,319776 kWp"))
    };
    for (width, height) in [(1440, 970), (1100, 720), (720, 640)] {
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        q.save(dir, &format!("PV-Pruefung-{width}"))?;
        ensure!(notice(&q), "annual warning");
    }
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    q.save(dir, "FV-Verifica")?;
    q.click_label("Verifica potenza FV")?;
    q.width = 1440;
    q.height = 1160;
    q.idle();
    q.idle();
    ensure!(
        notice(&q)
            && q.labels
                .iter()
                .any(|(s, _)| s == "ProCasaClima 1.3.7 · J41"),
        "FV"
    );
    q.save(dir, "FV-Solare")?;
    q.app.study.lang = Lang::De;
    q.idle();
    q.idle();
    q.save(dir, "PV-Solar")?;
    Ok(())
}

#[cfg(test)]
fn load_returned_project(
    q: &mut Rig,
    export: &Path,
    import: &Path,
    dir: &Path,
    label: &str,
) -> Result<()> {
    fn loaded(q: &mut Rig, marker: &str) -> Result<()> {
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels.iter().any(|(s, _)| s == marker) {
                return Ok(());
            }
            ensure!(
                start.elapsed().as_secs() < 120,
                "missing {marker} · {:?}",
                q.labels.iter().map(|(s, _)| s).take(36).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    q.idle();
    q.nav(Page::Climate)?;
    loaded(q, "Rechenklasse")?;
    q.click_label("Excel-Abgleich")?;
    q.click_label("ProCasaClima und XLSX")?;
    q.click_label("Rückimport aus Dateien prüfen")?;
    q.idle();
    q.idle();
    q.key(Key::Escape, false);
    q.idle();
    q.click_label("Rückimport aus Dateien prüfen")?;
    q.idle();
    q.app
        .test_direct_files(export.to_owned(), import.to_owned())?;
    q.idle();
    q.idle();
    q.save(dir, label)?;
    q.click_label("Dateien prüfen")?;
    loaded(q, "Rückimport aus Dateien")?;
    q.idle();
    q.idle();
    Ok(())
}

#[test]
#[ignore = "uses the pinned Haus am Hof cases with district heating and their official transfers"]
fn klimahaus_137_heating_check() -> Result<()> {
    let source = std::env::var("KIONOV_KH_DISTRICT_PIN")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (index, variant, factor, flag) in [(0, "A", "0,161", "Ja"), (1, "B", "0", "Nein")] {
        let import = std::env::var(format!("KIONOV_KH_HEAT_NETWORK_RETURNED_{variant}"))?;
        let export = std::env::var(format!("KIONOV_KH_HEAT_NETWORK_EXPORT_{variant}"))?;
        let study = Study::open(Path::new(&source))?;
        ensure!(
            study.project.sample && study.project.uid == "DEMO-HUELLE-6"
                && study.project.cases[index].name == variant,
            "test study"
        );
        let project = serde_json::to_value(&study.project)?;
        let digest = || -> Result<Vec<_>> {
            [&source, &export, &import]
                .iter()
                .map(|p| Ok(crate::store::hash(&std::fs::read(p)?)))
                .collect()
        };
        let files = digest()?;
        let mut q = Rig::new(study);
        q.height = 1240;
        q.app.path = Some(source.clone().into());
        q.app.study.lang = Lang::De;
        q.app.study.selected = index;
        load_returned_project(
            &mut q,
            Path::new(&export),
            Path::new(&import),
            dir,
            &format!("Fernwaerme-{variant}-Dateien"),
        )?;
        ensure!(
            q.labels.iter().any(|(s, _)| s.contains("K189")
                && s.contains("L191")
                && s.contains("Öffentliche Nutzung J6")),
            "Missing district input notice"
        );
        q.save(dir, &format!("Fernwaerme-{variant}-Import"))?;
        q.click_label("Probe")?;
        q.idle();
        q.idle();
        for marker in [
            format!("K189   {factor}"),
            format!("L191   {flag}"),
            "J6   Nein".into(),
            "154 wie im Original".into(),
            "0 abweichend".into(),
        ] {
            ensure!(q.labels.iter().any(|(s, _)| s.contains(&marker)), "{variant} · {marker}");
        }
        fn scroll(q: &mut Rig, distance: f32) {
            q.feed(vec![Event::PointerMoved(pos2(392., 522.))], false);
            q.feed(
                vec![Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., distance),
                    modifiers: Modifiers::NONE,
                }],
                false,
            );
            for _ in 0..15 {
                q.idle();
            }
        }
        for (width, height) in [(1440, 900), (1280, 720), (720, 640)] {
            q.width = width;
            q.height = height;
            for lang in [Lang::De, Lang::It] {
                q.app.study.lang = lang;
                q.idle();
                q.idle();
                let title = lang.t("Fernwaerme", "Teleriscaldamento");
                q.save(dir, &format!("{title}-{variant}-{width}"))?;
                for label in [
                    lang.t("154 wie im Original", "154 come in origine"),
                    lang.t("weitere Eingaben prüfen", "altri dati da verificare"),
                ] {
                    ensure!(
                        q.labels.iter().any(|(s, at)| s.contains(label)
                            && (0.0..height as f32 - 24.).contains(&at.y)),
                        "{variant} · {width} · {label}"
                    );
                }
                if width <= 1280 {
                    scroll(&mut q, -258.);
                    q.save(dir, &format!("{title}-{variant}-{width}-Details"))?;
                }
                for label in ["K189", "L191", lang.t("Öffentliche Nutzung J6", "Uso pubblico J6")] {
                    ensure!(
                        q.labels.iter().any(|(s, _)| s.contains(label)),
                        "{variant} · {width} · {label}"
                    );
                }
                if width <= 1280 {
                    scroll(&mut q, 1600.);
                }
            }
        }
        assert_eq!(files, digest()?);
        ensure!(project == serde_json::to_value(&q.app.study.project)?, "study unchanged");
    }
    Ok(())
}

#[test]
#[ignore = "uses the pinned Haus am Hof with costs, Launcher XLSX and its separate import"]
fn klimahaus_137_direct_check() -> Result<()> {
    let Ok(import) = std::env::var("KIONOV_KH_DIRECT_IMPORT") else {
        return Ok(());
    };
    let source = std::env::var("KIONOV_KH_DIRECT_STUDY")?;
    let export = std::env::var("KIONOV_KH_DIRECT_EXPORT")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let study = Study::open(Path::new(&source))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    let mut q = Rig::new(study);
    q.height = 1240;
    q.app.path = Some(source.clone().into());
    q.app.study.lang = Lang::De;
    q.app.study.selected = 0;
    let digest = || -> Result<Vec<_>> {
        [&source, &export, &import]
            .iter()
            .map(|p| Ok(crate::store::hash(&std::fs::read(p)?)))
            .collect()
    };
    let files = digest()?;
    let project = serde_json::to_value(&q.app.study.project)?;
    load_returned_project(
        &mut q,
        Path::new(&export),
        Path::new(&import),
        dir,
        "Import-Dateien",
    )?;
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.contains("109 / 109") && s.contains("108 ") && s.contains("D22")),
        "Kosten"
    );
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("PV-Prüfung")
            && s.contains("95,3296")
            && s.contains("nicht erfüllt")),
        "PV"
    );
    q.save(dir, "Import-Verluste")?;
    q.click_label("Nur Wirtschaftlichkeit")?;
    q.idle();
    q.idle();
    q.save(dir, "Import-Filter")?;
    q.click_label("Rechenwerte")?;
    q.idle();
    q.idle();
    q.click_label("Nur Wirtschaftlichkeit")?;
    q.idle();
    q.idle();
    ensure!(
        !q.labels
            .iter()
            .any(|(s, _)| s.contains("PV-Prüfung Südtirol")),
        "Filter"
    );
    q.save(dir, "Import-Kostenwerte")?;
    q.click_label("Probe")?;
    q.idle();
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("145 wie im Original") && s.contains("0 abweichend")),
        "trial results"
    );
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("108 Kostenfelder") && s.contains("95524,94"))
        && q.labels.iter().any(|(s, _)| s.contains("Marktzins D22") && s.contains("101768,34"))
        && q.labels.iter().any(|(s, _)| s.contains("PV-Fläche J40") && s.contains("PV erfüllt")),
        "steps"
    );
    q.save(dir, "Import-Probe")?;
    q.click_label("24 weitere Eingaben prüfen")?;
    q.idle();
    q.idle();
    q.save(dir, "Import-Kontrolle")?;
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("119 ergänzt") && s.contains("14 Fehlereinträge entfernt"))
            && q.labels.iter().any(|(s, _)| s.contains("Bauteiltyp 5") && s.contains("Fenster 4") && s.contains("Erdreich im Detail 14"))
            && q.labels.iter().any(|(s, _)| s == "1!P6"),
        "Control with all inputs"
    );
    q.click_label("Rechenwerte der Kontrolle anzeigen")?;
    q.idle();
    q.idle();
    q.save(dir, "Import-Kontrollwerte")?;
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("145 wie im Original") && s.contains("0 abweichend")),
        "Results with all original inputs"
    );
    q.app.study.lang = Lang::It;
    q.width = 1240;
    q.height = 960;
    q.idle();
    q.idle();
    q.click_label("Mostra i risultati del controllo")?;
    q.idle();
    q.idle();
    q.save(dir, "Import-Controllo")?;
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("Tipo di struttura 5") && s.contains("Finestre 4")),
        "Dati"
    );
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 1240;
    q.idle();
    q.idle();
    q.click_label("Probe")?;
    q.idle();
    q.idle();
    q.click_label("Ergänzte Eingaben anzeigen")?;
    q.idle();
    q.idle();
    q.save(dir, "Import-Ergaenzungen")?;
    ensure!(
        q.labels.iter().any(|(s, _)| s == "KOSTEN AUS DER XLSX")
            && q.labels.iter().any(|(s, _)| s.contains("Costi-Benefici!") && s.contains(" → ")),
        "trial fields"
    );
    q.app.study.lang = Lang::It;
    q.width = 1250;
    q.height = 930;
    q.idle();
    q.idle();
    q.click_label("Mostra i dati integrati")?;
    q.idle();
    q.idle();
    q.save(dir, "Import-Prova")?;
    ensure!(q.labels.iter().any(|(s, _)| s.contains("145 come in origine")), "Prova");
    q.app.study.lang = Lang::De;
    q.width = 720;
    q.height = 640;
    q.idle();
    q.idle();
    q.save(dir, "Import-Probe-720")?;
    q.width = 1440;
    q.height = 1240;
    q.idle();
    q.idle();
    q.click_label("XLSX → Import")?;
    for (width, height) in [(1280, 720), (980, 720), (720, 640)] {
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        q.save(dir, &format!("Import-Verluste-{width}"))?;
    }
    q.width = 1140;
    q.height = 920;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.contains("Verifica FV") && s.contains("95,3296")),
        "FV"
    );
    q.save(dir, "Import-Perdite")?;
    q.click_label("Torna a ProCasaClima e XLSX")?;
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s == "Verifica la reimportazione da file"),
        "Ritorno"
    );
    assert_eq!(files, digest()?);
    ensure!(
        project == serde_json::to_value(&q.app.study.project)?,
        "study unchanged"
    );
    Ok(())
}

#[test]
#[ignore = "uses the synthetic cost study and local 1.3.7 template"]
fn klimahaus_137_select_labour_rows() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let Some(source) = std::env::var_os("KIONOV_KH_ALL_COSTS") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    study.selected = 0;
    study.lang = Lang::De;
    let mut q = Rig::new(study);
    q.height = 1040;
    q.width = 1440;
    q.idle();
    q.nav(Page::Climate)?;
    let ready = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Rechenklasse") {
            break;
        }
        ensure!(ready.elapsed().as_secs() < 150, "calculation timing");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.click_label("Jahresbilanz")?;
    q.idle();
    q.idle();
    q.click_label("Kosten im Detail")?;
    q.idle();
    q.idle();
    q.click_label("Prüfung")?;
    q.idle();
    q.idle();
    q.save(dir, "Kosten-Zwischenzeilen")?;
    let msg = kh::economics::issue("excluded-11", Lang::De);
    q.click_label(&msg)?;
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.contains("ProCasaClima berücksichtigt hier")),
        "Warnung beim Bearbeiten"
    );
    q.save(dir, "Kosten-Arbeitslohn")?;
    q.app.study.lang = Lang::It;
    q.width = 920;
    q.idle();
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("Qui ProCasaClima")),
        "avviso"
    );
    q.save(dir, "Costi-Manodopera")?;
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "reads an open, fresh launcher copy without transferring data"]
fn klimahaus_137_launcher_empty() -> Result<()> {
    let (Ok(path), Ok(xlsm), Ok(variant)) = (
        std::env::var("KIONOV_KH_EMPTY_STUDY"),
        std::env::var("KIONOV_KH_EMPTY_PROJECT"),
        std::env::var("KIONOV_KH_EMPTY_VARIANT"),
    ) else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&path))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "Haus am Hof"
    );
    study.selected = study
        .project
        .cases
        .iter()
        .position(|v| v.name == variant)
        .context("A/B")?;
    study.lang = Lang::De;
    let mut q = Rig::new(study);
    q.app.path = Some(path.into());
    q.height = 1240;
    q.idle();
    q.nav(Page::Climate)?;
    fn loaded(q: &mut Rig, marker: &str) -> Result<()> {
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels.iter().any(|(s, _)| s.starts_with(marker)) {
                return Ok(());
            }
            ensure!(
                start.elapsed().as_secs() < 160,
                "{marker} · {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    loaded(&mut q, "Rechenklasse")?;
    q.click_label("ProCasaClima und XLSX")?;
    loaded(&mut q, "Offenes Launcher-Projekt wählen")?;
    q.app.test_137_target(xlsm.clone().into());
    q.idle();
    q.idle();
    q.save(dir, "Launcher-Auswahl")?;
    q.app.study.lang = Lang::It;
    for width in [1280, 920, 720] {
        q.width = width;
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(s, _)| s == "Verifica progetto vuoto"),
            "Verifica"
        );
        q.save(dir, &format!("Launcher-Scelta-{width}"))?;
    }
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 1240;
    q.idle();
    q.idle();
    let before = crate::store::file_hash(Path::new(&xlsm))?;
    q.click_label("Leeres Projekt prüfen")?;
    loaded(&mut q, "Eingabefelder werden geprüft")?;
    q.idle();
    q.idle();
    q.save(dir, "Launcher-Pruefung")?;
    loaded(&mut q, "Mappe ist leer und bereit")?;
    q.idle();
    q.idle();
    q.save(dir, "Launcher-Leer")?;
    ensure!(
        before == crate::store::file_hash(Path::new(&xlsm))?,
        "Projekt unverändert"
    );
    Ok(())
}

#[test]
#[ignore = "uses the separate F2 example with an explicit grade and mounting data"]
fn klimahaus_137_raft_fem() -> Result<()> {
    // Historical fixture with a second 262 m elevation offset.
    let source = std::env::var("KIONOV_KH_RAFT_TEST")?;
    raft_probe(&source, ["13,627 °C", "4,779 °C", "10,063 °C"], true)
}

#[test]
#[ignore = "UI · Nature A.11 at municipal elevation with support insulation and station climate"]
fn klimahaus_137_nature_raft() -> Result<()> {
    let source = std::env::var("KIONOV_KH_TEST_STUDY")?;
    raft_probe(&source, ["18,198 °C", "6,251 °C", "17,408 °C"], false)
}

#[cfg(test)]
fn raft_probe(source: &str, [corner, ground, threshold]: [&str; 3], below: bool) -> Result<()> {
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.height = 1240;
    q.idle();
    q.nav(Page::Climate)?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Rechenklasse") {
            break;
        }
        ensure!(
            start.elapsed().as_secs() < 150,
            "{:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.click_label("Anforderungen")?;
    q.idle();
    q.click_label("Details")?;
    q.idle();
    q.idle();
    q.click_label("Anschlüsse")?;
    q.idle();
    q.idle();
    let at = q
        .labels
        .iter()
        .find(|(t, _)| t.starts_with("KH-… · J-"))
        .context("Suche")?
        .1;
    q.click(at.x, at.y);
    q.feed(vec![Event::Text("J-0045".into())], false);
    q.idle();
    q.idle();
    let ready = |q: &mut Rig, expected: &str| -> Result<()> {
        q.click_label("2D-Schnitt berechnen")?;
        let clock = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels.iter().any(|(s, _)| s == expected) {
                break;
            }
            ensure!(
                clock.elapsed().as_secs() < 120
                    && q.labels
                        .iter()
                        .any(|(s, _)| s.contains("Berechnung abbrechen")),
                "FEM F2 {expected} · {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        q.idle();
        q.idle();
        Ok(())
    };
    q.click_label("Sockelhöhe und Randdämmung")?;
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s == "Gelände unter Fertigfußboden"),
        "Sockel"
    );
    q.save(dir, "FEM-Sockeldaten")?;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    q.save(dir, "FEM-Zoccolo")?;
    q.app.study.lang = Lang::De;
    q.idle();
    q.idle();
    q.click_label("Temperaturen")?;
    q.idle();
    q.idle();
    ready(&mut q, corner)?;
    ensure!(q.labels.iter().any(|(s, _)| s == ground), "T Erdreich");
    q.save(dir, "FEM-Sockel")?;
    q.click_label("Gesamtschnitt")?;
    q.idle();
    q.idle();
    q.save(dir, "FEM-Erdreich")?;
    q.click_label("Zurück zur Temperaturprüfung")?;
    q.idle();
    q.idle();
    let at = q
        .labels
        .iter()
        .find(|(t, _)| t == "J-0045")
        .context("J-0045")?
        .1;
    q.click(at.x, at.y);
    q.key(Key::A, true);
    q.feed(vec![Event::Text("J-0120".into())], false);
    q.idle();
    q.idle();
    ready(&mut q, threshold)?;
    ensure!(
        q.labels.iter().any(|(s, _)| s == "2D-Vorprüfung · unter Grenzwert") == below
            && !q.labels.iter().any(|(s, _)| s.contains("verfehlt · 0")),
        "Modell und Nachweis"
    );
    q.save(dir, "FEM-Schwelle")?;
    q.app.study.lang = Lang::It;
    for width in [1280, 980, 720] {
        q.width = width;
        q.height = if width == 720 { 960 } else { 1240 };
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(s, _)| s == threshold),
            "Soglia {width}"
        );
        q.save(dir, &format!("FEM-Soglia-{width}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic installation case"]
fn klimahaus_137_mount_fem() -> Result<()> {
    let Ok(source) = std::env::var("KIONOV_KH_MOUNT_TEST") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 0;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Rechenklasse") {
            break;
        }
        ensure!(
            start.elapsed().as_secs() < 150,
            "{:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.click_label("Anforderungen")?;
    q.idle();
    q.click_label("Details")?;
    q.idle();
    q.idle();
    q.click_label("Anschlüsse")?;
    q.idle();
    q.idle();
    let at = q
        .labels
        .iter()
        .find(|(t, _)| t.starts_with("KH-… · J-"))
        .context("Suche")?
        .1;
    q.click(at.x, at.y);
    q.feed(vec![Event::Text("J-0072".into())], false);
    q.idle();
    q.idle();
    q.click_label("Einbauschnitt für die 2D-Prüfung")?;
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.starts_with("Eigene Angaben für") && s.ends_with("F-20")),
        "F-20"
    );
    q.save(dir, "FEM-Fenstereinbau")?;
    q.click_label("Temperaturen")?;
    q.idle();
    q.idle();
    q.click_label("2D-Schnitt berechnen")?;
    let clock = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s.contains("17,086 °C")) {
            break;
        }
        ensure!(
            clock.elapsed().as_secs() < 60
                && q.labels
                    .iter()
                    .any(|(s, _)| s.contains("Berechnung abbrechen")),
            "FEM {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.idle();
    q.idle();
    q.save(dir, "FEM-Laibung")?;
    q.click_label("Gesamtschnitt")?;
    q.idle();
    q.idle();
    ensure!(q.labels.iter().any(|(s, _)| s == "Ausschnitt"));
    q.save(dir, "FEM-Laibung-Gesamt")?;
    q.click_label("Ausschnitt")?;
    q.idle();
    q.idle();
    ensure!(q.labels.iter().any(|(s, _)| s == "Gesamtschnitt"));
    q.width = 1220;
    q.height = 1290;
    q.idle();
    q.idle();
    for t in ["17,376 °C", "17,892 °C", "17,001 °C"] {
        ensure!(
            q.labels.iter().any(|(s, _)| s == t),
            "{t} · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
    }
    q.save(dir, "FEM-Fuge")?;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    ensure!(q.labels.iter().any(|(s, _)| s == "Lato telaio"));
    q.save(dir, "FEM-Giunto")?;
    q.click_label("Torna alla verifica della temperatura")?;
    q.idle();
    q.idle();
    q.click_label("Nodi")?;
    q.idle();
    q.idle();
    ensure!(q.labels.iter().any(|(s, _)| s == "Ipotesi di esempio"));
    q.save(dir, "FEM-Posa")?;
    Ok(())
}

#[test]
#[ignore = "uses the separate synthetic A.11 project with local PDF markers"]
fn klimahaus_137_wb_fem() -> Result<()> {
    let Ok(source) = std::env::var("KIONOV_KH_A11_TEST") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 0;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Rechenklasse") {
            break;
        }
        ensure!(
            start.elapsed().as_secs() < 150,
            "{:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.click_label("Anforderungen")?;
    q.idle();
    q.click_label("Details")?;
    q.idle();
    q.idle();
    q.click_label("Temperaturen")?;
    q.idle();
    q.idle();
    let mut at = q
        .labels
        .iter()
        .find(|(t, _)| t.starts_with("KH-… · J-"))
        .context("Suche")?
        .1;
    q.click(at.x, at.y);
    q.feed(vec![Event::Text("J-0045".into())], false);
    q.idle();
    q.idle();
    q.click_label("2D-Schnitt berechnen")?;
    q.idle();
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("Erdreich")),
        "Erdanschluss"
    );
    q.save(dir, "FEM-Details-offen")?;
    q.click_label("Zurück zur Temperaturprüfung")?;
    q.idle();
    q.idle();
    at = q.labels.iter().find(|(s, _)| s == "J-0045").context("J-0045")?.1;
    q.click(at.x, at.y);
    q.key(Key::A, true);
    q.feed(vec![Event::Text("J-0014".into())], false);
    q.idle();
    q.idle();
    q.click_label("2D-Schnitt berechnen")?;
    let clock = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s.contains("Einspringende Ecke mit Innenwand")) {
            break;
        }
        ensure!(
            clock.elapsed().as_secs() < 60 && q.labels.iter().any(|(s, _)| s == "Berechnung abbrechen"),
            "FEM Eckanschluss {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.idle();
    q.idle();
    q.save(dir, "FEM-Ecke-Trennwand")?;
    q.click_label("Zurück zur Temperaturprüfung")?;
    q.idle();
    q.idle();
    at = q.labels.iter().find(|(s, _)| s == "J-0014").context("J-0014")?.1;
    q.click(at.x, at.y);
    q.key(Key::A, true);
    q.feed(vec![Event::Text("J-0003".into())], false);
    q.idle();
    q.idle();
    q.click_label("2D-Schnitt berechnen")?;
    let clock = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s.contains("17,669 °C")) {
            break;
        }
        ensure!(
            clock.elapsed().as_secs() < 40
                && q.labels
                    .iter()
                    .any(|(s, _)| s.contains("Berechnung abbrechen")),
            "FEM {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.idle();
    q.idle();
    q.save(dir, "FEM-Aussenkante")?;
    q.app.study.lang = Lang::It;
    for width in [1280, 980, 720] {
        q.width = width;
        q.height = 720;
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(s, _)| s.contains("17,669 °C")),
            "Temperatura {width}"
        );
        q.save(dir, &format!("FEM-Angolo-{width}"))?;
    }
    q.click_label("Torna alla verifica della temperatura")?;
    q.idle();
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s == "Calcola sezione 2D"),
        "Ritorno FEM"
    );
    Ok(())
}

#[test]
#[ignore = "uses the separate synthetic A.11 project with local PDF markers"]
fn klimahaus_137_a11() -> Result<()> {
    let Ok(source) = std::env::var("KIONOV_KH_A11_TEST") else {
        return Ok(());
    };
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        if q.labels.iter().any(|(s, _)| s == "Rechenklasse") {
            break;
        }
        ensure!(
            start.elapsed().as_secs() < 150,
            "{:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    q.click_label("Anforderungen")?;
    q.idle();
    q.click_label("Details")?;
    q.idle();
    q.idle();
    q.click_label("Anschlüsse")?;
    q.idle();
    q.idle();
    q.click_label("A.11 · 2/4")?;
    q.idle();
    q.idle();
    q.save(dir, "A11-Auswahl")?;
    q.click_label("Temperaturen")?;
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s == "Als gelöst aus der Bilanz genommen"),
        "A.11 fehlt · {:?}",
        q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
    );
    q.save(dir, "A11-Ergebnis")?;
    q.app.study.lang = Lang::It;
    for width in [1280, 980, 720] {
        q.width = width;
        q.height = 720;
        q.idle();
        q.idle();
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s == "Escluso dal bilancio come nodo risolto"),
            "A.11 IT"
        );
        q.save(dir, &format!("A11-Esito-{width}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_plan_parcel() -> Result<()> {
    use crate::klimahaus::{cad, static137 as kh};
    let src = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let save = Path::new(&out);
    std::fs::create_dir_all(save)?;
    let mut study = kh::test_roof(Path::new(&src), 35., true)?;
    kh::apply(
        &mut study,
        include_bytes!("../../Beispiel/KlimaHaus-Grundstueck.json"),
    )?;
    study.lang = Lang::De;
    study.selected = 0;
    let dir = std::env::temp_dir().join(format!("kh-{}", crate::store::unique()));
    let file = cad::working(&study, "KH-30-0", &dir, Lang::De)?;
    let mut data: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
    for line in data["items"].as_array_mut().unwrap() {
        for e in ["a", "b"] {
            let v = &mut line[e]["x"];
            if v.as_f64() == Some(13.) {
                *v = serde_json::json!(12.);
            } else if v.as_f64() == Some(16.) {
                *v = serde_json::json!(16.5);
            }
        }
    }
    let edit = dir.join("Lotto.json");
    std::fs::write(&edit, serde_json::to_vec(&data)?)?;
    for l in [Lang::De, Lang::It] {
        let mut q = Rig::new(study.clone());
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label("Pläne")?;
        q.app.study.lang = l;
        if l == Lang::It {
            q.width = 1280;
            q.height = 720;
        }
        q.idle();
        q.idle();
        let launch = |q: &mut Rig| -> Result<()> {
            q.app.stage_plan(edit.clone());
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels
                    .iter()
                    .any(|(s, _)| s == l.t("In Variante A übernehmen", "Applica alla variante A"))
                {
                    ensure!(q.labels.iter().any(|(s, _)| s == "Wkw I17"), "Wkw");
                    ensure!(q.labels.iter().any(|(s, _)| s == "W03"), "W03");
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 30,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(32));
            }
            q.idle();
            Ok(())
        };
        let before = crate::store::fingerprint(&q.app.study);
        launch(&mut q)?;
        q.save(save, &format!("Grundstueck-Import-{l:?}"))?;
        q.click_label(l.t("Zurück zum Grundstück", "Torna al lotto"))?;
        q.idle();
        ensure!(before == crate::store::fingerprint(&q.app.study));
        launch(&mut q)?;
        q.click_label(l.t("In Variante A übernehmen", "Applica alla variante A"))?;
        q.idle();
        q.idle();
        let state = &q.app.study;
        let cfg = state.case().kh_static.as_ref().unwrap();
        ensure!(!cfg.audit.has("water_verified") && cfg.surfaces_confirmed);
        let parcel = crate::klimahaus::derive(&state.project, state.case())?
            .parcel
            .unwrap();
        ensure!(
            (parcel.area_m2 - 430.5).abs() < 1e-8 && (parcel.allocated[&17] - 30.).abs() < 1e-8
        );
        ensure!(state.project.cases[1].kh_static == study.project.cases[1].kh_static);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local 1.3.7 template"]
fn klimahaus_137_parcel() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let src = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = kh::test_roof(Path::new(&src), 35., true)?;
    kh::apply(
        &mut study,
        include_bytes!("../../Beispiel/KlimaHaus-Grundstueck.json"),
    )?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;

    fn find(q: &mut Rig, marker: &str) -> Result<egui::Pos2> {
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if let Some((_, at)) = q.labels.iter().find(|(t, _)| t.contains(marker)) {
                return Ok(*at);
            }
            ensure!(
                start.elapsed().as_secs() < 75,
                "{marker} · {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(55));
        }
    }
    find(&mut q, "Rechenklasse")?;

    q.click_label("Jahresbilanz")?;
    q.idle();
    q.idle();
    q.click_label("Grundstück und Wasser")?;
    find(&mut q, "Nutzungstage")?;
    q.click_label("Nutzung und Regenwasser")?;
    q.click_label("Grundstücksplan")?;
    find(&mut q, "W01")?;
    q.idle();
    q.idle();
    q.save(dir, "Grundstueck-Plan")?;
    let old = q.app.study.case().kh_static.clone();
    q.click_label("Letzter zurück")?;
    find(&mut q, "Übernehmen")?;
    q.click_label("Übernehmen")?;
    find(&mut q, "Gebäude außerhalb")?;
    ensure!(q.app.study.case().kh_static == old);
    q.click_label("Verwerfen")?;
    find(&mut q, "W01")?;
    q.click_label("Punkte")?;
    find(&mut q, "Modellkoordinaten")?;
    q.save(dir, "Grundstueck-Punkte")?;
    q.click_label("Beläge")?;
    find(&mut q, "Speicher für Hauswasser")?;
    q.click_label("Speicher für Hauswasser")?;
    q.click_label("Sickerschacht")?;
    find(&mut q, "Übernehmen")?;
    q.save(dir, "Grundstueck-Belaege")?;
    ensure!(q.app.study.case().kh_static == old);
    q.app.study.selected = 0;
    q.idle();
    q.idle();
    find(&mut q, "Formular")?;
    find(&mut q, "Grundstücksgrenze")?;
    ensure!(
        !q.labels
            .iter()
            .any(|(s, _)| s == "Übernehmen" || s == "Berechnungen exportieren")
    );
    q.app.study.selected = 1;
    q.idle();
    q.idle();
    find(&mut q, "Sickerschacht")?;
    find(&mut q, "Übernehmen")?;
    q.click_label("Übernehmen")?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        let data = q.app.study.case().kh_static.as_ref().unwrap();
        if data.parcel.as_ref().unwrap().types[&16].route == 4 {
            ensure!(!data.audit.has("water_verified") && data.reference.is_none());
            break;
        }
        ensure!(start.elapsed().as_secs() < 70, "plot change");
        std::thread::sleep(std::time::Duration::from_millis(55));
    }
    find(&mut q, "Grundstücksgrenze")?;
    q.app.study.lang = Lang::It;
    q.width = 980;
    q.height = 720;
    q.idle();
    q.idle();
    find(&mut q, "Confine del lotto")?;
    q.save(dir, "Lotto-Pianta")?;
    q.click_label("Bilancio")?;
    find(&mut q, "Proiezione edificio")?;
    q.save(dir, "Lotto-Bilancio")?;
    q.app.study.lang = Lang::De;
    q.width = 1280;
    q.height = 720;
    q.idle();
    q.idle();
    q.click_label("Plan")?;
    q.save(dir, "Grundstueck-1280")?;
    let (_, label) = q.labels.iter().find(|(t, _)| t == "3").context("corner")?;
    let start = *label + egui::vec2(-10., 10.);
    let end = start + egui::vec2(12., -4.);
    q.feed(vec![Event::PointerMoved(start)], false);
    q.feed(
        vec![Event::PointerButton {
            pos: start,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        false,
    );
    q.feed(vec![Event::PointerMoved(end)], false);
    q.feed(
        vec![Event::PointerButton {
            pos: end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        false,
    );
    q.idle();
    q.idle();
    ensure!(q.labels.iter().any(|(s, _)| s == "Übernehmen"), "drag");
    ensure!(
        !q.labels.iter().any(|(s, _)| s.starts_with("Gesamt 420,")),
        "area after drag"
    );
    q.click_label("Verwerfen")?;
    find(&mut q, "Gesamt 420,")?;
    q.width = 720;
    q.height = 680;
    q.idle();
    q.idle();
    q.save(dir, "Grundstueck-Schmal")?;
    find(&mut q, "Grundstücksgrenze")?;
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local 1.3.7 template"]
fn klimahaus_137_water() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let src = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&src))?;
    kh::apply(
        &mut study,
        include_bytes!("../../Beispiel/KlimaHaus-Prueffaelle.json"),
    )?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;

    fn find(q: &mut Rig, marker: &str) -> Result<egui::Pos2> {
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if let Some((_, at)) = q.labels.iter().find(|(t, _)| t.contains(marker)) {
                return Ok(*at);
            }
            ensure!(
                start.elapsed().as_secs() < 100,
                "{marker} · {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(55));
        }
    }
    find(&mut q, "Rechenklasse")?;

    q.click_label("Jahresbilanz")?;
    q.idle();
    q.idle();
    q.click_label("Grundstück und Wasser")?;
    find(&mut q, "Nutzungstage")?;
    q.click_label("Nutzung und Regenwasser")?;
    q.click_label("Wasserbilanz Nature")?;
    find(&mut q, "350 Tage einsetzen")?;
    q.save(dir, "Wasser-Wohntage")?;
    let old = q.app.study.case().kh_static.clone();
    q.click_label("350 Tage einsetzen")?;
    find(&mut q, "Übernehmen")?;
    ensure!(q.app.study.case().kh_static == old);
    q.click_label("Verwerfen")?;
    ensure!(q.app.study.case().kh_static == old);
    q.click_label("350 Tage einsetzen")?;
    q.click_label("Übernehmen")?;
    let start = std::time::Instant::now();
    loop {
        q.idle();
        let data = q.app.study.case().kh_static.as_ref().unwrap();
        if data
            .fields
            .get("Wkw-idrico!I41")
            .and_then(kh::Input::number)
            == Some(350.)
        {
            ensure!(!data.audit.has("water_verified") && data.reference.is_none());
            break;
        }
        ensure!(start.elapsed().as_secs() < 70, "water change");
        std::thread::sleep(std::time::Duration::from_millis(55));
    }
    find(&mut q, "Aus Jahressummen")?;
    q.idle();
    q.idle();
    q.save(dir, "Wasser-Bilanz")?;
    q.app.study.lang = Lang::It;
    q.width = 980;
    q.height = 720;
    q.idle();
    q.idle();
    find(&mut q, "Dai totali annui")?;
    q.save(dir, "Acqua-Bilancio")?;
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.idle();
    q.click_label("Wasserbilanz Nature")?;
    q.click_label("Sanitärausstattung")?;
    find(&mut q, "Datenblatt · Bidet")?;
    q.idle();
    q.idle();
    q.save(dir, "Wasser-Datenblatt")?;
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local 1.3.7 template"]
fn klimahaus_137_plan_dimensions() -> Result<()> {
    use crate::klimahaus::{
        geometry::{Foundation, Gauge},
        static137 as kh,
    };
    let src = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&src))?;
    kh::apply(
        &mut study,
        &std::fs::read("Beispiel/KlimaHaus-Verkleidungen.json")?,
    )?;
    study.lang = Lang::De;
    study.selected = 1;
    let cfg = study.project.cases[1].kh_static.as_mut().unwrap();
    cfg.gauge = Some(Gauge {
        foundation: Foundation::Raft,
        roof_depth_mm: Some(360.),
        ..Default::default()
    });
    cfg.surfaces_confirmed = true;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    fn find(q: &mut Rig, marker: &str) -> Result<egui::Pos2> {
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if let Some((_, at)) = q.labels.iter().find(|(t, _)| t.contains(marker)) {
                return Ok(*at);
            }
            ensure!(
                start.elapsed().as_secs() < 30,
                "{marker} · {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(55));
        }
    }
    find(&mut q, "Rechenklasse")?;
    q.click_label("Jahresbilanz")?;
    q.click_label("Modell und Hinweise")?;
    q.click_label("Planmaße")?;
    find(&mut q, "Gesamtstärke")?;
    q.save(dir, "Planmasse-B")?;
    let at = find(&mut q, "GD02@1")?;
    q.click(at.x, at.y);
    let at = find(&mut q, "DA02@1")?;
    q.click(at.x, at.y);
    q.idle();
    q.idle();
    find(&mut q, "352,20")?;
    q.save(dir, "Planmasse-Dach")?;
    q.app.study.lang = Lang::It;
    q.width = 980;
    q.height = 720;
    q.idle();
    q.idle();
    find(&mut q, "Spessore totale")?;
    q.save(dir, "Quote-Tetto")?;
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.idle();
    let at = find(&mut q, "Alle Dächer mit Bekleidung")?;
    q.click(at.x, at.y);
    find(&mut q, "Übernehmen und berechnen")?;
    ensure!(
        q.app
            .study
            .case()
            .kh_static
            .as_ref()
            .unwrap()
            .surfaces_confirmed
    );
    q.click_label("Ergebnis")?;
    find(&mut q, "Entwurf prüfen")?;
    ensure!(!q.labels.iter().any(|(t, _)| t == "Berechnungen exportieren"));
    q.app.study.selected = 0;
    q.idle();
    find(&mut q, "Rechenklasse")?;
    find(&mut q, "Modell und Standort")?;
    ensure!(!q.labels.iter().any(|(t, _)| t == "Entwurf prüfen"));
    q.app.study.selected = 1;
    q.idle();
    find(&mut q, "Rechenklasse")?;
    q.click_label("Entwurf prüfen")?;
    find(&mut q, "Übernehmen und berechnen")?;
    q.save(dir, "Planmasse-Entwurf")?;
    q.click_label("Übernehmen und berechnen")?;
    let saved = q.app.study.case().kh_static.as_ref().unwrap();
    ensure!(!saved.surfaces_confirmed && saved.reference.is_none());
    ensure!((saved.gauge.unwrap().roof_depth_mm.unwrap() - 352.2).abs() < 1e-6);
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_ventilated_details() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let mut study = Study::open(Path::new(&source))?;
    kh::apply(
        &mut study,
        &std::fs::read("Beispiel/KlimaHaus-Verkleidungen.json")?,
    )?;
    study.lang = Lang::De;
    study.selected = 0;
    let mut q = Rig::new(study);
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    q.idle();
    q.click_label("Details")?;
    q.idle();
    for lang in [Lang::De, Lang::It] {
        let name = lang.t("Details-Hinterlueftung", "Nodi-Strati");
        q.app.study.lang = lang;
        q.idle();
        q.idle();
        for marker in [
            "KH-09-001",
            lang.t("Thermische Grenze", "Limite termico"),
            "18,80",
        ] {
            ensure!(
                q.labels.iter().any(|(s, _)| s.contains(marker)),
                "{marker} {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
        }
        q.save(dir, name)?;
    }
    q.width = 980;
    q.height = 720;
    q.idle();
    q.idle();
    ensure!(q.labels.iter().any(|(s, _)| s.contains("KH-09-001")));
    q.save(dir, "Nodi-Strati-compatto")?;
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_cladding() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Schichten"), (Lang::It, "Strati")] {
        let mut study = Study::open(Path::new(&source))?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Hinterlueftung.json")?,
        )?;
        study.lang = lang;
        study.selected = 0;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 168,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Rubriken"))?;
        for item in [
            lang.t("Erneuerbare Energien", "Fonti rinnovabili"),
            lang.t("Anforderungen", "Requisiti"),
            lang.t("Ansuchen", "Domanda"),
            lang.t("Hinterlüftung", "Strati ventilati"),
        ] {
            ensure!(
                q.labels.iter().any(|(s, p)| s == item
                    && p.x > 220.
                    && p.x < 1020.
                    && p.y > 240.
                    && p.y < 640.),
                "menu · {item} {:?}",
                q.labels
                    .iter()
                    .filter(|(s, _)| s == item)
                    .collect::<Vec<_>>()
            );
        }
        q.click_label(lang.t("Hinterlüftung", "Strati ventilati"))?;
        wait(&mut q, "AW01@1")?;
        q.save(dir, &format!("{name}-U"))?;
        ensure!(has(&q, "0,1945") && has(&q, "0,194"), "transmission");
        let tab = |q: &mut Rig, title: &str| -> Result<()> {
            q.idle();
            q.idle();
            let pos = q
                .labels
                .iter()
                .filter(|(s, p)| s == title && p.x > 220. && p.x < 1115.)
                .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
                .with_context(|| format!("tab {title}"))?
                .1;
            q.click(pos.x, pos.y);
            q.idle();
            q.idle();
            Ok(())
        };

        tab(&mut q, "AW01@1")?;
        wait(
            &mut q,
            lang.t("Außen nach innen", "Dall’esterno all’interno"),
        )?;
        q.save(dir, &format!("{name}-Wand"))?;
        ensure!(has(&q, "0,19446"), "unrounded U");
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Wand-kompakt"))?;
        q.width = 1440;
        q.height = 900;
        tab(&mut q, lang.t("Ergänzungen", "Integrazioni"))?;
        wait(&mut q, lang.t("Neue Außenschicht", "Nuovo strato esterno"))?;
        q.click_label(lang.t("Neue Außenschicht", "Nuovo strato esterno"))?;
        wait(&mut q, lang.t("Dicke in mm", "Spessore in mm"))?;
        q.save(dir, &format!("{name}-Formular"))?;
        q.click_label(lang.t("Außenschicht ergänzen", "Aggiungi strato esterno"))?;
        wait(
            &mut q,
            lang.t(
                "Name, Quelle und positive Zahlen angeben.",
                "Inserire nome, fonte e valori positivi.",
            ),
        )?;
        q.click_label(lang.t("Zurück ohne Ergänzung", "Indietro senza aggiungere"))?;
        wait(&mut q, lang.t("Neue Außenschicht", "Nuovo strato esterno"))?;
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_products() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Produktcheck"), (Lang::It, "VerificaProdotti")] {
        let mut study = Study::open(Path::new(&source))?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Nature-Produkte.json")?,
        )?;
        study.lang = lang;
        study.selected = 0;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 168,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Nature-Produkte", "Prodotti Nature"))?;
        wait(
            &mut q,
            lang.t(
                "Nature-Punkte über 100 Jahre",
                "Punteggio Nature su 100 anni",
            ),
        )?;
        q.save(dir, &format!("{name}-Punkte"))?;
        ensure!(
            has(&q, "268,00") && has(&q, "38,65"),
            "Nature credits {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        let tab = |q: &mut Rig, title: &str| -> Result<()> {
            q.idle();
            q.idle();
            let pos = q
                .labels
                .iter()
                .filter(|(s, p)| s == title && p.x > 220. && p.x < 1115.)
                .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
                .with_context(|| format!("tab {title}"))?
                .1;
            q.click(pos.x, pos.y);
            q.idle();
            q.idle();
            Ok(())
        };

        tab(&mut q, lang.t("Produkte", "Prodotti"))?;
        q.save(dir, &format!("{name}-List"))?;
        let target = q
            .labels
            .iter()
            .find(|(s, p)| s == "AW01@1" && p.x > 220. && p.x < 1115.)
            .context("AW01")?
            .1;
        q.click(target.x, target.y);
        wait(
            &mut q,
            lang.t(
                "Zertifizierung und Herkunft",
                "Certificazione e provenienza",
            ),
        )?;
        q.save(dir, &format!("{name}-Produkt"))?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Produkt-kompakt"))?;
        q.width = 1440;
        q.height = 900;
        q.idle();
        q.idle();
        q.click_label(lang.t("Regionale Herkunft ansetzen", "Richiedi bonus regionale"))?;
        wait(&mut q, lang.t("Verwerfen", "Annulla"))?;
        q.save(dir, &format!("{name}-Entwurf"))?;
        q.click_label(lang.t("Verwerfen", "Annulla"))?;
        wait(
            &mut q,
            lang.t("Radius um die Baustelle", "Raggio dal cantiere"),
        )?;
        q.click_label(lang.t("Zurück zur Liste", "Torna all’elenco"))?;
        tab(&mut q, lang.t("Belege", "Allegati"))?;
        wait(
            &mut q,
            lang.t(
                "Belege zum aktuellen Stand",
                "Allegati della revisione attuale",
            ),
        )?;
        ensure!(has(&q, "0 / 5"), "proofs");
        q.save(dir, &format!("{name}-Belege"))?;
        tab(&mut q, lang.t("Gebäude", "Edificio"))?;
        wait(
            &mut q,
            lang.t(
                "Umfang der Hülle · Nature 2.3",
                "Ambito dell’involucro · Nature 2.3",
            ),
        )?;
        q.save(dir, &format!("{name}-Gebaeude"))?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Gebaeude-kompakt"))?;
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_material_amounts() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Umwelt"), (Lang::It, "Ambiente")] {
        let mut study = Study::open(Path::new(&source))?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Umweltbilanz.json")?,
        )?;
        study.lang = lang;
        study.selected = 0;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 168,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Ökobilanz im Detail", "Bilancio ambientale"))?;
        wait(
            &mut q,
            lang.t("Treibhauspotenzial", "Potenziale di riscaldamento globale"),
        )?;
        q.save(dir, &format!("{name}-Bilanz"))?;
        ensure!(has(&q, "328,24") && has(&q, "10 / 10"), "GWP / balance");
        let tab = |q: &mut Rig, title: &str| -> Result<()> {
            q.idle();
            q.idle();
            let pos = q
                .labels
                .iter()
                .filter(|(s, p)| s == title && p.x > 220. && p.x < 1115.)
                .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
                .with_context(|| format!("tab {title}"))?
                .1;
            q.click(pos.x, pos.y);
            q.idle();
            q.idle();
            Ok(())
        };

        tab(&mut q, lang.t("Austausch", "Sostituzioni"))?;
        wait(
            &mut q,
            lang.t("Fenster und ihre Einzelteile", "Finestre e componenti"),
        )?;
        ensure!(has(&q, "1075,90"), "separate cycles");
        q.save(dir, &format!("{name}-Austausch"))?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Austausch-kompakt"))?;
        q.width = 1440;
        q.height = 900;
        tab(&mut q, lang.t("Flächen", "Superfici"))?;
        q.save(dir, &format!("{name}-Flaechen"))?;
        ensure!(has(&q, "336,5267"), "area");
        tab(&mut q, lang.t("Prüfung", "Verifica"))?;
        q.save(dir, &format!("{name}-Pruefung"))?;
        ensure!(has(&q, "K15"), "field");
        tab(&mut q, lang.t("Mengen", "Quantità"))?;
        q.save(dir, &format!("{name}-Mengen"))?;
        let target = q
            .labels
            .iter()
            .find(|(s, p)| s == "AW01@1" && p.x > 220. && p.x < 1115.)
            .context("AW01")?
            .1;
        q.click(target.x, target.y);
        wait(&mut q, lang.t("Schichtdicke", "Spessore"))?;
        q.save(dir, &format!("{name}-Material"))?;
        q.click_label(lang.t("Produktdaten bearbeiten", "Modifica dati prodotto"))?;
        wait(&mut q, lang.t("Produkt und Quelle", "Prodotto e fonte"))?;
        ensure!(has(&q, "AW01@1"), "matching product");
        q.save(dir, &format!("{name}-Eingaben"))?;
    }
    Ok(())
}

#[test]
fn klimahaus_plan_return() -> Result<()> {
    use crate::klimahaus::{
        cad,
        static137::{Settings, saved::Saved},
    };
    let mut study = Study::sample();
    study.project.uid = "DEMO-HUELLE-6".into();
    let mut cfg = Settings::for_case(&study.project, study.case());
    cfg.reference = Some(Saved {
        sha256: "a".repeat(64),
        template: "b".repeat(64),
        inputs: "c".repeat(64),
        scope: "d".repeat(64),
    });
    study.project.cases[0].kh_static = Some(cfg);
    let dir = std::env::temp_dir().join(format!("kh-{}", crate::store::unique()));
    let file = cad::working(&study, "KH-02-0", &dir, Lang::De)?;
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
    v["items"][2]["height"] = serde_json::json!(1.25);
    v["items"][2]["a"]["y"] = serde_json::json!(-0.25);
    v["items"][2]["sill"] = serde_json::json!(1.1);
    v["items"][4]["height"] = serde_json::json!(2.15);
    v["cad_ng"]["rooms"]["records"][0]["info"]["name"] = serde_json::json!("Studio");
    for key in ["a", "b"] {
        let x = v["items"][9][key].take();
        v["items"][9][key] = v["items"][10][key].take();
        v["items"][10][key] = x;
    }
    let edit = dir.join("Haus-am-Hof-EG.json");
    std::fs::write(&edit, serde_json::to_vec(&v)?)?;
    for l in [Lang::De, Lang::It] {
        let mut q = Rig::new(study.clone());
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label("Pläne")?;
        q.app.study.lang = l;
        q.idle();
        q.idle();
        let launch = |q: &mut Rig| -> Result<()> {
            q.app.stage_plan(edit.clone());
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == l.t("In Variante A übernehmen", "Applica alla variante A")) {
                    ensure!(q.labels.iter().any(|(s, _)| s == "F-20"),"Fenster");
                    ensure!(q.labels.iter().any(|(s, _)| s == l.t("Arbeitskopie", "Copia di lavoro")),"Vorschau");
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 30,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(32));
            }
            q.idle();
            Ok(())
        };
        let save = |q: &mut Rig, suffix: &str| -> Result<()> {
            if let Some(dir) = std::env::var_os("KIONOV_KH_TEST_DIR") {
                let dir = Path::new(&dir);
                std::fs::create_dir_all(dir)?;
                q.save(dir, &format!("Plan-Import-{l:?}{suffix}"))?;
            }
            Ok(())
        };
        save(&mut q, "-Start")?;
        launch(&mut q)?;
        save(&mut q, "")?;
        let initial = crate::store::fingerprint(&q.app.study);
        q.click_label(l.t("Zurück zum Grundriss", "Torna alla pianta"))?;
        q.idle();
        ensure!(
            initial == crate::store::fingerprint(&q.app.study),
            "Abbruch"
        );
        launch(&mut q)?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        save(&mut q, "-kompakt")?;
        q.width = 1440;
        q.height = 900;
        q.idle();
        q.idle();
        q.click_label(l.t("In Variante A übernehmen", "Applica alla variante A"))?;
        q.idle();
        q.idle();
        let c = q.app.study.case();
        ensure!(
            q.app.dirty
                && c.model.opening(20).unwrap().1.height == 1.25
                && c.kh_static.as_ref().unwrap().reference.is_none(),
            "Übernahme"
        );
        let target = dir.join(format!("Neu-{l:?}.kionovbp"));
        q.app.study.save(&target)?;
        let saved = Study::open(&target)?;
        ensure!(
            saved.case().model.opening(20).unwrap().1.height == 1.25,
            "Gespeichert"
        );
        ensure!(saved.case().model.opening(21).unwrap().0.from == 4, "Raum");
        ensure!(saved.case().model.zones[0].name.ends_with("Studio"), "Name");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_supplements() -> Result<()> {
    use crate::klimahaus::static137::{Settings, application as request};
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name, path) in [
        (
            Lang::De,
            "Zusatz",
            "Beispiel/KlimaHaus-Bestand-Ansuchen.json",
        ),
        (Lang::It, "Moduli", "Beispiel/KlimaHaus-Erneuerung.json"),
    ] {
        let mut study = Study::open(Path::new(&source))?;
        let mut forms = std::collections::BTreeMap::new();
        if let Some(dir) = std::env::var_os("KIONOV_KH_FORMS") {
            let pdf = |id: u32| Path::new(&dir).join(format!("{id}.pdf"));
            if name == "Zusatz" {
                forms.insert("A".into(), vec![pdf(1039)]);
                forms.insert("B".into(), vec![pdf(1299), pdf(1053)]);
            } else {
                forms.insert("A".into(), vec![pdf(1153)]);
                forms.insert("B".into(), vec![pdf(1349)]);
            }
        }
        if name == "Zusatz" {
            crate::klimahaus::static137::apply(
                &mut study,
                &std::fs::read("Beispiel/KlimaHaus-Bestand-Verfahren.json")?,
            )?;
        }
        request::apply(&mut study, Some(Path::new(path)), &forms)?;
        study.lang = lang;
        study.selected = 0;
        let before = Settings::for_case(&study.project, study.case()).application;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 168,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));
        q.click_label(lang.t("Ansuchen", "Domanda"))?;
        q.idle();
        q.idle();
        let report = lang.t("Zusatzblätter", "Altri moduli");
        q.click_label(report)?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-A"))?;
        ensure!(has(&q, lang.t("Éva Muster", "TEST-EN-137-A")), "first");
        q.click_label(lang.t("Prüfung", "Verifica"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-A-Check"))?;
        ensure!(has(&q, lang.t("Baujahr vor", "2026-11-15")), "check");
        q.click_label(lang.t("Formular und PDF", "Modulo e PDF"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-A-PDF"))?;
        if !forms.is_empty() {
            ensure!(has(&q, lang.t("B3-Entwurf", "Erneuerung-Entwurf")), "draft");
            q.click_label(lang.t(
                "PDF-Kopie in die Projektmappe aufnehmen",
                "Includi copia PDF nel dossier",
            ))?;
            q.idle();
            q.idle();
            ensure!(has(&q, lang.t("Übernehmen", "Applica")), "dirty");
            q.click_label(lang.t("Verwerfen", "Annulla"))?;
            q.idle();
            q.idle();
        }
        q.app.choose_case(1);
        wait(
            &mut q,
            lang.t("Zertifizierungskodex", "Codice di certificazione"),
        )?;
        q.click_label(report)?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-B"))?;
        ensure!(has(&q, lang.t("Hinterlegte Excel", "Testbeton")), "second");
        q.click_label(lang.t("Prüfung", "Verifica"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-B-Check"))?;
        ensure!(has(&q, lang.t("Altunterlagen", "10,000")), "second check");
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-B-kompakt"))?;
        ensure!(has(&q, lang.t("B4", "Nature")), "compact");
        ensure!(has(&q,lang.t("Projektmappe erstellen","Crea dossier")),"standalone forms");
        ensure!(before.sheets.len() == 1, "sources");
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_costs_and_residuals() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Kosten"), (Lang::It, "Costi")] {
        let mut study = Study::open(Path::new(&source))?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Kosten.json")?,
        )?;
        study.lang = lang;
        study.selected = 0;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 168,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Kosten im Detail", "Dettaglio costi"))?;
        wait(
            &mut q,
            lang.t("Barwert Eigentümer", "Valore attuale proprietario"),
        )?;
        q.save(dir, &format!("{name}-Bilanz"))?;
        ensure!(has(&q, "768,34") && has(&q, "853,18"), "global cost");
        let tab = |q: &mut Rig, title: &str| -> Result<()> {
            q.idle();
            q.idle();
            let pos = q
                .labels
                .iter()
                .filter(|(s, p)| s == title && p.x > 220. && p.x < 1115.)
                .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
                .with_context(|| format!("tab {title}"))?
                .1;
            q.click(pos.x, pos.y);
            q.idle();
            q.idle();
            Ok(())
        };
        tab(&mut q, lang.t("Ersatz", "Sostituzioni"))?;
        wait(
            &mut q,
            lang.t("Barwert im Ausgangsjahr", "Valore all’anno iniziale"),
        )?;
        q.save(dir, &format!("{name}-Ersatz"))?;
        q.width = 1280;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Ersatz-mittel"))?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Ersatz-kompakt"))?;
        q.width = 1440;
        q.height = 900;
        tab(&mut q, lang.t("Strom", "Elettricità"))?;
        q.save(dir, &format!("{name}-Strom"))?;
        ensure!(
            has(&q, lang.t("Kosten des Netzbezugs", "Costo del prelievo")),
            "grid"
        );
        tab(&mut q, lang.t("Varianten", "Varianti"))?;
        wait(
            &mut q,
            lang.t("Differenz Gesamtkosten", "Differenza costi globali"),
        )?;
        q.save(dir, &format!("{name}-Vergleich"))?;
        ensure!(has(&q, "127,06"), "difference");
        tab(&mut q, lang.t("Stände", "Storico"))?;
        q.save(dir, &format!("{name}-Historie"))?;
        q.click_label(lang.t(
            "Aktuellen Stand übernehmen · 45",
            "Salva i valori attuali · 45",
        ))?;
        wait(
            &mut q,
            lang.t(
                "Aktuellen Stand übernehmen · 46",
                "Salva i valori attuali · 46",
            ),
        )?;
        let target = dir.join(format!("{name}-Vergleich.kionovbp"));
        let field = format!("{}!K45", kh::economics::COST);
        let cfg = kh::Settings::for_case(&q.app.study.project, q.app.study.case());
        ensure!(
            cfg.fields[&field]
                .number()
                .is_some_and(|x| (x - 101768.3420443).abs() < 0.00001),
            "R45 → K45"
        );
        q.app.study.save(&target)?;
        let opened = Study::open(&target)?;
        ensure!(
            kh::Settings::for_case(&opened.project, opened.case()).fields[&field]
                == cfg.fields[&field],
            "reload"
        );
        tab(&mut q, lang.t("Prüfung", "Verifica"))?;
        q.save(dir, &format!("{name}-Pruefung"))?;
        tab(&mut q, lang.t("Investition", "Investimenti"))?;
        q.save(dir, &format!("{name}-Investition"))?;
        q.click_label("9 · Fassade / Facciata")?;
        wait(&mut q, lang.t("Lebensdauer", "Ciclo di vita"))?;
        q.save(dir, &format!("{name}-Eingaben"))?;
        ensure!(has(&q, lang.t("Wanddämmung", "Isolamento parete")), "item");
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_lighting_and_cogeneration() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Erzeuger"), (Lang::It, "Generazione")] {
        let mut study = Study::open(Path::new(&source))?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Kraft-Waerme.json")?,
        )?;
        study.lang = lang;
        study.selected = 0;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 168,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();

        let page = lang.t("Licht, KWK und Kälte", "Luce, cogenerazione e freddo");
        q.click_label(page)?;
        wait(&mut q, lang.t("Nutzungsprofil", "Profilo d’uso"))?;
        q.save(dir, &format!("{name}-Licht"))?;
        ensure!(has(&q, lang.t("Büro", "Ufficio")), "office");
        q.click_label(lang.t("KWK", "Cogenerazione"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-KWK"))?;
        ensure!(
            has(&q, lang.t("Thermische Leistung", "Potenza termica")),
            "CHP"
        );
        q.click_label(lang.t("Lastkurve", "Curva di carico"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Kurve"))?;
        q.click_label(lang.t("Vergleichsklima", "Clima di confronto"))?;
        q.idle();
        q.idle();
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Kurve-kompakt"))?;
        q.width = 1440;
        q.height = 900;
        q.app.choose_case(1);
        wait(
            &mut q,
            lang.t(
                "Die Lastkurve gehört zum BHKW für Heizung und Warmwasser.",
                "La curva riguarda il cogeneratore per riscaldamento e ACS.",
            ),
        )?;
        q.click_label(lang.t("Kälte", "Freddo"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Kaelte"))?;
        ensure!(has(&q, "32,00 %") && has(&q, "56,00 %"), "efficiency");
        q.click_label(lang.t("Monate", "Mesi"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Monate"))?;
        q.click_label(lang.t("Prüfung", "Verifica"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Pruefung"))?;
        q.click_label(lang.t("Kälte", "Freddo"))?;
        q.idle();
        q.click_label(lang.t("Bearbeiten", "Modifica"))?;
        q.idle();
        q.idle();
        wait(&mut q, lang.t("Kälteerzeugung", "Generazione frigorifera"))?;
        q.save(dir, &format!("{name}-Eingaben"))?;
        ensure!(
            has(
                &q,
                lang.t("Absorption mit KWK-Wärme", "Assorbimento da cogenerazione")
            ),
            "type"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_parking_and_reference() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Solaranlagen"), (Lang::It, "Impianti-solari")] {
        let mut study = kh::test_gable(Path::new(&source), 35.)?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Referenzenergie.json")?,
        )?;
        let mut other = study.clone();
        kh::apply(
            &mut other,
            &std::fs::read("Beispiel/KlimaHaus-Parkplatz.json")?,
        )?;
        for idx in 0..2 {
            let t = other.project.cases[idx].kh_static.as_ref().unwrap();
            study.project.cases[idx]
                .kh_static
                .as_mut()
                .unwrap()
                .solar
                .parking = t.solar.parking.clone();
            study.project.cases[idx]
                .kh_static
                .as_mut()
                .unwrap()
                .audit
                .legal
                .application = t.audit.legal.application.clone();
        }
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 84,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Solaranlagen", "Impianti solari"))?;
        wait(&mut q, "ProCasaClima 1.3.7 · J41")?;
        q.click_label(lang.t("Parkplatz", "Parcheggio"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Parkplatz"))?;
        ensure!(
            has(&q, "2030-01-01")
                && has(
                    &q,
                    lang.t("Auf dem Parkplatz installiert", "Installata sul parcheggio")
                ),
            "Parkplatz"
        );
        q.click_label(lang.t("Erneuerbare Energien", "Fonti rinnovabili"))?;
        wait(
            &mut q,
            lang.t(
                "Anhang III · Wärmedienste",
                "Allegato III · Servizi termici",
            ),
        )?;
        q.click_label(lang.t("Strom", "Elettricità"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Strom"))?;
        ensure!(
            has(&q, lang.t("Freiflächen-PV", "Fotovoltaico a terra")),
            "FV"
        );
        q.click_label(lang.t("Referenz", "Riferimento"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-D3"))?;
        ensure!(
            has(
                &q,
                lang.t("Nicht wirtschaftlich", "Mancata convenienza economica")
            ),
            "D"
        );
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-D3-kompakt"))?;
        q.app.choose_case(0);
        q.width = 1440;
        q.height = 900;
        wait(
            &mut q,
            lang.t("Anhang III · Wärmedienste", "Allegato III · Servizi termici"),
        )?;
        q.click_label(lang.t("Referenz", "Riferimento"))?;
        wait(
            &mut q,
            lang.t("Technisch unmöglich", "Impossibilità tecnica"),
        )?;
        q.click_label(lang.t("Strom", "Elettricità"))?;
        q.idle();
        q.idle();
        let pointer = pos2(610., 688.);
        q.feed(vec![Event::PointerMoved(pointer)], false);
        q.feed(
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -2000.),
                modifiers: Modifiers::NONE,
            }],
            false,
        );
        for _ in 0..15 {
            q.idle();
        }
        q.save(dir, &format!("{name}-Leistung"))?;
        q.click_label(lang.t(
            "Strom- und Referenzprüfung entfernen",
            "Rimuovi verifiche elettrica e di riferimento",
        ))?;
        wait(&mut q, lang.t("Übernehmen", "Applica"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        let a = &q.app.study.project.cases[0]
            .kh_static
            .as_ref()
            .unwrap()
            .audit
            .renewables;
        let b = &q.app.study.project.cases[1]
            .kh_static
            .as_ref()
            .unwrap()
            .audit
            .renewables;
        ensure!(
            a.confirmed && a.electrical.is_none() && b.confirmed && b.electrical.is_some(),
            "Übernahme"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_solar() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Solaranlagen"), (Lang::It, "Impianti-solari")] {
        let mut study = kh::test_gable(Path::new(&source), 35.)?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Solaranlagen.json")?,
        )?;
        if let Some(folder) = std::env::var_os("KIONOV_KH_PVGIS") {
            let file = Path::new(&folder).join("pvgis-test-we.json");
            kh::solar::pvgis::attach(&mut study, "B", &file)?;
        }
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 84,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Seiten"))?;

        q.click_label(lang.t("Solaranlagen", "Impianti solari"))?;
        wait(&mut q, "ProCasaClima 1.3.7 · J41")?;
        q.save(dir, &format!("{name}-Bilanz"))?;
        ensure!(
            has(&q, "5,719776")
                && has(&q, "0,219776")
                && has(&q, lang.t("Verfehlt", "Non conforme")),
            "B · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Monate", "Mesi"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Monate"))?;
        ensure!(has(&q, lang.t("Netzbezug", "Prelievo di rete")), "PV");
        q.click_label(lang.t("Grundfläche", "Superficie"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Projektion"))?;
        ensure!(has(&q, "95,3296"), "Projection");
        if std::env::var_os("KIONOV_KH_PVGIS").is_some() {
            q.click_label("PVGIS")?;
            q.idle();
            q.idle();
            q.save(dir, &format!("{name}-PVGIS"))?;
            ensure!(
                has(&q, "985,70") && has(&q, "821,13") && has(&q, "PVGIS-SARAH3"),
                "PVGIS · {:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            q.click_label(lang.t("Ertragsausnahme prüfen", "Verifica deroga per resa"))?;
            wait(&mut q, lang.t("Übernehmen", "Applica"))?;
            q.click_label(lang.t("Übernehmen", "Applica"))?;
            ensure!(
                q.app.study.project.cases[1]
                    .kh_static.as_ref().unwrap().audit.has("pvgis"),
                "PVGIS"
            );
        }
        q.click_label(lang.t("Dachbelegung", "Disposizione"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Dach"))?;
        q.click_label(lang.t("Mittelpunkt setzen", "Fissa centro"))?;
        wait(&mut q, lang.t("Übernehmen", "Applica"))?;
        q.app.choose_case(0);
        q.idle();
        q.idle();
        ensure!(
            !q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Übernehmen", "Applica")),
            "draft leaked"
        );
        q.click_label(lang.t("Bilanz", "Bilancio"))?;
        wait(&mut q, "ProCasaClima 1.3.7 · J41")?;
        q.save(dir, &format!("{name}-Oeffentlich"))?;
        ensure!(
            has(&q, "5,243128")
                && has(&q, "0,243128")
                && has(&q, lang.t("Verfehlt", "Non conforme")),
            "A · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Dachbelegung", "Disposizione"))?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.width = 1440;
        q.height = 900;
        q.app.choose_case(1);
        wait(&mut q, lang.t("Übernehmen", "Applica"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        let a = &q.app.study.project.cases[0]
            .kh_static
            .as_ref()
            .unwrap()
            .solar;
        let b = &q.app.study.project.cases[1]
            .kh_static
            .as_ref()
            .unwrap()
            .solar;
        ensure!(
            a.confirmed
                && a.arrays[0].center.is_none()
                && !b.confirmed
                && b.arrays[0].center.is_some(),
            "Placement revision"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the local unmodified template"]
fn klimahaus_137_renewables() -> Result<()> {
    use crate::klimahaus::static137::{self as kh, Settings};
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Erneuerbare"), (Lang::It, "Rinnovabili")] {
        let mut study = crate::study::Study::open(Path::new(&source))?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Erneuerbare.json")?,
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 84,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Seiten"))?;
        let title = lang.t("Erneuerbare Energien", "Fonti rinnovabili");
        q.click_label(title)?;
        wait(
            &mut q,
            lang.t(
                "Anhang III · Wärmedienste",
                "Allegato III · Servizi termici",
            ),
        )?;
        q.save(dir, &format!("{name}-Quoten"))?;
        ensure!(
            has(&q, "44,9990") && has(&q, "49,9998") && has(&q, lang.t("Verfehlt", "Non conforme")),
            "B · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        for (k, key) in [
            (lang.t("Energieflüsse", "Flussi"), "Energie"),
            (lang.t("Ansatz", "Metodo"), "Bericht"),
            (lang.t("Eingriff", "Intervento"), "Eingriff"),
            (lang.t("Beleg", "Prova"), "Nachweis"),
        ] {
            q.click_label(k)?;
            q.idle();
            q.idle();
            q.save(dir, &format!("{name}-{key}"))?;
        }
        q.click_label(lang.t(
            "Netzausnahme beantragen",
            "Richiedere la deroga per rete efficiente",
        ))?;
        wait(&mut q, lang.t("Übernehmen", "Applica"))?;
        q.app.choose_case(0);
        q.idle();
        q.idle();
        ensure!(
            !q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Übernehmen", "Applica")),
            "draft leaked"
        );
        q.click_label(lang.t("Quoten", "Quote"))?;
        wait(
            &mut q,
            lang.t(
                "Anhang III · Wärmedienste",
                "Allegato III · Servizi termici",
            ),
        )?;
        ensure!(has(&q, "73,0984") && has(&q, "54,3250"), "Model A");
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Quoten", "Quote"))?;
        if q.labels
            .iter()
            .any(|(s, _)| s == lang.t("Ansatz", "Metodo"))
        {
            q.click_label(lang.t("Ansatz", "Metodo"))?;
        }
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Hilfsstrom"))?;
        ensure!(has(&q, "299,18"), "Auxiliary");
        q.width = 1440;
        q.height = 900;
        q.app.choose_case(1);
        wait(&mut q, lang.t("Übernehmen", "Applica"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        let project = &q.app.study.project;
        let a = Settings::for_case(project, &project.cases[0]).audit;
        let b = Settings::for_case(project, &project.cases[1]).audit;
        ensure!(!a.has("fer_network") && b.has("fer_network"), "FER B");
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study and the public agency list"]
fn klimahaus_137_district() -> Result<()> {
    use crate::klimahaus::static137::{self as kh, Settings, district};
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let input = std::env::var("KIONOV_KH_NETWORK")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Fernwaerme"), (Lang::It, "Teleriscaldamento")] {
        let mut study = crate::study::Study::open(Path::new(&source))?;
        kh::apply(
            &mut study,
            &std::fs::read("Beispiel/KlimaHaus-Fernwaerme.json")?,
        )?;
        district::select(&mut study, "B", Path::new(&input), 5, 1, 20.)?;
        district::select(&mut study, "A", Path::new(&input), 72, 100, 12.)?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 84,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));

        q.click_label(lang.t("Anlagen", "Impianti"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Fernwärmenetze", "Reti di teleriscaldamento"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Netze"))?;
        let key = lang.t(
            "COD 1   ·   Fernheizwerk Reschen",
            "COD 1   ·   Teleriscaldamento Resia",
        );
        ensure!(
            has(&q, key),
            "UI · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(key)?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Anschluss"))?;
        ensure!(has(&q, "1,500") && has(&q, "0,12000"), "Energie");
        q.click_label(lang.t("Bilanz", "Bilancio"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Bilanz"))?;
        ensure!(has(&q, "284,79") && has(&q, "927,18"), "Bilanz B");
        q.click_label(lang.t("Quelle", "Fonte"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Liste"))?;
        ensure!(has(&q, "01.12.2026") && has(&q, "73"), "Quelle 1365");
        q.click_label(lang.t("Anschluss", "Allaccio"))?;
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Ja", "Sì"))?;
        q.idle();
        q.idle();
        let apply_visible = |q: &Rig| q.labels.iter().any(|(s, _)| s == lang.t("Übernehmen", "Applica"));
        ensure!(apply_visible(&q), "pending");
        q.app.choose_case(0);
        q.width = 1440;
        q.height = 900;
        q.idle();
        q.idle();
        ensure!(!apply_visible(&q), "pending reference");
        wait(&mut q, lang.t("Klimazone", "Zona climatica"))?;
        q.click_label(lang.t("Anschluss", "Allaccio"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Bozen"))?;
        ensure!(has(&q, "0,212") && has(&q, "0,06750"), "Bozen");
        q.app.choose_case(1);
        wait(&mut q, lang.t("Übernehmen", "Applica"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        q.idle();
        let p = &q.app.study.project;
        let a = Settings::for_case(p, &p.cases[0]).district.unwrap();
        let b = Settings::for_case(p, &p.cases[1]).district.unwrap();
        ensure!(
            a.connected.is_none() && b.connected == Some(true) && b.network.code == 1,
            "variant"
        );
        q.click_label(lang.t("Vergleich", "Confronto"))?;
        wait(&mut q, lang.t("Stundenjahr", "Anno orario"))?;
        q.idle();
        q.save(dir, &format!("{name}-Standort"))?;
        ensure!(has(&q, "Curon") && has(&q, "Bolzano"), "Klimastandort");
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_application() -> Result<()> {
    use crate::klimahaus::static137::{Settings, application as request, review};
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    let forms = std::env::var_os("KIONOV_KH_FORM")
        .map(|p| {
            std::collections::BTreeMap::from([
                ("A".into(), vec![p.clone().into()]),
                ("B".into(), vec![p.into()]),
            ])
        })
        .unwrap_or_default();
    for (lang, name) in [(Lang::De, "Ansuchen"), (Lang::It, "Domanda")] {
        let mut study = crate::study::Study::open(Path::new(&source))?;
        let p = &study.project;
        let before = review::scope(p, &p.cases[1], &Settings::for_case(p, &p.cases[1]));
        request::apply(
            &mut study,
            Some(Path::new("Beispiel/KlimaHaus-Ansuchen.json")),
            &forms,
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let wait = |q: &mut Rig, needle: &str| -> Result<()> {
            let start = std::time::Instant::now();
            loop {
                q.idle();
                if q.labels.iter().any(|(s, _)| s == needle) {
                    break;
                }
                ensure!(
                    start.elapsed().as_secs() < 84,
                    "{:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            q.idle();
            Ok(())
        };
        wait(&mut q, lang.t("Rechenklasse", "Classe di calcolo"))?;
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));
        q.click_label(name)?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Tarif"))?;
        ensure!(
            has(&q, "900,00") && has(&q, "N1"),
            "UI · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Bauvorhaben", "Intervento"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Objekt"))?;
        ensure!(has(&q, "39100") && has(&q, "Bolzano"), "project");
        q.click_label(lang.t("Rechnung", "Fattura"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Daten"))?;
        ensure!(has(&q, "Impresa di prova"), "company");
        q.click_label(lang.t("Formular", "Modulo"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-PDF"))?;
        ensure!(has(&q, "2026.11.2"), "form");
        q.click_label(lang.t("Unterlagen", "Allegati"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Belege"))?;
        ensure!(has(&q, "XLSX"), "documents");
        q.click_label(lang.t("Verfahren", "Procedura"))?;
        q.idle();
        q.idle();
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Ja", "Sì"))?;
        q.idle();
        q.idle();
        ensure!(has(&q, lang.t("Übernehmen", "Applica")), "pending");
        q.click_label(lang.t("Verwerfen", "Annulla"))?;
        q.width = 1440;
        q.height = 900;
        q.idle();
        q.idle();
        q.click_label(lang.t("Ja", "Sì"))?;
        q.idle();
        q.idle();
        q.app.choose_case(0);
        wait(
            &mut q,
            lang.t("Zertifizierungskodex", "Codice di certificazione"),
        )?;
        ensure!(
            !q.labels.iter().any(|(s, _)| s == lang.t("Übernehmen", "Applica")),
            "pending reference"
        );
        q.app.choose_case(1);
        wait(&mut q, lang.t("Übernehmen", "Applica"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        q.idle();
        let p = &q.app.study.project;
        let a = Settings::for_case(p, &p.cases[0]);
        let b = Settings::for_case(p, &p.cases[1]);
        ensure!(
            a.application.public_building == Some(false)
                && b.application.public_building == Some(true),
            "variant"
        );
        ensure!(
            before == review::scope(p, &p.cases[1], &b),
            "technical scope"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_stock() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Kennwerte"), (Lang::It, "Valori")] {
        let mut study = crate::study::Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(
            &mut study,
            include_bytes!("../../Beispiel/KlimaHaus-Kennwerte.json"),
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Rechenklasse", "Classe di calcolo"))
            {
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 80,
                "{:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));
        q.click_label(lang.t("Bauteilkennwerte", "Valori termici"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Positionen"))?;
        ensure!(
            has(&q, "C-01") && has(&q, "W-2") && has(&q, "W-3"),
            "UI · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Kennwerte", "Valori"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Material"))?;
        ensure!(has(&q, "0,1800") || has(&q, "0.1800"), "λ");
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Nachweis", "Prova"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Nachweis"))?;
        ensure!(
            has(
                &q,
                lang.t(
                    "Positionen und Angaben geprüft",
                    "Posizioni e dati verificati"
                )
            ),
            "proof"
        );
        let original = q.app.study.project.cases[0].parts.clone();
        let other = q.app.study.case().parts.clone();
        q.click_label(lang.t("Entfernen", "Rimuovi"))?;
        q.idle();
        q.idle();
        ensure!(q.app.study.case().parts == other, "changed prematurely");
        q.click_label(lang.t("Verwerfen", "Annulla"))?;
        q.idle();
        q.idle();
        q.width = 1340;
        q.height = 856;
        q.idle();
        q.idle();
        q.click_label(lang.t("Positionen", "Posizioni"))?;
        q.idle();
        q.idle();
        q.click_label("W-3")?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Entwurf"))?;
        ensure!(q.app.study.case().parts == other, "change before apply");
        q.app.choose_case(0);
        q.idle();
        q.idle();
        ensure!(!has(&q, lang.t("Übernehmen", "Applica")), "A is locked");
        q.app.choose_case(1);
        q.idle();
        q.idle();
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        q.idle();
        let active = q.app.study.case();
        ensure!(
            active.parts.assignments["W-3"] == "AW01@1"
                && active.parts.assignments["W-2"] == other.assignments["W-2"],
            "position"
        );
        ensure!(
            !active.kh_static.as_ref().unwrap().stock.items[0].confirmed,
            "must reconfirm"
        );
        ensure!(q.app.study.project.cases[0].parts == original, "reference");
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_dormers() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Dachgauben"), (Lang::It, "Abbaini")] {
        let mut study = crate::klimahaus::static137::test_gable(Path::new(&source), 35.)?;
        crate::klimahaus::static137::apply(
            &mut study,
            include_bytes!("../../Beispiel/KlimaHaus-Dachgauben.json"),
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Rechenklasse", "Classe di calcolo"))
            {
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 80,
                "{:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Dachgauben", "Abbaini"))?;
        q.idle();
        q.idle();
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));
        q.save(dir, &format!("{name}-Plan"))?;
        ensure!(
            has(&q, "DG-01") && (has(&q, "4,6145") || has(&q, "4.6145")),
            "UI · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Gaubenseiten", "Pareti"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Seiten"))?;
        ensure!(
            has(&q, "0,14000") || has(&q, "0.14000"),
            "U · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Verglasung", "Vetrate"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Fenster"))?;
        ensure!(
            has(&q, lang.t("Sonnenschutz vorhanden", "Schermatura presente")),
            "Glas"
        );
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Gesamtprüfung", "Verifica totale"))?;
        q.idle();
        q.idle();
        ensure!(has(&q, "DG-02"), "Alle");
        q.save(dir, &format!("{name}-Alle"))?;
        q.click_label(lang.t("Umriss", "Contorno"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Entfernen", "Rimuovi"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Entwurf"))?;
        ensure!(
            q.app
                .study
                .case()
                .kh_static
                .as_ref()
                .unwrap()
                .dormers
                .items
                .len()
                == 2,
            "changed prematurely"
        );
        q.click_label(lang.t("Verwerfen", "Annulla"))?;
        q.idle();
        q.idle();
        q.width = 1280;
        q.height = 880;
        q.idle();
        q.idle();
        q.click_label(lang.t("Neuer Umriss", "Nuovo contorno"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        q.idle();
        let cfg = &q.app.study.case().kh_static.as_ref().unwrap().dormers;
        ensure!(
            cfg.items.len() == 2 && !cfg.items[0].confirmed && !cfg.all_confirmed,
            "unconfirmed"
        );
        ensure!(
            q.app.study.project.cases[0]
                .kh_static
                .as_ref()
                .unwrap()
                .dormers
                .all_confirmed,
            "other variant"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_stairwell() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Treppenraum"), (Lang::It, "Vanoscala")] {
        let mut study = Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(
            &mut study,
            include_bytes!("../../Beispiel/KlimaHaus-Treppenraum.json"),
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Rechenklasse", "Classe di calcolo"))
            {
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 80,
                "{:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Nebenräume", "Locali adiacenti"))?;
        q.idle();
        q.click_label(lang.t("Treppenraum", "Vano scala"))?;
        q.idle();
        q.idle();
        let has = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));
        q.save(dir, &format!("{name}-Plan"))?;
        ensure!(
            has(&q, "TR-01") && (has(&q, "14,400") || has(&q, "14.400")),
            "UI · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Voraussetzungen", "Condizioni"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Typ"))?;
        ensure!(
            has(&q, lang.t("Unten ohne Trenntür", "Nessuna porta in basso")),
            "Typ · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Fläche", "Superficie"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Entfernen", "Rimuovi"))?;
        q.idle();
        q.idle();
        ensure!(
            q.app.study.case().kh_static.as_ref().unwrap().shafts.len() == 1,
            "premature change"
        );
        q.click_label(lang.t("Verwerfen", "Annulla"))?;
        q.idle();
        q.idle();
        q.width = 1280;
        q.height = 880;
        q.idle();
        q.idle();
        q.click_label(lang.t("Modellkontur", "Contorno modello"))?;
        q.idle();
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Entwurf"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        q.idle();
        let cfg = q.app.study.case().kh_static.as_ref().unwrap();
        ensure!(
            !cfg.surfaces_confirmed && cfg.shafts.len() == 1 && !cfg.shafts[0].confirmed,
            "draft"
        );
        ensure!(
            (crate::klimahaus::area(&cfg.shafts[0].points) - 1.12 * 4.08).abs() < 1e-7,
            "full flight"
        );
        ensure!(
            q.app.study.project.cases[0]
                .kh_static
                .as_ref()
                .unwrap()
                .surfaces_confirmed,
            "variant"
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic annual test study"]
fn klimahaus_137_neighbours() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::env::var("KIONOV_KH_TEST_DIR")?;
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    for (lang, name) in [(Lang::De, "Nebenraum"), (Lang::It, "Adiacente")] {
        let mut study = Study::open(Path::new(&source))?;
        crate::klimahaus::static137::apply(
            &mut study,
            include_bytes!("../../Beispiel/KlimaHaus-Nebenraeume.json"),
        )?;
        study.lang = lang;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.idle();
        q.nav(Page::Climate)?;
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if q.labels
                .iter()
                .any(|(s, _)| s == lang.t("Rechenklasse", "Classe di calcolo"))
            {
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 80,
                "{:?}",
                q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        q.click_label(lang.t("Nebenräume", "Locali adiacenti"))?;
        q.idle();
        q.idle();
        let has = |q: &Rig, v: &str| q.labels.iter().any(|(s, _)| s.contains(v));
        q.save(dir, &format!("{name}-Plan"))?;
        ensure!(
            has(&q, "A.7"),
            "UI · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.click_label(lang.t("Aus Modell übernehmen", "Ripristina da modello"))?;
        q.idle();
        q.idle();
        ensure!(has(&q, lang.t("Entwurf", "Bozza")), "preview");
        ensure!(
            q.app
                .study
                .case()
                .kh_static
                .as_ref()
                .unwrap()
                .adjacent
                .len()
                == 2,
            "premature change"
        );
        q.click_label(lang.t("Verwerfen", "Annulla"))?;
        q.idle();
        q.idle();
        ensure!(has(&q, "A.7"), "reset");
        q.width = 980;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-kompakt"))?;
        q.click_label(lang.t("Wärmeverlust", "Dispersione"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Verlust"))?;
        ensure!(
            has(&q, "D-09-12") && has(&q, "T-15"),
            "T-diff · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        q.width = 1280;
        q.height = 880;
        q.idle();
        q.idle();
        q.click_label(lang.t("Raumzuordnung", "Locali"))?;
        q.idle();
        q.idle();
        q.click_label(lang.t("Aus Modell übernehmen", "Ripristina da modello"))?;
        q.idle();
        q.idle();
        q.save(dir, &format!("{name}-Entwurf"))?;
        q.click_label(lang.t("Übernehmen", "Applica"))?;
        q.idle();
        let input = q.app.study.case().kh_static.as_ref().unwrap();
        ensure!(
            !input.surfaces_confirmed && input.adjacent.len() == 1,
            "draft"
        );
        ensure!(
            q.app.study.project.cases[0]
                .kh_static
                .as_ref()
                .unwrap()
                .surfaces_confirmed,
            "variant"
        );
    }
    Ok(())
}

#[test]
#[ignore = "Local 1.3.7 template and an independently calculated, linked workbook"]
fn klimahaus_137_cell_results() -> Result<()> {
    let source = std::env::var("KIONOV_KH_PIN")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 0;
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Rechenklasse", 150)?;
    q.click_label("Excel-Abgleich")?;
    kh_wait_for(&mut q, "Statische Blätter", 150)?;
    q.save(&out, "Kennwerte")?;
    q.click_label("Statische Blätter")?;
    kh_wait_for(&mut q, "71 Blätter", 10)?;
    q.save(&out, "Statik")?;
    q.click_label("Hilfszellen")?;
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s.ends_with(" Hilfsblätter")),
        "auxiliary references"
    );
    q.save(&out, "Bezug")?;
    q.app.study.lang = Lang::It;
    for (width, height) in [(1280, 720), (940, 720)] {
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        let compact = width == 940 && q.labels.iter().any(|(s, _)| s == "Statica");
        q.click_label(if compact { "Statica" } else { "Fogli statici" })?;
        kh_wait_for(&mut q, "71 fogli", 10)?;
        q.save(&out, &format!("Celle-{width}"))?;
        q.click_label(if compact { "Ausiliari" } else { "Celle ausiliarie" })?;
        q.idle();
        q.save(&out, &format!("Riferimenti-{width}"))?;
    }
    q.click_label("Indicatori")?;
    q.idle();
    ensure!(q.labels.iter().any(|(s, _)| s == "Voce"), "indicator table");
    Ok(())
}

#[test]
#[ignore = "uses a synthetic study with exterior dimensions"]
fn klimahaus_submission_pages() -> Result<()> {
    // The small layout moves the properties to a separate view. Assert the
    // selected sheet in the actual work area at every width.
    fn selected(q: &mut Rig, id: &str) -> Result<()> {
        q.idle();
        q.idle();
        let start = format!("{id}   ·   ");
        ensure!(
            q.labels.iter().any(|(s, _)| s.starts_with(&start)),
            "Blattauswahl · {id} · {} · {:?}",
            q.width,
            q.labels.iter().filter(|(s,_)| s.starts_with("KH-")).take(4).collect::<Vec<_>>()
        );
        Ok(())
    }
    let source = std::env::var_os("KIONOV_KH_PIN").context("Haus am Hof · Außenmaße")?;
    for (lang, w, h) in [
        (Lang::De, 1440, 900),
        (Lang::It, 1280, 720),
        (Lang::De, 940, 720),
        (Lang::It, 720, 640),
        (Lang::De, 720, 640),
    ] {
        let mut q = Rig::new(Study::open(Path::new(&source))?);
        q.width = w;
        q.height = h;
        q.app.study.lang = lang;
        q.app.study.selected = 1;
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label(lang.t("Pläne", "Tavole"))?;
        q.click_label(lang.t("Einreichplan", "Tavola"))?;
        selected(&mut q, "KH-00-01")?;
        q.idle();
        let save = |q: &mut Rig, tag: &str| -> Result<()> {
            if let Some(dir) = std::env::var_os("KIONOV_KH_TEST_DIR") {
                std::fs::create_dir_all(&dir)?;
                q.save(Path::new(&dir), &format!("{tag}-{lang:?}-{w}"))?;
            }
            Ok(())
        };
        save(&mut q, "Plan")?;
        ensure!(
            q.labels.iter().any(|(t, p)| t.starts_with("1/1   ·") && p.y < h as f32 - 34.),
            "Planfenster · {w} × {h}"
        );
        for s in ["KH-00-01", "1 : 250", lang.t("Einreichplan", "Tavola")] {
            ensure!(q.labels.iter().any(|(t, _)| t.contains(s)), "{w} · {s}");
        }
        // Click the second storey's volume, then follow the return action.
        let xy = q
            .labels
            .iter()
            .filter(|(t, p)| t == lang.t("Bruttovolumen", "Volume lordo") && p.x < w as f32 * 0.68)
            .map(|(_, p)| *p)
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .context("Planfeld Volumen")?;
        q.click(xy.x, xy.y);
        selected(&mut q, "KH-03-V1")?;
        q.idle();
        save(&mut q, "Sprung")?;
        if w >= 940 {
            q.click_label(lang.t("Zum Einreichplan", "Torna alla tavola"))?;
        } else {
            q.key(Key::Escape, false);
        }
        selected(&mut q, "KH-00-01")?;
        q.idle();
        let xy = q
            .labels
            .iter()
            .find(|(t, _)| t.starts_with(lang.t("Schnitt A", "Sezione A")))
            .context("Schnitt A")?
            .1;
        q.click(xy.x, xy.y);
        selected(&mut q, "KH-04-A")?;
        q.idle();
        save(&mut q, "Schnitt")?;
        q.key(Key::Escape, false);
        selected(&mut q, "KH-00-01")?;
        q.idle();
        ensure!(
            q.labels.iter().any(|(t, _)| t.starts_with("KH-00-01")),
            "Rückweg zum Einreichplan · {w}"
        );
    }
    Ok(())
}

#[test]
fn expertise_navigation()->Result<()>{
 for lang in [Lang::De,Lang::It]{
 let mut q=Rig::new(Study::sample());
 q.app.study.lang=lang;
 q.width=1440;q.height=900;
 q.idle();q.nav(Page::Materials)?;
 q.click_label(lang.t("Gutachten","Perizia"))?;
 q.idle();ensure!(q.app.subtab==4);
 let n=q.app.study.dossiers[0].assembly.layers.len();
 q.click_label(lang.t("+ Bahn","+ Membrana"))?;
 q.idle();ensure!(q.app.study.dossiers[0].assembly.layers.len()==n+1);
 q.click_label(lang.t("Gutachtentext","Testo perizia"))?;
 q.idle();
 if let Some(dir)=std::env::var_os("KIONOV_EXPERT_TEST_DIR"){std::fs::create_dir_all(&dir)?;q.save(Path::new(&dir),&format!("Editor-{lang:?}"))?;}
 q.idle();ensure!(q.labels.iter().any(|(s,_)|s.contains("Valutazione")),"{:?} {:?}",lang,q.labels.iter().map(|x|&x.0).collect::<Vec<_>>());
 }
 Ok(())
}

#[test]
fn glaser_navigation() -> Result<()> {
    for (lang, width, component) in [(Lang::De, 1440, false), (Lang::It, 1280, true), (Lang::De, 940, true)] {
        let mut q = Rig::new(Study::sample());
        q.app.study.lang = lang;
        q.app.study.project.component = component;
        q.width = 1440;
        q.height = 760;
        q.idle();
        q.nav(Page::Hygro)?;
        q.width = width;
        q.idle();
        q.click_label(lang.t("Glaserdiagramm", "Diagramma di Glaser"))?;
        q.idle();
        ensure!(q.app.in_glaser());
        ensure!(q.labels.iter().any(|(t,_)| t.contains(lang.t("Sättigungsdruck","Saturazione"))));
        if let Some(dir) = std::env::var_os("KIONOV_GLASER_TEST_DIR") {
            std::fs::create_dir_all(&dir)?;
            q.save(Path::new(&dir), &format!("Glaser-{lang:?}-{width}"))?;
        }
        let prefix = lang.t("Dicke", "Spessore");
        let target = q.labels.iter().find(|(t,_)| t.starts_with(prefix) && t.ends_with("mm"))
            .context("Schichtdicke / Spessore")?.0.clone();
        q.click_label(&target)?;
        q.idle();
        ensure!(q.labels.iter().any(|(t,_)|t == "mm"));
        q.click_label(lang.t("Bauteilschnitt", "Sezione"))?;
        ensure!(!q.app.in_glaser());
    }
    Ok(())
}

#[test]
#[ignore = "uses the registered example R-A and its official transfer"]
fn klimahaus_return_cells() -> Result<()> {
    let source = std::env::var("KIONOV_KH_PIN")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    let export = std::env::var("KIONOV_KH_HEAT_R_EXPORT_A")?;
    let import = std::env::var("KIONOV_KH_HEAT_R_RETURNED_A")?;
    let digest = || -> Result<Vec<_>> {
        [&source, &export, &import]
            .iter()
            .map(|p| Ok(crate::store::hash(&std::fs::read(p)?)))
            .collect()
    };
    let before = digest()?;
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    ensure!(
        study.project.sample && study.project.uid == "DEMO-HUELLE-6",
        "test study"
    );
    study.lang = Lang::De;
    study.selected = 0;
    let mut q = Rig::new(study);
    q.app.path = Some(source.clone().into());
    q.width = 1440;
    q.height = 1120;
    load_returned_project(
        &mut q,
        Path::new(&export),
        Path::new(&import),
        &out,
        "Dateien",
    )?;
    let project = serde_json::to_value(&q.app.study.project)?;
    fn check(q: &mut Rig, marker: &str) -> Result<()> {
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(s, _)| s.starts_with(marker)),
            "{marker} · {:?}",
            q.labels.iter().map(|(s, _)| s).take(43).collect::<Vec<_>>()
        );
        Ok(())
    }
    check(&mut q, "Die Jahreswerte für Heizwärme")?;
    q.save(&out, "Uebertragung")?;
    q.click_label("Projektfelder")?;
    check(&mut q, "1 bereits in der XLSX")?;
    q.click_label("Prüfkopie vorbereiten")?;
    for (lang, marker, name) in [
        (Lang::De, "120 Leerfelder ergänzen", "Pruefkopie"),
        (Lang::It, "Compilare 120 campi vuoti", "Copia"),
    ] {
        q.app.study.lang = lang;
        for (width, height) in [(1440,900),(1280,720),(720,680),(660,540)] {
            q.width = width;
            q.height = height;
            check(&mut q, marker)?;
            if height >= 680 {
                ensure!(q.labels.iter().any(|(s,_)|s.starts_with("14 × #N/A")),"14 ground inputs");
            }
            #[cfg(windows)]
            {
                let button = lang.t("Prüfkopie in Excel erstellen","Crea copia di verifica in Excel");
                ensure!(q.labels.iter().any(|(s, at)|s.trim()==button && at.y+20.0 < height as f32 - 40.0),
                    "Excel · {width} × {height}");
            }
            q.save(&out, &format!("{name}-{width}"))?;
        }
    }
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 1120;
    q.idle();
    q.idle();
    q.click_label("Ergänzungsplan speichern · CSV und JSON")?;
    check(&mut q, "Ordner mit Ergänzungsplan öffnen")?;
    q.save(&out, "Ergaenzungsplan")?;
    q.click_label("Blatt oder Zelle suchen")?;
    q.feed(vec![Event::Text("!E85".into())], false);
    check(&mut q, "Elektr Ener - Ausil elettrici!E85")?;
    q.save(&out, "Kopie-E85")?;
    q.click_label("Zurück zum Rückimport")?;
    check(&mut q, "1 bereits in der XLSX")?;
    q.click_label("Prüfkopie vorbereiten")?;
    check(&mut q, "Elektr Ener - Ausil elettrici!E85")?;
    #[cfg(windows)]
    if std::env::var("KIONOV_KH_COPY_UI_EXCEL").is_ok_and(|v|v=="R-A") {
        ensure!(Path::new(&import).file_name().is_some_and(|s|s=="Probe-R-A.xlsm"),"scratch copy required");
        q.click_label("Prüfkopie in Excel erstellen")?;
        let limit=std::time::Instant::now()+std::time::Duration::from_secs(540);
        loop {
            q.idle();
            if q.labels.iter().any(|(s,_)|s.starts_with("Excel hat eine eigene Kopie")) {break}
            ensure!(std::time::Instant::now()<limit && q.labels.iter().any(|(s,_)|s.starts_with("Prüfkopie wird abgeglichen")),
                "Prüfkopie · {:?}",q.labels.iter().take(32).map(|(s,_)|s).collect::<Vec<_>>());
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        check(&mut q,"Eingaben   135 → 0")?;
        check(&mut q, "VBA-Datei")?;
        q.save(&out,"Pruefkopie-Ergebnis")?;
        for (width, height) in [(1440,900),(1280,720),(720,680),(660,540)] {
            q.width = width;
            q.height = height;
            check(&mut q, "Eingaben   135 → 0")?;
            q.save(&out, &format!("Pruefkopie-Ergebnis-{width}"))?;
        }
        q.width = 1440;
        q.height = 1120;
        q.click_label("Weitere Prüfkopie vergleichen")?;
        check(&mut q, "120 Leerfelder ergänzen")?;
        check(&mut q, "Elektr Ener - Ausil elettrici!E85")?;
    }
    q.key(Key::Escape, false);
    check(&mut q, "1 bereits in der XLSX")?;
    for (lang, start, after, unmapped, name) in [
        (Lang::De, "1 bereits in der XLSX", "118 erst im Import", "16 ohne XLSX-Zuordnung", "Eingaben"),
        (Lang::It, "1 già nel file XLSX", "118 solo dopo l’importazione", "16 senza associazione XLSX", "Dati"),
    ] {
        q.app.study.lang = lang;
        for (width, height) in [(1440, 900), (1280, 720), (720, 680)] {
            q.width = width;
            q.height = height;
            check(&mut q, start)?;
            ensure!(q.labels.iter().any(|(s, _)| s.contains(after) && s.contains(unmapped)),
                "transfer totals · {width}");
            q.save(&out, &format!("{name}-{width}"))?;
        }
    }
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 1120;
    q.idle();
    q.idle();
    q.click_label("Blatt, Zelle oder Abweichung suchen")?;
    q.feed(vec![Event::Text("bereits in der XLSX".into())], false);
    q.idle();
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("!J40") && s.contains("!C19"))
            && !q.labels.iter().any(|(s, _)| s.contains("!P6") || s.contains("!D22")),
        "XLSX difference filter · {:?}",
        q.labels.iter().map(|(s, _)| s).take(48).collect::<Vec<_>>()
    );
    q.save(&out, "Exportfeld")?;
    q.click_label("Rechenwerte")?;
    q.idle();
    q.idle();
    q.save(&out, "Kostenvergleich")?;
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.contains("123.909,86") && s.contains("15.641,52")),
        "Kostenvergleich {:?}",
        q.labels.iter().map(|(s, _)| s).take(69).collect::<Vec<_>>()
    );
    q.click_label("Zellen")?;
    check(&mut q, "464 Abweichungen")?;
    q.save(&out, "Import")?;
    for (stage, count) in [
        ("Ergänzt", 17),
        ("Typen", 2),
        ("E85", 0),
        ("Kontrolle", 0),
        ("Original", 0),
        ("Importdatei", 0),
        ("Import", 464),
    ] {
        q.click_label(stage)?;
        check(&mut q, &format!("{count} Abweichungen"))?;
        if stage == "Ergänzt" {
            check(&mut q, "D8    ")?;
            q.save(&out, "Probe")?;
        } else if stage == "Typen" {
            check(&mut q, "1!P6")?;
            q.save(&out, "Typen")?;
        } else if stage == "E85" {
            check(&mut q, "Hilfsenergie E85")?;
            q.save(&out, "E85")?;
        }
    }
    q.app.study.lang = Lang::It;
    for width in [1280, 940, 720] {
        q.width = width;
        q.height = 720;
        q.idle();
        q.idle();
        q.click_label("Integrato")?;
        check(&mut q, "17 differenze")?;
        q.save(&out, &format!("Prova-{width}"))?;
        q.click_label("Tipi")?;
        check(&mut q, "2 differenze")?;
        q.click_label("E85")?;
        check(&mut q, "0 differenze")?;
        q.save(&out, &format!("E85-{width}"))?;
        q.click_label("Controllo")?;
        check(&mut q, "0 differenze")?;
        q.save(&out, &format!("Controllo-{width}"))?;
    }
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.idle();
    q.click_label("Rechenwerte")?;
    check(&mut q, "Projektfelder")?;
    q.click_label("Zellen")?;
    check(&mut q, "0 Abweichungen")?;
    q.key(Key::Escape, false);
    q.idle();
    ensure!(!q.labels.iter().any(|(s, _)| s == "Importdatei"), "cancel");
    ensure!(
        serde_json::to_value(&q.app.study.project)? == project && digest()? == before,
        "read-only"
    );
    Ok(())
}

#[test]
#[ignore = "Local official Wohnen A reference with a Windows PowerShell 5.1 transfer"]
fn klimahaus_137_decimal_comparison() -> Result<()> {
    let source = std::env::var("KIONOV_KH_PIN")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 0;
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Rechenklasse", 240)?;
    q.click_label("Excel-Abgleich")?;
    kh_wait_for(&mut q, "Statische Blätter", 240)?;
    q.click_label("Zellabweichungen")?;
    kh_wait_for(&mut q, "C48", 15)?;
    ensure!(
        q.labels.iter().any(|(s, _)| s == "Rundung im Exporttext")
            && q.labels.iter().any(|(s, _)| s.contains("2 abweichende Exporttexte")
                && !s.contains("0 Abweichungen")),
        "Exporttexte und Rundung"
    );
    q.save(&out, "Exporttexte")?;
    for (width, height, lang, name) in [
        (1440, 900, Lang::De, "Zahlen"),
        (1280, 720, Lang::It, "Numeri"),
        (940, 720, Lang::De, "Zahlen"),
        (720, 720, Lang::It, "Numeri"),
    ] {
        q.app.study.lang = lang;
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        q.click_label(name)?;
        kh_wait_for(&mut q, "PowerShell 5.1", 15)?;
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s == lang.t("0 Abweichungen", "0 differenze")),
            "Rundungsprobe"
        );
        q.save(&out, &format!("{name}-{width}"))?;
        let label = lang.t("Formeln", "Formule");
        q.click_label(label)?;
        kh_wait_for(&mut q, lang.t("Formelpositionen", "Posizioni con formula"), 15)?;
        q.save(&out, &format!("{label}-{width}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "requires the local residential design project, without Excel attachments"]
fn klimahaus_137_local_annual() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_DESIGN")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    ensure!(
        study
            .project
            .cases
            .iter()
            .all(|c| c.kh_static.as_ref().is_some_and(|s| s.reference.is_none())),
        "local variants"
    );
    study.lang = Lang::De;
    study.selected = 0;
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Rechenklasse", 240)?;
    q.click_label("Vergleich")?;
    kh_wait_for(&mut q, "Stunden − Statik", 240)?;
    for (width, height, lang, name) in [
        (1440, 900, Lang::De, "Jahr"),
        (1280, 720, Lang::It, "Anno"),
        (940, 720, Lang::De, "Jahr"),
        (720, 720, Lang::It, "Anno"),
    ] {
        q.app.study.lang = lang;
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        let has = |value: &str| q.labels.iter().any(|(s, _)| s == value);
        ensure!(
            has(lang.t("Δ Jahr", "Δ annuo")) && !has("Excel"),
            "Basis · {width}"
        );
        ensure!(
            has("-2305,88") && has("+2090,13"),
            "Δ · {width} · {:?}",
            q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
        );
        if width == 1440 {
            ensure!(has("+2007,28") && has("+82,84"), "Saison");
            ensure!(
                q.labels.iter().any(|(s, _)| s.contains("abzüglich Statik"))
                    && !q.labels.iter().any(|(s, _)| s.contains("abzüglich Excel")),
                "Jahresvergleich mit richtiger Basis"
            );
        }
        q.save(&out, &format!("{name}-{width}"))?;
    }
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.idle();
    q.click_label("B · Heizwärme")?;
    ensure!(q.app.study.selected == 1, "Vergleich B");
    Ok(())
}

#[test]
#[ignore = "uses the local two-storey residential design"]
fn klimahaus_137_review_status() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_DESIGN")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, value: &str| q.labels.iter().any(|(s, _)| s == value);
    let list = |q: &Rig| q.labels.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    for (width, height, lang, stem) in [
        (720, 720, Lang::It, "Anno"),
        (940, 720, Lang::De, "Jahr"),
        (1440, 900, Lang::De, "Jahr"),
    ] {
        q.app.study.lang = lang;
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        ensure!(
            has(
                &q,
                lang.t(
                    "0 verfehlt   ·   48 offen",
                    "0 non conformi   ·   48 aperte"
                )
            ),
            "Status {width} {:?}",
            list(&q)
        );
        q.save(&out, &format!("{stem}-{width}"))?;
    }
    q.click_label("Prüfpunkte")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Handlungsbedarf · 48") && has(&q, "Offen"),
        "Liste {:?}",
        list(&q)
    );
    q.save(&out, "Pruefpunkte")?;
    q.click_label("Handlungsbedarf · 48")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Wert fehlt · 22")
            && has(&q, "Beleg fehlt · 8")
            && has(&q, "Zu prüfen · 2")
            && has(&q, "Ausnahme prüfen · 16"),
        "Filter {:?}",
        list(&q)
    );
    q.save(&out, "Auswahl")?;
    q.click_label("Beleg fehlt · 8")?;
    q.idle();
    q.idle();
    q.click_label("Prüfpunkt, Wert oder Abschnitt")?;
    q.feed(vec![Event::Text("Blower".into())], false);
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Messbericht Luftdichtheit") && !has(&q, "Feuchteschutz je betroffenem Aufbau"),
        "Beleg {:?}",
        list(&q)
    );
    q.save(&out, "Beleg")?;
    q.click_label("Messbericht Luftdichtheit")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Messbericht Luftdichtheit") && has(&q, "Zurück zur Liste"),
        "Details {:?}",
        list(&q)
    );
    q.save(&out, "Eintrag")?;
    q.click_label("Messungen öffnen")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Drucktest hinzufügen"), "Messungen {:?}", list(&q));
    q.save(&out, "Messung")?;
    q.click_label("Zurück zum Prüfpunkt")?;
    q.click_label("Zurück zur Liste")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Beleg fehlt · 8") && has(&q, "Blower"), "Rückweg");
    q.click_label("Zurücksetzen")?;
    q.idle();
    q.idle();
    for (name, action, field, stem) in [
        ("WP-H · Prüf- und Leistungsdaten", "Gerätedaten bearbeiten", "Gerätebezeichnung", "WP-H"),
        ("Leitungsinfrastruktur und Radstellplätze", "Mobilität öffnen", "Geltung der Anforderungen", "Mobilitaet"),
    ] {
        q.click_label(name)?;
        q.click_label(action)?;
        q.idle();
        q.idle();
        ensure!(has(&q, field), "{name} · {field} {:?}", list(&q));
        q.save(&out, stem)?;
        q.click_label("Zurück zum Prüfpunkt")?;
        q.click_label("Zurück zur Liste")?;
    }
    q.app.study.lang = Lang::It;
    for width in [1280, 720] {
        q.width = width;
        q.height = 720;
        q.idle();
        q.idle();
        ensure!(
            has(&q, "Allegato mancante · 8") && !has(&q, "Blower"),
            "Italiano {width} {:?}",
            list(&q)
        );
        q.save(&out, &format!("Documenti-{width}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "uses the local two-storey residential design"]
fn klimahaus_137_review_drafts() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_DESIGN")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let original = study
        .project
        .cases
        .iter()
        .map(|c| c.kh_static.clone())
        .collect::<Vec<_>>();
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, value: &str| q.labels.iter().any(|(s, _)| s.trim() == value);
    let list = |q: &Rig| q.labels.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    let select = |q: &mut Rig, key: &str| -> Result<()> {
        q.click_label("Prüfpunkte")?;
        q.click_label("Prüfpunkt, Wert oder Abschnitt")?;
        q.feed(vec![Event::Text("Stichtag".into())], false);
        q.idle();
        q.click_label("Stichtag und Übergangsrecht")?;
        q.click_label("Antragsdatum")?;
        q.click_label("JJJJ-MM-TT")?;
        q.feed(vec![Event::Text(key.into())], false);
        q.idle();
        q.idle();
        Ok(())
    };
    select(&mut q, "2026-12-10")?;
    ensure!(has(&q, "Zum Entwurf"), "Änderung {:?}", list(&q));
    q.click_label("Zurück zum Prüfpunkt")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Eingaben weiterbearbeiten"), "Rückweg");
    q.click_label("Ergebnis")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Prüfpunkte")
            && !has(&q, "Berechnungen exportieren")
            && !has(&q, "Projektmappe mit Belegen"),
        "offene Anforderungen {:?}", list(&q)
    );
    q.save(&out, "Entwurf-B")?;
    q.height = 1260;
    q.click_label("ProCasaClima und XLSX")?;
    kh_wait_for(&mut q, "Entwurf öffnen · Anforderungen", 60)?;
    #[cfg(windows)]
    q.app.test_137_target(out.join("Testpfad.xlsm"));
    q.idle();
    q.idle();
    ensure!(
        !has(&q, "Antrag zuordnen")
            && !has(&q, "Endstand zuordnen")
            && !has(&q, "Abgleichen und in Excel exportieren")
            && !has(&q, "In leeres Projekt eintragen"),
        "Übergabe trotz Entwurf {:?}", list(&q)
    );
    #[cfg(windows)]
    ensure!(has(&q, "Mit geöffneter Mappe vergleichen"), "Vergleich bleibt verfügbar");
    q.save(&out, "Uebergabe-B")?;
    q.click_label("Excel-Abgleich")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "XLSM abgleichen")
            && !has(&q, "Excel-Kopie berechnen")
            && has(&q, "Entwurf öffnen · Anforderungen"),
        "nur Abgleich {:?}", list(&q)
    );
    q.width = 720;
    q.height = 720;
    q.idle();
    q.idle();
    q.save(&out, "Abgleich-720")?;
    q.click_label("Entwurf öffnen · Anforderungen")?;
    q.width = 1440;
    q.height = 1160;
    q.idle();
    q.idle();
    ensure!(has(&q, "2026-12-10"), "Rückweg in den Entwurf {:?}", list(&q));
    q.click_label("Ergebnis")?;
    q.app.study.selected = 0;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    ensure!(
        !has(&q, "Zum Entwurf")
            && !has(&q, "Berechnungen exportieren")
            && q.app.study.case().kh_static == original[0],
        "Eigentümer A"
    );
    q.click_label("ProCasaClima und XLSX")?;
    kh_wait_for(&mut q, "Antrag zuordnen", 60)?;
    ensure!(
        has(&q, "Endstand zuordnen") && !has(&q, "Entwurf öffnen · Anforderungen"),
        "Entwurf in B blockiert die Übergabe von A {:?}", list(&q)
    );
    q.click_label("Ergebnis")?;
    q.height = 900;
    q.idle();
    q.idle();
    select(&mut q, "2026-05-")?;
    ensure!(has(&q, "Zum Entwurf"), "ungültige Eingabe");
    q.click_label("Ergebnis")?;
    q.app.study.selected = 1;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    q.click_label("Zum Entwurf")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "2026-12-10")
            && !has(&q, "2026-05-")
            && q.app.study.case().kh_static == original[1],
        "B erhalten {:?}",
        list(&q)
    );
    q.save(&out, "Datum-B")?;
    kh_scroll(&mut q, 610., 638., -2100.);
    q.click_label("Übernehmen und prüfen")?;
    q.idle();
    q.idle();
    ensure!(
        q.app
            .study
            .case()
            .kh_static
            .as_ref()
            .is_some_and(|s| s.audit.legal.application == "2026-12-10"),
        "Datum B übernehmen"
    );
    kh_wait_for(&mut q, "Prüfumfang", 240)?;
    q.click_label("Ergebnis")?;
    q.app.study.selected = 0;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    q.click_label("Zum Entwurf")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "2026-05-")
            && !has(&q, "2026-12-10")
            && q.app.study.case().kh_static == original[0],
        "A unverändert"
    );
    q.click_label("Ergebnis")?;
    q.app.study.project.cases[0]
        .kh_static
        .as_mut()
        .unwrap()
        .notes
        .push_str(" Projektänderung");
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    q.click_label("Zum Entwurf")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Anforderungen geändert") && !has(&q, "Übernehmen und prüfen"),
        "Änderung schützen {:?}",
        list(&q)
    );
    q.save(&out, "Konflikt-A")?;
    q.click_label("Entwurf verwerfen und aktuellen Stand laden")?;
    q.click_label("Ergebnis")?;
    q.idle();
    q.idle();
    ensure!(
        q.app.study.case().kh_static.as_ref().is_some_and(
            |v| v.notes.ends_with("Projektänderung") && v.audit.legal.application.is_empty()
        ),
        "aktueller Stand"
    );
    ensure!(!has(&q, "Zum Entwurf"), "noch offen");
    Ok(())
}

#[test]
#[ignore = "uses the local two-storey residential design"]
fn klimahaus_137_model_amounts() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_DESIGN")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, value: &str| q.labels.iter().any(|(s, _)| s == value);
    let list = |q: &Rig| q.labels.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    q.click_label("Jahresbilanz")?;
    q.click_label("Kosten ansetzen")?;
    kh_wait_for(&mut q, "Preise und Annahmen", 90)?;
    q.click_label("Preise und Annahmen")?;
    q.click_label("Investition")?;
    kh_wait_for(&mut q, "Menge verknüpfen", 90)?;
    q.save(&out, "Position")?;
    q.click_label("7 · Wandaufbau")?;
    q.click_label("9 · Wanddämmung")?;
    kh_wait_for(&mut q, "Menge verknüpfen", 90)?;
    for (width, height, lang, stem) in [
        (720, 720, Lang::It, "Parete"),
        (940, 720, Lang::De, "Wand"),
        (1440, 900, Lang::De, "Wand"),
    ] {
        q.app.study.lang = lang;
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        kh_wait_for(&mut q, lang.t("Menge verknüpfen", "Collega quantità"), 90)?;
        ensure!(
            q.labels.iter().any(|(s, _)| s.contains("248,767")),
            "Menge {width} {:?}",
            list(&q)
        );
        q.save(&out, &format!("{stem}-{width}"))?;
    }
    let link = |q: &Rig| {
        q.app
            .study
            .case()
            .kh_static
            .as_ref()
            .unwrap()
            .model_amounts
            .contains(&9)
    };
    q.click_label("Menge verknüpfen")?;
    q.idle();
    q.idle();
    ensure!(
        !link(&q) && has(&q, "Verknüpfung lösen"),
        "Entwurf {:?}",
        list(&q)
    );
    q.save(&out, "Entwurf")?;
    let apply = |q: &mut Rig, wanted: bool| -> Result<()> {
        q.click_label("Übernehmen")?;
        let started = std::time::Instant::now();
        while link(q) != wanted {
            q.idle();
            ensure!(
                started.elapsed().as_secs() < 45,
                "Übernahme {wanted} {:?}",
                list(q)
            );
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        Ok(())
    };
    apply(&mut q, true)?;
    kh_wait_for(&mut q, "Verknüpfung lösen", 90)?;
    let address = "Investition-Investimento!G9";
    ensure!(
        link(&q)
            && !q
                .app
                .study
                .case()
                .kh_static
                .as_ref()
                .unwrap()
                .fields
                .contains_key(address),
        "Verknüpfung"
    );
    kh_wait_for(
        &mut q,
        "Verknüpft · Außenwand ohne Öffnungen · 248,767 m²",
        90,
    )?;
    q.save(&out, "Verknuepft")?;
    q.click_label("Verknüpfung lösen")?;
    q.idle();
    q.idle();
    apply(&mut q, false)?;
    kh_wait_for(&mut q, "Menge verknüpfen", 90)?;
    let saved = q.app.study.case().kh_static.as_ref().unwrap();
    ensure!(
        !link(&q)
            && saved
                .fields
                .get(address)
                .and_then(|v| v.number())
                .is_some_and(|v| (v - 248.767228).abs() < 1e-8),
        "Lösen {:?}",
        saved.fields.get(address)
    );
    q.save(&out, "Geloest")?;
    Ok(())
}

#[test]
#[ignore = "uses the local two-storey residential design"]
fn klimahaus_137_bridge_balance() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_A11")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, value: &str| q.labels.iter().any(|(s, _)| s == value);
    let list = |q: &Rig| q.labels.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    for (width, height, lang, stem) in [
        (720, 720, Lang::It, "Calcolo"),
        (940, 720, Lang::De, "Bilanz"),
        (1440, 900, Lang::De, "Bilanz"),
    ] {
        q.app.study.lang = lang;
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        ensure!(
            has(&q, "A.11 · 266,604 W/K"),
            "Kennwert {width} {:?}",
            list(&q)
        );
        q.save(&out, &format!("{stem}-{width}"))?;
    }
    q.click_label("A.11 · 266,604 W/K")?;
    q.idle();
    q.idle();
    for (width, height, lang, stem) in [
        (720, 720, Lang::It, "Nodi"),
        (940, 720, Lang::De, "Zeilen"),
        (1440, 900, Lang::De, "Zeilen"),
    ] {
        q.app.study.lang = lang;
        q.width = width;
        q.height = height;
        q.idle();
        q.idle();
        ensure!(
            has(
                &q,
                lang.t("Wärmebrückenbilanz", "Bilancio dei ponti termici")
            ) && has(&q, "254,950 W/K")
                && has(&q, "38,900 W/K")
                && has(&q, "293,850 W/K")
                && has(&q, "266,604 W/K")
                && has(&q, "11,654 W/K")
                && q.labels.iter().any(|(s, _)| s.contains("HWB-Qh!J15"))
                && q.labels.iter().any(|(s, _)| s.contains("WB-PT!G47")),
            "Zeilen {width} {:?}",
            list(&q)
        );
        q.save(&out, &format!("{stem}-{width}"))?;
    }
    kh_scroll(&mut q, 611., 670., -2100.);
    q.save(&out, "Erdreich")?;
    q.click_label("L14 / K14 · 12")?;
    q.idle();
    q.idle();
    q.save(&out, "Positionen")?;
    ensure!(
        has(&q, "Alle · 12")
            && has(&q, "calc boden-terr(det) · Zeile 14 · 12")
            && q.labels.iter().any(|(s, _)| s.starts_with("J-0045")),
        "Sockel {:?}",
        list(&q)
    );
    q.click_label("Zur Wärmebrückenbilanz")?;
    q.idle();
    q.idle();
    q.save(&out, "Rueckkehr")?;
    ensure!(has(&q, "L14 / K14 · 12"), "Rückkehr zur Zeile {:?}", list(&q));
    q.click_label("Ergebnis")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Prüfpunkte") && has(&q, "A.11 · 266,604 W/K"),
        "Jahr {:?}",
        list(&q)
    );
    q.click_label("A.11 · 266,604 W/K")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Wärmebrückenbilanz"), "Neuer Einstieg {:?}", list(&q));
    Ok(())
}

#[test]
#[ignore = "renders the synthetic R / F2 detail sheets in German and Italian"]
fn klimahaus_137_plan_heights() -> Result<()> {
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let mut study = crate::klimahaus::static137::HouseExample::CasaClimaRA11.detached(None)?;
    study.lang = Lang::De;
    study.selected = 1;
    let before = study.project.cases[1].kh_static.clone();
    let mut q = Rig::new(study);
    q.width = 1440;
    q.height = 960;
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    q.click_label("Details")?;
    q.idle();
    q.idle();
    let select = |q: &mut Rig, code: &str| -> Result<()> {
        let label = q
            .labels
            .iter()
            .find(|(t, _)| t.starts_with(code) && t.contains('·'))
            .with_context(|| {
                format!(
                    "{code} · {:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                )
            })?
            .0
            .clone();
        q.click_label(&label)?;
        q.idle();
        q.idle();
        Ok(())
    };
    select(&mut q, "KH-09-001")?;
    select(&mut q, "KH-09-009")?;
    let has = |q: &Rig, value: &str| q.labels.iter().any(|(s, _)| s.contains(value));
    q.save(&dir, "Freie-Ecke")?;
    ensure!(
        has(&q, "6,080 – 9,007 m") && has(&q, "2,927 m") && has(&q, "5,677 m"),
        "{:?}",
        q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
    );
    q.click_label("Mit Innenwand · J-0020")?;
    q.idle();
    q.idle();
    q.save(&dir, "Mit-Innenwand")?;
    ensure!(has(&q, "KH-09-015") && has(&q, "3,330 – 6,080 m") && has(&q, "2,750 m"));
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    q.save(&dir, "Tramezzo")?;
    q.click_label("Senza tramezzo · J-0012")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "KH-09-009") && has(&q, "2,927 m") && has(&q, "Con tramezzo · J-0020"));
    q.width = 720;
    q.height = 720;
    q.idle();
    q.idle();
    q.save(&dir, "Angolo-720")?;
    ensure!(
        has(&q, "KH-09-009")
            && has(&q, "J-0012   Z 6,080 - 9,007 m   /   L 2,927 m")
            && has(&q, "MODELLO 5,677 m   /   VEDI J-0020")
            && q.app.study.project.cases[1].kh_static == before,
        "{:?}",
        q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
#[ignore = "uses the synthetic R / F2 example at municipal elevation"]
fn klimahaus_137_slope_sections() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_A11")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let inputs = |study: &Study| {
        study
            .project
            .cases
            .iter()
            .map(|case| case.kh_static.clone())
            .collect::<Vec<_>>()
    };
    let before = inputs(&study);
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    q.click_label("A.11 · 277,679 W/K")?;
    q.click_label("Alle 2D-Schnitte vorprüfen · 122")?;
    kh_wait_for(&mut q, "Alle · 122", 540)?;
    q.click_label("Abzug A.11")?;
    kh_wait_for(&mut q, "Unter Grenze · 52", 10)?;
    q.click_label("Alle · 122")?;
    q.save(&out, "Schnitte")?;
    let labels = |q: &Rig| {
        q.labels
            .iter()
            .map(|(s, _)| s.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    ensure!(labels(&q).contains("Offen · 0"), "{}", labels(&q));
    let hint = "J-… · KH-… · F-…";
    let mut previous = hint;
    for (id, name, first, second) in [
        ("J-0038", "Traufe", "Linie 0,0°", "Schnitt 35,0°"),
        ("J-0035", "Ortgang", "Linie 35,0°", "Schnitt 0,0°"),
        ("J-0020", "Innenwand", "Ecke mit Innenwand", "J-0012"),
        ("J-0012", "Ecke", "Ecke ohne Innenwand", "J-0020"),
    ] {
        q.idle();
        q.idle();
        let at = q
            .labels
            .iter()
            .find(|(s, _)| s == previous || s == hint)
            .with_context(|| labels(&q))?
            .1;
        q.click(at.x, at.y);
        q.key(Key::A, true);
        q.feed(vec![Event::Text(id.into())], false);
        q.idle();
        q.idle();
        let item = q
            .labels
            .iter()
            .find(|(s, _)| s.starts_with(&format!("{id} · ")))
            .with_context(|| labels(&q))?
            .0
            .clone();
        q.click_label(&item)?;
        kh_wait_for(&mut q, "Zur 2D-Übersicht", 40)?;
        q.save(&out, name)?;
        let mut contents = labels(&q);
        if !contents.contains(first) || !contents.contains(second) {
            kh_scroll(&mut q, 950., 610., -185.);
            contents = labels(&q);
        }
        ensure!(
            contents.contains(first) && contents.contains(second),
            "{id} · {contents}"
        );
        q.app.study.lang = Lang::It;
        q.width = 720;
        q.height = 720;
        q.idle();
        q.idle();
        q.save(&out, &format!("{name}-720"))?;
        q.app.study.lang = Lang::De;
        q.width = 1440;
        q.height = 900;
        q.idle();
        q.idle();
        q.click_label("Zur 2D-Übersicht")?;
        kh_wait_for(&mut q, "Alle · 122", 10)?;
        previous = id;
    }
    ensure!(inputs(&q.app.study) == before, "Geänderte Eingaben");
    Ok(())
}

#[test]
#[ignore = "uses the local two-storey A.11 design and its 2D sections"]
fn klimahaus_137_all_sections() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_A11")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let before = study
        .project
        .cases
        .iter()
        .map(|c| c.kh_static.clone())
        .collect::<Vec<_>>();
    let mut q = Rig::new(study);
    q.app.path = Some(source.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, value: &str| q.labels.iter().any(|(s, _)| s == value);
    let list = |q: &Rig| q.labels.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    let start = "Alle 2D-Schnitte vorprüfen · 120";
    q.click_label("A.11 · 266,604 W/K")?;
    q.idle();
    q.idle();
    ensure!(has(&q, start), "Einstieg {:?}", list(&q));
    q.click_label(start)?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Vorprüfung abbrechen"), "Abbruch {:?}", list(&q));
    q.save(&out, "Lauf")?;
    q.click_label("Vorprüfung abbrechen")?;
    q.idle();
    q.idle();
    ensure!(has(&q, start), "zweiter Start {:?}", list(&q));
    q.click_label(start)?;
    kh_wait_for(&mut q, "Unter Grenze · 20", 540)?;
    q.save(&out, "Vorpruefung-1440")?;
    ensure!(
        has(&q, "10,80 / 17,00")
            && has(&q, "14,16 / 17,00")
            && has(&q, "Alle · 120")
            && has(&q, "2D-Vorprüfung · 120 Positionen · 47 Schnitte"),
        "Grenzen {:?}",
        list(&q)
    );
    let ids = |q: &Rig| {
        q.labels
            .iter()
            .filter(|(s, p)| {
                s.strip_prefix("J-")
                    .and_then(|id| id.as_bytes().first())
                    .is_some_and(u8::is_ascii_digit)
                    && p.y > 0.
                    && p.y < q.height as f32
            })
            .map(|(s, _)| s.clone())
            .collect::<Vec<_>>()
    };
    let items = ids(&q);
    ensure!(
        items.len() >= 3 && items[0].starts_with("J-0120") && items[1].starts_with("J-0045"),
        "Reihenfolge {items:?}"
    );
    q.click_label("Abzug A.11")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Unter Grenze · 20"), "A.11 {:?}", list(&q));
    q.click_label("Oberfläche")?;
    q.click_label("Alle · 120")?;
    q.idle();
    q.idle();
    q.click_label("Unter Grenze · 20")?;
    q.idle();
    q.idle();
    q.click_label(&items[1])?;
    kh_wait_for(&mut q, "Zur 2D-Übersicht", 40)?;
    q.save(&out, "Sockel")?;
    ensure!(
        has(&q, "14,157 °C") && has(&q, "2D-Vorprüfung · unter Grenzwert"),
        "Karte {:?}",
        list(&q)
    );
    ensure!(!has(&q, "Einbau bearbeiten"), "Nur Sockel");
    q.click_label("Sockel bearbeiten")?;
    kh_wait_for(&mut q, "Zurück zum 2D-Schnitt", 10)?;
    ensure!(
        has(&q, "BP01@2")
            && has(&q, "W-01 / BP   /   R2")
            && has(&q, "Sockelhöhe und Randdämmung")
            && ids(&q).iter().any(|id| id.starts_with("J-0045")),
        "Anker Wand {:?}",
        list(&q)
    );
    q.save(&out, "Wand-1440")?;
    q.click_label("Zurück zum 2D-Schnitt")?;
    kh_wait_for(&mut q, "Zur 2D-Übersicht", 10)?;
    ensure!(has(&q, "14,157 °C"), "Wand wiedergefunden {:?}", list(&q));
    q.click_label("Zur 2D-Übersicht")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Unter Grenze · 20"), "Rückkehr {:?}", list(&q));
    q.click_label(&items[0])?;
    kh_wait_for(&mut q, "Sockel bearbeiten", 40)?;
    ensure!(
        has(&q, "Einbau bearbeiten") && has(&q, "10,796 °C"),
        "Schwelle {:?}",
        list(&q)
    );
    q.save(&out, "Schwelle-1440")?;
    q.click_label("Einbau bearbeiten")?;
    kh_wait_for(&mut q, "Zurück zum 2D-Schnitt", 10)?;
    ensure!(
        has(&q, "Einbauschnitt für die 2D-Prüfung")
            && ids(&q).iter().any(|id| id.starts_with("J-0120")),
        "Profil {:?}",
        list(&q)
    );
    q.save(&out, "Einbau-1440")?;
    q.click_label("Zurück zum 2D-Schnitt")?;
    kh_wait_for(&mut q, "Zur 2D-Übersicht", 10)?;
    q.width = 720;
    q.height = 720;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    ensure!(has(&q, "W-03 / T-13   /   R3"), "Sigle {:?}", list(&q));
    q.save(&out, "Soglia-720")?;
    q.click_label("Modifica zoccolo")?;
    kh_wait_for(&mut q, "Torna alla sezione 2D", 10)?;
    ensure!(
        has(&q, "BP01@2")
            && has(&q, "Quota e isolamento dello zoccolo")
            && ids(&q).iter().any(|id| id.starts_with("J-0120")),
        "Platea {:?}",
        list(&q)
    );
    q.save(&out, "Platea-720")?;
    q.click_label("Torna alla sezione 2D")?;
    kh_wait_for(&mut q, "Torna al riepilogo 2D", 10)?;
    q.click_label("Torna al riepilogo 2D")?;
    kh_wait_for(&mut q, "Sotto il limite · 20", 20)?;
    q.app.study.lang = Lang::De;
    q.idle();
    q.idle();
    q.width = 720;
    q.height = 720;
    q.idle();
    q.idle();
    q.save(&out, "Liste-720")?;
    ensure!(has(&q, "Unter Grenze · 20"), "Kompakt {:?}", list(&q));
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.idle();
    q.click_label("Zurück zu den Anschlüssen")?;
    q.idle();
    q.idle();
    q.click_label("Ergebnis")?;
    q.app.study.selected = 0;
    q.app.study.lang = Lang::It;
    kh_wait_for(&mut q, "A.11 · 268,171 W/K", 240)?;
    q.click_label("A.11 · 268,171 W/K")?;
    q.idle();
    q.idle();
    ensure!(
        !has(&q, "Unter Grenze · 20") && !has(&q, "Sotto il limite · 20"),
        "Variante"
    );
    q.click_label("Verifica tutte le sezioni 2D · 120")?;
    kh_wait_for(&mut q, "Sotto il limite · 58", 540)?;
    q.width = 940;
    q.height = 720;
    q.idle();
    q.idle();
    q.save(&out, "Verifica-940")?;
    ensure!(has(&q, "10,43 / 17,00"), "Eingang A {:?}", list(&q));
    q.width = 720;
    q.idle();
    q.idle();
    q.save(&out, "Verifica-720")?;
    ensure!(has(&q, "Sotto il limite · 58"), "Italiano {:?}", list(&q));
    ensure!(
        q.app
            .study
            .project
            .cases
            .iter()
            .zip(&before)
            .all(|(c, old)| &c.kh_static == old),
        "Prüfung darf Nachweise und Bilanz nicht verändern"
    );
    Ok(())
}

#[test]
#[ignore = "uses the synthetic N3H study with exterior measurements"]
fn klimahaus_137_timber_sheets() -> Result<()> {
    use crate::klimahaus::{
        derive_with,
        static137::review::timber::{self, Kind},
    };
    let source = std::env::var("KIONOV_KH_LOCAL_TIMBER")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let study = Study::open(Path::new(&source))?;
    let get = |ix: usize| -> Result<_> {
        let c = &study.project.cases[ix];
        let cfg = c.kh_static.as_ref().context("KlimaHaus")?;
        ensure!(timber::active(cfg));
        Ok(timber::levels(&derive_with(&study.project, c, cfg)?))
    };
    let a = get(0)?;
    let b = get(1)?;
    let cfg = study.project.cases[1].kh_static.as_ref().context("B")?;
    ensure!(a.len() == 2 && b.len() == 2);
    ensure!(b.iter().all(|v| v.current(&cfg.audit) == Some(Kind::Above)));
    ensure!(
        a.iter().all(|v| v.current(&cfg.audit).is_none()),
        "Keine Übernahme von B"
    );
    let mut renamed = study.project.clone();
    renamed.name = "Titolo".into();
    let renamed = timber::levels(&derive_with(&renamed, &renamed.cases[1], cfg)?);
    ensure!(
        renamed
            .iter()
            .all(|v| v.current(&cfg.audit) == Some(Kind::Above))
    );
    let mut moved = derive_with(&study.project, &study.project.cases[1], cfg)?;
    moved
        .exterior
        .as_mut()
        .context("Außenmaße")?
        .bands
        .get_mut(&1)
        .context("Band")?
        .base_m += 0.1;
    let levels = timber::levels(&moved);
    ensure!(levels[0].current(&cfg.audit) == Some(Kind::Above));
    ensure!(levels[1].current(&cfg.audit).is_none());
    let mut changed = derive_with(&study.project, &study.project.cases[1], cfg)?;
    changed
        .shapes
        .iter_mut()
        .find(|q| q.floor == 0 && q.layer == "KH-WALL")
        .context("Wall")?
        .points[0]
        .x += 0.1;
    let shifted = timber::levels(&changed);
    ensure!(
        shifted[0].current(&cfg.audit).is_none()
            && shifted[1].current(&cfg.audit) == Some(Kind::Above)
    );
    for (lang, w, h) in [
        (Lang::De, 1440, 900),
        (Lang::It, 940, 720),
        (Lang::De, 720, 640),
    ] {
        let mut q = Rig::new(Study::open(Path::new(&source))?);
        q.width = w;
        q.height = h;
        q.app.study.lang = lang;
        q.app.study.selected = 1;
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label(lang.t("Pläne", "Tavole"))?;
        q.click_label(lang.t("Einreichplan", "Tavola"))?;
        let select = |q: &mut Rig, wanted: &str| -> Result<()> {
            q.idle();
            q.idle();
            let at = q
                .labels
                .iter()
                .find(|(t, _)| t.starts_with("KH-00-") && t.contains("   ·   "))
                .context("Blatt")?
                .1;
            q.click(at.x, at.y);
            q.idle();
            q.idle();
            let at = q
                .labels
                .iter()
                .find(|(t, _)| t.starts_with(wanted))
                .with_context(|| {
                    format!(
                        "Auswahl {w} {wanted} {:?}",
                        q.labels
                            .iter()
                            .filter(|(t, _)| t.starts_with("KH-"))
                            .collect::<Vec<_>>()
                    )
                })?
                .1;
            q.click(at.x, at.y);
            q.idle();
            q.idle();
            ensure!(
                q.labels
                    .iter()
                    .any(|(t, _)| {
                        t.starts_with(wanted)
                            && if wanted == "KH-00-04" {
                                t.contains("AW01") && t.contains("1 : 5")
                            } else {
                                t.contains("1 : 100")
                            }
                    }),
                "Maßstab {w} {wanted}"
            );
            Ok(())
        };
        select(&mut q, "KH-00-02")?;
        q.save(&out, &format!("Holzbau-{lang:?}-{w}"))?;
        let px = q
            .labels
            .iter()
            .find(|(t, _)| {
                t.starts_with(lang.t("Geschoss 0   /   Grundriss", "Piano 0   /   Pianta"))
            })
            .context("Feld · Grundriss")?
            .1;
        q.click(px.x, px.y);
        q.idle();
        ensure!(
            q.labels.iter().any(|(t, _)| t.starts_with("KH-02-0   ·")),
            "Grundriss {w}"
        );
        q.key(Key::Escape, false);
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(t, _)| t.starts_with("KH-00-02   ·")),
            "Rückweg {w}"
        );
        let mut section = None;
        for id in ["KH-00-03", "KH-00-04", "KH-00-05"] {
            select(&mut q, id)?;
            if let Some((_, at)) = q
                .labels
                .iter()
                .find(|(t, _)| t.starts_with(lang.t("Schnitt A", "Sezione A")))
            {
                section = Some(*at);
                break;
            }
        }
        let px = section.context("Feld · Schnitt")?;
        q.save(&out, &format!("Fassaden-{lang:?}-{w}"))?;
        q.click(px.x, px.y);
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(t, _)| t.starts_with("KH-04-A   ·")),
            "Schnitt {w}"
        );
        q.key(Key::Escape, false);
        q.idle();
        q.idle();
        select(&mut q, "KH-00-04")?;
        if w >= 1280 {
            ensure!(
                q.labels.iter().any(|(t, _)| t.contains("AW01@1")),
                "Bauteileigenschaften {w}"
            );
        }
        q.save(&out, &format!("Schichten-{lang:?}-{w}"))?;
        let at = q
            .labels
            .iter()
            .find(|(t, _)| t.contains("AW01 · v1"))
            .context("Schichttitel")?
            .1;
        q.click(at.x, at.y);
        q.idle();
        q.idle();
        ensure!(
            q.labels.iter().any(|(t, _)| t.contains(
                lang.t("Doppelklick für das ganze Blatt", "Doppio clic per la tavola intera")
            )),
            "Bauteil vergrößern {w}"
        );
        q.save(&out, &format!("Schichtdetail-{lang:?}-{w}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "uses the local two-storey timber design"]
fn klimahaus_137_timber_levels() -> Result<()> {
    use crate::klimahaus::static137::review::timber::Kind;
    let source = std::env::var("KIONOV_KH_LOCAL_TIMBER")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&source))?;
    study.lang = Lang::De;
    study.selected = 1;
    let before = study
        .project
        .cases
        .iter()
        .map(|c| c.kh_static.clone())
        .collect::<Vec<_>>();
    let mut q = Rig::new(study);
    q.app.path = Some(out.join("Holzbau-Arbeitsstand.kionovbp"));
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, value: &str| q.labels.iter().any(|(s, _)| s.trim() == value);
    let list = |q: &Rig| q.labels.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    q.click_label("Prüfpunkte")?;
    q.click_label("Prüfpunkt, Wert oder Abschnitt")?;
    q.feed(vec![Event::Text("oberirdische Geschosse".into())], false);
    q.idle();
    q.click_label("Holzbau · Bezugsfläche und oberirdische Geschosse")?;
    q.click_label("Geschosse zuordnen")?;
    q.idle();
    q.idle();
    q.save(&out, "Geschosse-1440")?;
    ensure!(
        has(&q, "190,66 m²") && !has(&q, "Modellfläche als Bezugsfläche einsetzen"),
        "Bezug {:?}",
        list(&q)
    );
    let first = |q: &mut Rig, key: &str| -> Result<()> {
        let at = q
            .labels
            .iter()
            .filter(|(s, _)| s == key)
            .map(|(_, p)| *p)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .with_context(|| format!("{key} · {:?}", list(q)))?;
        q.click(at.x, at.y);
        q.idle();
        q.idle();
        Ok(())
    };
    first(&mut q, "UG oder Keller")?;
    ensure!(
        has(&q, "95,33 m²") && !has(&q, "190,66 m²"),
        "Keller {:?}",
        list(&q)
    );
    ensure!(q.app.study.case().kh_static == before[1], "Entwurf");
    q.click_label("Pläne")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Übernommenen Stand exportieren") && !has(&q, "Alle Pläne exportieren"),
        "Planstand {:?}",
        list(&q)
    );
    q.save(&out, "Aenderungen-1440")?;
    q.click_label("Offene Eingaben bearbeiten")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "95,33 m²") && !has(&q, "190,66 m²"),
        "Entwurf wieder da {:?}",
        list(&q)
    );
    q.app.study.lang = Lang::It;
    q.width = 720;
    q.height = 640;
    q.idle();
    q.idle();
    kh_wait_for(&mut q, "Fuori terra nel modello", 15)?;
    if !has(&q, "Interrato o cantina") {
        kh_scroll(&mut q, 458., 485., -258.);
    }
    ensure!(has(&q, "Legno · piani"), "Scorrimento {:?}", list(&q));
    q.save(&out, "Piani-720")?;
    ensure!(
        has(&q, "Interrato o cantina") && !has(&q, "190,66 m²"),
        "Italiano {:?}",
        list(&q)
    );
    q.width = 1440;
    q.height = 900;
    q.app.study.lang = Lang::De;
    q.idle();
    q.idle();
    kh_wait_for(&mut q, "Holzbau · Geschosse", 15)?;
    kh_scroll(&mut q, 611., 670., -2100.);
    q.click_label("Übernehmen und prüfen")?;
    q.idle();
    q.idle();
    let c = q.app.study.case().kh_static.as_ref().context("B")?;
    ensure!(q.app.study.project.cases[0].kh_static == before[0]);
    ensure!(
        c.audit.wood_levels[&0].kind == Kind::Underground
            && c.audit.wood_levels[&1].kind == Kind::Above
            && c.audit.value("wood_area").is_none()
    );
    ensure!(Study::open(Path::new(&source))?.project.cases[1].kh_static == before[1]);
    Ok(())
}

#[test]
#[ignore = "uses the pinned local CO₂-Tool Wood, ProCasaClima and demonstration quantities"]
fn klimahaus_137_wood_amounts() -> Result<()> {
    use crate::klimahaus::static137::review::timber::wood;
    let input = std::env::var("KIONOV_KH_LOCAL_WOOD")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = Study::open(Path::new(&input))?;
    study.lang = Lang::De;
    study.selected = 1;
    let before = study
        .project
        .cases
        .iter()
        .map(|c| c.kh_static.clone())
        .collect::<Vec<_>>();
    let first_key = {
        let c = study.case();
        let cfg = c.kh_static.as_ref().unwrap();
        let p = &study.project;
        let levels = crate::klimahaus::static137::review::timber::levels(
            &crate::klimahaus::derive_with(p, c, cfg)?,
        );
        let lines = wood::Schedule::gather(p, c, &levels);
        ensure!(lines.lines.len() == 75);
        let first = lines
            .lines
            .iter()
            .find(|q| q.status(&cfg.audit.wood) == wood::State::Selected)
            .context("Schicht")?;
        ensure!(first.product == "AW02@1" && first.material == "H");
        let mut other = study.clone();
        other.project.cases[1].name = "C".into();
        let other = wood::Schedule::gather(&other.project, &other.project.cases[1], &levels);
        ensure!(other.lines.iter().all(|l| matches!(
            l.status(&cfg.audit.wood),
            wood::State::Open | wood::State::Stale
        )));
        let mut moved = levels.clone();
        moved.iter_mut().for_each(|f| f.geometry = "a".repeat(64));
        let moved = wood::Schedule::gather(p, c, &moved);
        ensure!(moved.lines.iter().all(|l| matches!(
            l.status(&cfg.audit.wood),
            wood::State::Open | wood::State::Stale
        )));
        first.key.clone()
    };
    let mut q = Rig::new(study);
    q.app.path = Some(out.join("Holzmenge-Arbeitsstand.kionovbp"));
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let list = |q: &Rig| q.labels.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    let has = |q: &Rig, t: &str| q.labels.iter().any(|(s, _)| s.trim() == t);
    q.click_label("Prüfpunkte")?;
    q.click_label("Prüfpunkt, Wert oder Abschnitt")?;
    q.feed(vec![Event::Text("Mengenabgleich".into())], false);
    q.idle();
    let at = q
        .labels
        .iter()
        .find(|(t, _)| t.starts_with("Holzbau · Mengenabgleich"))
        .with_context(|| format!("Prüfpunkt {:?}", list(&q)))?
        .1;
    q.click(at.x, at.y);
    q.click_label("Holzmengen prüfen")?;
    q.idle();
    q.idle();
    q.save(&out, "Mengen-1440")?;
    ensure!(
        has(&q, "9  /  60  /  6") && has(&q, "Teilmenge aus dem Modell"),
        "Vorschau {:?}",
        list(&q)
    );
    q.click_label("Quelle")?;
    q.idle();
    ensure!(
        has(&q, "Version und Prüfsumme stimmen überein."),
        "Quelle {:?}",
        list(&q)
    );
    q.save(&out, "Quelle-1440")?;
    q.click_label("Schichten")?;
    q.click_label("Angesetzt")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "1 / 9"), "Schichten {:?}", list(&q));
    q.save(&out, "Zuordnung-1440")?;
    q.app.study.lang = Lang::It;
    q.width = 720;
    q.height = 640;
    kh_wait_for(&mut q, "Strati", 20)?;
    q.idle();
    q.idle();
    q.save(&out, "Strati-720")?;
    let exclude_at = |q: &Rig| {
        q.labels
            .iter()
            .find(|(t, _)| t == "Escludi")
            .map(|(_, p)| p.y)
    };
    for _ in 0..3 {
        let y = exclude_at(&q).unwrap_or(664.);
        if (404.0..560.0).contains(&y) {
            break;
        }
        kh_scroll(&mut q, 476., 494., 484. - y);
    }
    q.save(&out, "Modifica-720")?;
    ensure!(
        exclude_at(&q).is_some_and(|y| (404.0..560.0).contains(&y)),
        "Modifica {:?}",
        q.labels
    );
    q.click_label("Escludi")?;
    q.idle();
    q.save(&out, "Escluso-720")?;
    ensure!(q.app.study.case().kh_static == before[1]);
    q.width = 1440;
    q.height = 900;
    q.app.study.lang = Lang::De;
    q.idle();
    q.idle();
    q.click_label("Pläne")?;
    q.idle();
    q.idle();
    q.save(&out, "Planstand-1440")?;
    ensure!(
        !has(&q, "Alle Pläne exportieren") && has(&q, "Offene Eingaben bearbeiten"),
        "Änderungen {:?}",
        list(&q)
    );
    q.click_label("Offene Eingaben bearbeiten")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "1 / 8"), "Rückkehr {:?}", list(&q));
    q.click_label("Holzmengen")?;
    q.click_label("Vorschau berechnen")?;
    q.idle();
    q.idle();
    q.save(&out, "Vorschau-1440")?;
    ensure!(
        has(&q, "8  /  61  /  6") && has(&q, "Vorschau der Eingaben"),
        "Auswahl {:?}",
        list(&q)
    );
    ensure!(q.app.study.case().kh_static == before[1]);
    kh_scroll(&mut q, 590., 656., -1600.);
    q.click_label("Übernehmen und prüfen")?;
    q.idle();
    q.idle();
    let cfg = q.app.study.case().kh_static.as_ref().context("B")?;
    ensure!(q.app.study.project.cases[0].kh_static == before[0]);
    ensure!(cfg.audit.wood[&first_key].treatment.is_none() && cfg.audit.value("wood_kg").is_none());
    ensure!(Study::open(Path::new(&input))?.project.cases[1].kh_static == before[1]);
    Ok(())
}

#[test]
#[ignore = "uses the synthetic A.11 design at municipal elevation"]
fn klimahaus_137_flush_edge() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_A11")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let study_file = Path::new(&source);
    let bytes = std::fs::read(study_file)?;
    let mut study = Study::open(study_file)?;
    study.lang = Lang::De;
    study.selected = 1;
    let before = study
        .project
        .cases
        .iter()
        .map(|c| c.kh_static.clone())
        .collect::<Vec<_>>();
    let mut q = Rig::new(study);
    q.app.path = Some(study_file.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, label: &str| q.labels.iter().any(|(s, _)| s == label);
    let list = |q: &Rig| {
        q.labels
            .iter()
            .map(|(s, p)| (s.clone(), p.y.round() as i32))
            .collect::<Vec<_>>()
    };
    q.click_label("A.11 · 266,604 W/K")?;
    q.idle();
    q.idle();
    kh_scroll(&mut q, 611., 670., -2100.);
    q.click_label("L14 / K14 · 12")?;
    q.idle();
    q.idle();
    q.click_label("Anschlüsse")?;
    q.idle();
    q.height = 1400;
    q.idle();
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s.starts_with("J-0045"))
            && has(&q, "Sockelhöhe und Randdämmung"),
        "Sockel {:?}",
        list(&q)
    );
    q.click_label("Sockelhöhe und Randdämmung")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Die Dämmung liegt außen und beginnt am Gelände."),
        "Rand {:?}",
        list(&q)
    );
    q.save(&out, "Rand-alt")?;
    q.click_label("Bündig bis zum Fertigfußboden dämmen")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "950,0 mm") && has(&q, "Übernehmen und prüfen"),
        "Höhe {:?}",
        list(&q)
    );
    q.save(&out, "Rand-1440")?;
    q.width = 720;
    q.height = 720;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    kh_scroll(&mut q, 472., 582., -550.);
    q.save(&out, "Bordo-scorrimento")?;
    ensure!(
        has(&q, "950,0 mm") && has(&q, "Isola a filo fino al pavimento finito"),
        "Altezza {:?}",
        list(&q)
    );
    q.save(&out, "Bordo-720")?;
    q.width = 1440;
    q.height = 1400;
    q.app.study.lang = Lang::De;
    q.idle();
    q.idle();
    kh_scroll(&mut q, 622., 660., 2100.);
    ensure!(
        q.app.study.project.cases[1].kh_static == before[1],
        "Entwurf B"
    );
    q.click_label("Temperaturen")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Änderungen am Sockel zuerst übernehmen und prüfen.")
            && !has(&q, "2D-Schnitt berechnen"),
        "Sperre {:?}",
        list(&q)
    );
    q.save(&out, "Rand-offen")?;
    q.click_label("Übernehmen und prüfen")?;
    q.idle();
    q.idle();
    ensure!(q.app.study.project.cases[0].kh_static == before[0], "A");
    let cfg = q.app.study.project.cases[1]
        .kh_static
        .as_ref()
        .context("B")?;
    let mut expected = before[1].clone().context("vorher")?;
    expected
        .audit
        .joints
        .rafts
        .get_mut("BP01@2")
        .context("Platte")?
        .continuous = true;
    ensure!(
        cfg.fields == expected.fields && cfg.audit == expected.audit,
        "Daten B"
    );
    ensure!(std::fs::read(study_file)? == bytes, "Datei");
    Ok(())
}

#[test]
#[ignore = "Haus am Hof · Anschlussdetails und eigene Bilder für WB.xlsm"]
fn klimahaus_137_personal_pictures() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_A11")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let study = Study::open(Path::new(&source))?;
    let registered = crate::store::file_hash(Path::new(&source))?;
    let settings = study.project.cases[1]
        .kh_static
        .as_ref()
        .context("KlimaHaus")?;
    let inv = crate::klimahaus::derive_with(&study.project, &study.project.cases[1], settings)?;
    let schedule = crate::klimahaus::details::derive(&study, 1, &inv, Lang::De);
    use crate::klimahaus::details::wb::{Choice, suggest};
    for d in &schedule.details {
        let proposal = suggest(d).map(|p| p.0);
        use crate::library::joints::Kind::*;
        match d.kind {
            Jamb | Sill => ensure!(proposal == Some("2")),
            Ground => ensure!(proposal == Some("9")),
            _ => ensure!(proposal.is_none(), "{}", d.code),
        }
        ensure!(Choice::Named(None).filename(d) == format!("{}.jpg", d.code));
    }
    for (lang, w, h) in [(Lang::De, 1440, 970), (Lang::It, 720, 680)] {
        let mut q = Rig::new(study.clone());
        q.app.study.selected = 1;
        q.app.study.lang = lang;
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label(lang.t("Pläne", "Tavole"))?;
        q.click_label(lang.t("Details", "Dettagli"))?;
        q.idle();
        if w < 900 {
            q.click_label(lang.t("Eigenschaften", "Proprietà"))?;
        }
        q.idle();
        q.save(&out, &format!("Detail-{w}"))?;
        q.click_label(lang.t("JPG für WB.xlsm", "JPG per WB.xlsm"))?;
        q.idle();
        q.save(&out, &format!("Eigenes-Bild-{w}"))?;
        ensure!(q.labels.iter().any(|(t, _)| t == "KH-09-001.jpg"));
        q.click_label(lang.t("Ohne Zuordnung", "Senza associazione"))?;
        q.idle();
        q.click_label(lang.t("Detail  1B", "Dettaglio  1B"))?;
        kh_wait_for(&mut q, "Det._H_014.jpg", 4)?;
        q.save(&out, &format!("Zuordnung-{w}"))?;
        q.click_label(lang.t("Detailbild speichern", "Salva immagine"))?;
        q.idle();
        kh_wait_for(
            &mut q,
            lang.t(
                "JPG gespeichert · Ordner öffnen",
                "JPG salvato · Apri cartella",
            ),
            30,
        )?;
        q.save(&out, &format!("Gespeichert-{w}"))?;
        ensure!(q.labels.iter().any(|(s, _)| {
            s.contains("KH-09-001") && s.contains("Det._H_014.jpg")
        }));
        if w == 1440 {
            q.click_label("Alle Details dieser Variante")?;
            q.idle();
            q.save(&out, "Alle-Bilder-1440")?;
            q.click_label("Alle Bilder speichern")?;
            kh_wait_for(&mut q, "B   ·   WB-Liste.csv", 120)?;
            q.save(&out, "Alle-gespeichert-1440")?;
        }
        ensure!(q.app.study.selected == 1);
        ensure!(
            crate::store::fingerprint(&q.app.study.project)
                == crate::store::fingerprint(&study.project)
        );
        q.app.study.selected = 0;
        q.idle();
        q.idle();
        ensure!(!q.labels.iter().any(|(s, _)| s.contains("Det._H_014")
            || s.contains("JPG gespeichert")
            || s.contains("JPG salvato")));
    }
    ensure!(registered == crate::store::file_hash(Path::new(&source))?);
    Ok(())
}

#[test]
#[ignore = "uses the synthetic support design at municipal elevation"]
fn klimahaus_137_supports() -> Result<()> {
    let source = std::env::var("KIONOV_KH_LOCAL_SUPPORT")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let study_file = Path::new(&source);
    let bytes = std::fs::read(study_file)?;
    let mut study = Study::open(study_file)?;
    study.lang = Lang::De;
    study.selected = 1;
    let before = study
        .project
        .cases
        .iter()
        .map(|c| c.kh_static.clone())
        .collect::<Vec<_>>();
    let mut q = Rig::new(study);
    q.app.path = Some(study_file.into());
    q.width = 1440;
    q.height = 900;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let has = |q: &Rig, label: &str| q.labels.iter().any(|(s, _)| s == label);
    let list = |q: &Rig| {
        q.labels
            .iter()
            .map(|(s, p)| (s.clone(), p.y.round() as i32))
            .collect::<Vec<_>>()
    };
    q.click_label("A.11 · 266,604 W/K")?;
    q.idle();
    q.idle();
    kh_scroll(&mut q, 611., 670., -2100.);
    q.click_label("L14 / K14 · 12")?;
    q.idle();
    q.idle();
    q.click_label("Anschlüsse")?;
    q.idle();
    q.height = 1400;
    q.idle();
    q.idle();
    ensure!(
        q.labels.iter().any(|(s, _)| s.starts_with("J-0045"))
            && has(&q, "Sockelhöhe und Randdämmung"),
        "Sockel {:?}",
        list(&q)
    );
    q.click_label("Sockelhöhe und Randdämmung")?;
    q.idle();
    q.idle();

    q.height = 1560;
    q.idle();
    q.idle();
    kh_scroll(&mut q, 611., 820., -2000.);
    q.idle();
    q.save(&out, "Auflager-1440")?;
    ensure!(
        q.labels
            .iter()
            .filter(|(s, _)| s.starts_with("Über B3"))
            .count()
            == 2
            && q.labels.iter().filter(|(s, _)| s == "102,0 mm").count() == 2,
        "Auflager {:?}",
        list(&q)
    );
    let (_, p) = q
        .labels
        .iter()
        .filter(|(s, _)| s.starts_with("Über B3"))
        .min_by_key(|(_, p)| p.y as i32)
        .context("Auflager")?;
    q.click(p.x, p.y);
    q.idle();
    q.save(&out, "Auflager-Wahl")?;
    q.click_label("Schichten durchlaufen lassen")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Schichten durchlaufen lassen")
            && q.labels
                .iter()
                .filter(|(s, _)| s.starts_with("Über B3"))
                .count()
                == 1,
        "Wand {:?}",
        list(&q)
    );
    q.width = 720;
    q.height = 720;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    kh_scroll(&mut q, 472., 582., -2000.);
    kh_scroll(&mut q, 472., 508., 163.);
    q.idle();
    q.save(&out, "Appoggio-720")?;
    ensure!(
        has(&q, "Appoggio ipotizzato") && q.labels.iter().any(|(s, _)| s.starts_with("Sopra B3")),
        "Appoggio {:?}",
        list(&q)
    );
    q.width = 1440;
    q.height = 1400;
    q.app.study.lang = Lang::De;
    q.idle();
    q.idle();
    kh_scroll(&mut q, 622., 660., 2100.);
    ensure!(
        q.app.study.project.cases[1].kh_static == before[1],
        "Entwurf B"
    );
    q.click_label("Temperaturen")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Änderungen am Sockel zuerst übernehmen und prüfen.")
            && !has(&q, "2D-Schnitt berechnen"),
        "Sperre {:?}",
        list(&q)
    );
    q.save(&out, "Auflager-offen")?;
    q.click_label("Übernehmen und prüfen")?;
    q.idle();
    q.idle();
    ensure!(q.app.study.project.cases[0].kh_static == before[0], "A");
    let cfg = q.app.study.project.cases[1]
        .kh_static
        .as_ref()
        .context("B")?;
    let mut expected = before[1].clone().context("vorher")?;
    expected
        .audit
        .joints
        .rafts
        .get_mut("BP01@2")
        .context("Platte")?
        .wall_support = None;
    ensure!(
        cfg.fields == expected.fields && cfg.audit == expected.audit,
        "Daten B"
    );
    ensure!(std::fs::read(study_file)? == bytes, "Datei");
    Ok(())
}

#[test]
#[ignore = "Uses the local 1.3.7 template and the synthetic component example"]
fn klimahaus_137_balcony_helper() -> Result<()> {
    use crate::klimahaus::static137::{self as kh, Input};
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("Beispiel/Bauteile.kionovbp");
    let bytes = std::fs::read(&source)?;
    let mut study = kh::residential_example(Study::open(&source)?)?;
    study.lang = Lang::De;
    study.selected = 0;
    let other = study.project.cases[1].kh_static.clone();
    let cfg = study.project.cases[0].kh_static.as_mut().unwrap();
    for (col, v) in [("G", 3.), ("I", 4.25), ("AM", 1.)] {
        cfg.fields
            .insert(format!("Konstruktionen!{col}204"), Input::Number(v));
    }
    let mut q = Rig::new(study);
    q.app.path = Some(out.join("Balkon-Arbeitsstand.kionovbp"));
    q.width = 1440;
    q.height = 960;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    q.click_label("Eingaben")?;
    kh_wait_for(&mut q, "Balkonhilfe", 15)?;
    q.click_label("Balkonhilfe")?;
    kh_wait_for(&mut q, "B1 · Wandtyp", 15)?;
    let details = |q: &Rig| {
        q.labels
            .iter()
            .map(|(s, p)| (s.clone(), p.y.round() as i32))
            .collect::<Vec<_>>()
    };
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("G10")
            && s.contains("AN204")
            && s.contains("0,1550")
            && s.contains("13,0589")),
        "{:?}",
        details(&q)
    );
    q.save(&out, "Balkon-1440")?;
    q.click_label("B1 · Bauteil")?;
    kh_wait_for(&mut q, "3 · BP AW02@1", 35)?;
    q.save(&out, "Bauteil-1440")?;
    q.click_label("Balkonhilfe")?;
    q.click_label("B1 · Wandtyp")?;
    kh_wait_for(&mut q, "Ziegelmauerwerk", 10)?;
    q.click_label("Ziegelmauerwerk")?;
    q.click_label("Auswahl übernehmen")?;
    kh_wait_for(&mut q, "B1 · Wandtyp", 70)?;
    q.width = 720;
    q.height = 760;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    q.save(&out, "Balconi-720")?;
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.contains("Laterizio") && s.contains("4,25")),
        "{:?}",
        details(&q)
    );
    q.click_label("B1 · Parete")?;
    q.idle();
    q.idle();
    q.save(&out, "Parete-720")?;
    q.click_label("Calcolo balconi")?;
    q.click_label("Tutti i campi")?;
    q.idle();
    q.idle();
    q.save(&out, "Campi-720")?;
    ensure!(
        q.labels.iter().any(|(s, _)| s.contains("T1 · Nome porta")),
        "{:?}",
        details(&q)
    );
    let now = q.app.study.case().kh_static.as_ref().unwrap();
    ensure!(
        now.fields["Konstruktionen!AM204"].number() == Some(2.)
            && q.app.study.project.cases[1].kh_static == other
    );
    ensure!(std::fs::read(&source)? == bytes);
    Ok(())
}

#[test]
#[ignore = "Uses the locally licensed 1.3.7 template"]
fn klimahaus_137_summer_check() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("Beispiel/Bauteile.kionovbp");
    let bytes = std::fs::read(&source)?;
    let mut study = kh::residential_example(Study::open(&source)?)?;
    study.lang = Lang::De;
    ensure!(study.selected == 1);
    let initial = study.case().kh_static.clone();
    let mut q = Rig::new(study);
    q.app.path = Some(out.join("Sommer-Arbeitsstand.kionovbp"));
    q.width = 1440;
    q.height = 960;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Prüfpunkte", 240)?;
    let labels = |q: &Rig| {
        q.labels
            .iter()
            .map(|(s, p)| (s.clone(), p.y.round() as i32))
            .collect::<Vec<_>>()
    };
    let has = |q: &Rig, t: &str| q.labels.iter().any(|(s, _)| s.contains(t));
    q.save(&out, "Jahr-1440")?;
    ensure!(
        has(&q, "Anlage 8 · 16 > 15 kWh/(m²a) · Verfehlt"),
        "{:?}",
        labels(&q)
    );
    q.click_label("Sommer · laut Vorlage erfüllt")?;
    q.idle();
    q.idle();
    q.save(&out, "Pruefung-1440")?;
    ensure!(
        has(&q, "Sensible Kühlung am Standort")
            && has(&q, "§ 4.5.1")
            && has(&q, "16 > 15")
            && has(&q, "Sonnenschutz öffnen"),
        "{:?}",
        labels(&q)
    );
    q.click_label("Sonnenschutz öffnen")?;
    q.idle();
    q.idle();
    ensure!(
        has(&q, "Zurück zum Prüfpunkt") && has(&q, "Überstände"),
        "{:?}",
        labels(&q)
    );
    q.click_label("Zurück zum Prüfpunkt")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Sensible Kühlung am Standort"), "Bauteilrücksprung");
    q.click_label("Ergebnis")?;
    q.width = 720;
    q.height = 720;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    q.save(&out, "Estate-720")?;
    ensure!(
        has(&q, "Allegato 8 · 16 > 15 kWh/(m²a) · Non conforme"),
        "{:?}",
        labels(&q)
    );
    q.click_label("Estate · esito positivo in G16")?;
    q.idle();
    q.idle();
    q.save(&out, "Verifica-720")?;
    ensure!(
        has(&q, "Raffrescamento sensibile locale")
            && has(&q, "Modello G16")
            && has(&q, "Apri schermature"),
        "{:?}",
        labels(&q)
    );
    q.click_label("Apri schermature")?;
    q.idle();
    q.idle();
    q.save(&out, "Schermature-720")?;
    ensure!(
        has(&q, "Torna alla verifica") && has(&q, "Aggetti"),
        "{:?}",
        labels(&q)
    );
    q.click_label("Torna alla verifica")?;
    q.idle();
    q.idle();
    ensure!(has(&q, "Raffrescamento sensibile locale"));
    ensure!(q.app.study.case().kh_static == initial && q.app.study.selected == 1);
    ensure!(std::fs::read(&source)? == bytes);
    Ok(())
}

#[test]
#[ignore = "UI · A2 · Bestand, Abbruch und Neubau"]
fn klimahaus_137_phase_paper() -> Result<()> {
    use crate::klimahaus as kh;
    let input = std::env::var("KIONOV_KH_REFERENCE")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    for (l, w, h) in [
        (Lang::De, 1440, 900),
        (Lang::It, 1280, 720),
        (Lang::It, 720, 640),
        (Lang::De, 720, 640),
    ] {
        let mut study = Study::open(Path::new(&input))?;
        kh::static137::apply(
            &mut study,
            include_bytes!("../../Beispiel/KlimaHaus-Bauphasen.json"),
        )?;
        study.lang = l;
        study.selected = 1;
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label(l.t("Pläne", "Tavole"))?;
        q.click_label(l.t("Einreichplan", "Tavola"))?;
        let active = |q: &mut Rig, id: &str| -> Result<Pos2> {
            q.idle();
            q.idle();
            let prefix = format!("{id}   ·   ");
            q.labels
                .iter()
                .find(|(t, _)| t.starts_with(&prefix))
                .map(|(_, pos)| *pos)
                .with_context(|| {
                    format!(
                        "Blatt {id} bei {w} · {:?}",
                        q.labels
                            .iter()
                            .filter(|(t, _)| t.starts_with("KH-"))
                            .take(9)
                            .collect::<Vec<_>>()
                    )
                })
        };
        let mut from = active(&mut q, "KH-00-01")?;
        for (page, code, title) in [
            (
                "KH-00-02",
                "KH-22-0",
                l.t("Rot-Gelb-Plan · Geschoss 0", "Tavola comparativa · Piano 0"),
            ),
            (
                "KH-00-03",
                "KH-23-0-5",
                l.t(
                    "Wandabwicklung · Geschoss 0 · W-5",
                    "Sviluppo parete · Piano 0 · W-5",
                ),
            ),
        ] {
            q.click(from.x, from.y);
            let xy = active(&mut q, page)?;
            q.click(xy.x, xy.y);
            active(&mut q, page)?;
            q.save(&out, &format!("A2-{code}-{l:?}-{w}"))?;
            let at = q
                .labels
                .iter()
                .filter(|(s, _)| s == title)
                .min_by(|a, b| a.1.x.total_cmp(&b.1.x))
                .with_context(|| format!("Geometrielink {title} · {w}"))?
                .1;
            q.click(at.x, at.y);
            active(&mut q, code)?;
            if w >= 940 {
                q.click_label(l.t("Zum Einreichplan", "Torna alla tavola"))?;
            } else {
                q.key(Key::Escape, false);
            }
            from = active(&mut q, page)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "Uses the local 1.3.7 template with the synthetic Italian climate branches"]
fn klimahaus_137_municipalities() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let path = std::env::var("KIONOV_KH_REFERENCE")?;
    for (l, query, city, code, height, group, province, town) in [
        (Lang::De, "Samone", "Samone", "TN", 673, 1, Some(99), 162),
        (Lang::It, "Trieste", "Trieste", "TS", 2, 3, None, 203),
        (Lang::De, "Meran", "Merano", "BZ", 325, 2, None, 50),
    ] {
        let mut s = kh::residential_example(Study::open(Path::new(&path))?)?;
        s.selected = 1;
        s.lang = Lang::De;
        let before = s
            .project
            .cases
            .iter()
            .map(|c| c.kh_static.clone())
            .collect::<Vec<_>>();
        let mut q = Rig::new(s);
        q.width = 1440;
        q.height = 980;
        q.idle();
        q.nav(Page::Climate)?;
        kh_wait_for(&mut q, "Rechenklasse", 120)?;
        q.app.study.lang = l;
        q.idle();
        q.idle();
        q.click_label(l.t("Klimastandort und Nutzung", "Località climatica e uso"))?;
        let lookup = l.t(
            "Klimastandort in Italien suchen",
            "Cerca località climatica in Italia",
        );
        kh_wait_for(&mut q, lookup, 15)?;
        if code == "TN" {
            q.click_label(lookup)?;
            q.idle();
            q.idle();
            q.feed(vec![Event::Text("Bozen".into())], false);
            q.idle();
            ensure!(
                q.labels
                    .iter()
                    .any(|(s, _)| s.starts_with("Bozen / Bolzano")),
                "Bozen"
            );
            q.key(Key::Escape, false);
            q.idle();
            q.idle();
            kh_wait_for(&mut q, lookup, 3)?;
        }
        q.click_label(lookup)?;
        q.idle();
        q.idle();
        q.feed(vec![Event::Text(query.into())], false);
        q.idle();
        q.idle();
        if code == "TN" {
            ensure!(
                q.labels
                    .iter()
                    .any(|(s, _)| s.contains("Samone") && s.contains("TO") && s.contains("247 m")),
                "Samone TO"
            );
        }
        q.save(&dir, &format!("Ort-{code}-1440"))?;
        q.width = 720;
        q.height = 760;
        q.idle();
        q.idle();
        q.save(&dir, &format!("Ort-{code}-720"))?;
        let at = q
            .labels
            .iter()
            .find(|(s, _)| {
                s.contains(city) && s.contains(code) && s.contains(&format!("{height} m"))
            })
            .with_context(|| {
                format!(
                    "{city} {code} · {:?}",
                    q.labels.iter().map(|(s, _)| s).collect::<Vec<_>>()
                )
            })?
            .1;
        ensure!(
            at.x > 0. && at.x < 720. && at.y > 0. && at.y < 705.,
            "{city} {at:?}"
        );
        q.click(at.x, at.y);
        q.idle();
        q.idle();
        q.width = 1440;
        q.height = 980;
        q.idle();
        q.idle();
        let confirm = l.t("Bezugshöhe verwenden", "Usa quota di riferimento");
        kh_wait_for(&mut q, confirm, 18)?;
        q.save(&dir, &format!("Hoehe-{code}-1440"))?;
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains("F18") && s.contains(&height.to_string())),
            "F18 {code}"
        );
        let at = q.labels.iter().find(|(t, _)| t == confirm).unwrap().1;
        if at.y > 920. {
            kh_scroll(&mut q, at.x, 680., -350.);
        }
        q.click_label(confirm)?;
        q.idle();
        q.idle();
        ensure!(q.app.study.case().kh_static == before[1], "Draft only");
        q.width = 1280;
        q.height = 720;
        q.idle();
        q.idle();
        q.click_label(l.t("Übernehmen und berechnen", "Applica e calcola"))?;
        q.idle();
        q.idle();
        let form = &q.app.study.case().kh_static.as_ref().unwrap().fields;
        for (addr, expected) in [
            ("I15", Some(group)),
            ("I16", province),
            ("I17", Some(town)),
            ("G18", Some(0)),
        ] {
            ensure!(
                form[&format!("{}!{addr}", kh::OBJECT)].number() == expected.map(f64::from),
                "{addr} · {code} {:?}",
                form.get(&format!("{}!{addr}", kh::OBJECT))
            );
        }
        ensure!(
            q.app.study.project.cases[0].kh_static == before[0],
            "Variant A"
        );
        q.width = 1440;
        q.height = 980;
        q.idle();
        q.idle();
        q.click_label(l.t("Ergebnis", "Risultati"))?;
        kh_wait_for(&mut q, &format!("{city} · {code}"), 120)?;
        q.save(&dir, &format!("Ergebnis-{code}-1440"))?;
        eprintln!("BP-LOC-UI {code} {height} OK");
    }
    Ok(())
}

#[test]
#[ignore = "Uses a local ProCasaClima 1.3.7 project without starting Excel"]
fn klimahaus_137_workbook() -> Result<()> {
    use crate::klimahaus::static137 as kh;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let path = std::env::var("KIONOV_KH_REFERENCE")?;
    let xlsm = std::env::var("KIONOV_KH_HEAT_NATURE_RETURNED_B")?;
    let xlsx = std::env::var("KIONOV_KH_HEAT_NATURE_EXPORT_B")?;
    let hash = crate::store::file_hash(Path::new(&xlsm))?;
    let mut s = kh::residential_example(Study::open(Path::new(&path))?)?;
    s.selected = 1;
    s.lang = Lang::De;
    let before = s
        .project
        .cases
        .iter()
        .map(|c| c.kh_static.clone())
        .collect::<Vec<_>>();
    let mut q = Rig::new(s);
    q.width = 1440;
    q.height = 980;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Rechenklasse", 180)?;
    q.click_label("ProCasaClima und XLSX")?;
    kh_wait_for(&mut q, "XLSM nachrechnen", 24)?;
    q.save(&dir, "XLSM-Uebergabe-1440")?;
    q.click_label("XLSM nachrechnen")?;
    kh_wait_for(&mut q, "Gespeicherte Projektmappe", 20)?;
    q.save(&dir, "XLSM-Datei-1440")?;
    ensure!(
        !q.labels.iter().any(|(s, _)| s.starts_with("Prüfpläne ·") || s == "Stundenrechnung öffnen"),
        "Model exports"
    );
    q.app.test_workbook_path(&xlsx);
    q.idle();
    q.click_label("Jetzt nachrechnen")?;
    kh_wait_for(&mut q, "XLSM", 15)?;
    q.app.test_workbook_path(&xlsm);
    q.idle();
    q.click_label("Jetzt nachrechnen")?;
    kh_wait_for(&mut q, "Bericht sichern", 320)?;
    q.save(&dir, "XLSM-Werte-1440")?;
    let warning = "Fehler in Eingaben 14   ·   Geleerte Vorgaben 4";
    q.click_label(warning)?;
    kh_wait_for(&mut q, "Geleerte Vorgaben", 18)?;
    q.click_label("Kennwerte")?;
    kh_wait_for(&mut q, "Heizwärme", 15)?;
    q.click_label("Heizwärme")?;
    kh_wait_for(&mut q, "Zurück zur Liste", 15)?;
    q.save(&dir, "XLSM-Einzelwert-1440")?;
    q.key(Key::Escape, false);
    kh_wait_for(&mut q, "Heizwärme", 15)?;
    q.click_label("Monate")?;
    q.idle();
    q.save(&dir, "XLSM-Monate-1440")?;
    q.click_label("Zellen")?;
    q.idle();
    q.save(&dir, "XLSM-Zellen-1440")?;
    q.click_label("Formeln")?;
    kh_wait_for(&mut q, "Formelpositionen", 14)?;
    q.save(&dir, "XLSM-Formeln-1440")?;
    q.click_label("Quelle")?;
    q.idle();
    q.save(&dir, "XLSM-Quelle-1440")?;
    q.width = 720;
    q.height = 760;
    q.app.study.lang = Lang::It;
    q.idle();
    q.idle();
    q.save(&dir, "XLSM-Origine-720")?;
    for label in ["Formule", "Celle", "Mesi", "Indicatori"] {
        q.click_label(label)?;
        q.idle();
        q.save(&dir, &format!("XLSM-{label}-720"))?;
    }
    q.click_label("Errori nei dati 14   ·   Valori predefiniti cancellati 4")?;
    kh_wait_for(&mut q, "Dati compilati", 18)?;
    q.click_label("Salva rapporto")?;
    kh_wait_for(&mut q, "Apri rapporto", 45)?;
    let dest = q.app.test_workbook_output().unwrap().to_path_buf();
    for file in [
        "Nachrechnung.json",
        "Nachrechnung.pdf",
        "Kennwerte.csv",
        "Zellvergleich.csv",
        "Zellabweichungen.csv",
    ] {
        ensure!(dest.join(file).is_file(), "{file}");
    }
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dest.join("Nachrechnung.json"))?)?;
    ensure!(
        report["source_sha256"] == hash
            && report["readings"].as_array().unwrap().len() == 154
            && report["cells"]["total"]["evaluated"] == 811598
            && report["structure"]["formulas"]["expected"] == 811612
            && report["structure"]["examples"].as_array().unwrap().is_empty(),
        "Report"
    );
    // Only alter the displayed test fixture after the real report was verified.
    q.app.test_workbook_formula_warning();
    q.idle();
    let warning = "Verificare formule e riferimenti · 1";
    kh_wait_for(&mut q, warning, 14)?;
    q.save(&dir, "Test-Avviso-720")?;
    q.click_label(warning)?;
    kh_wait_for(&mut q, "Posizioni con formula", 14)?;
    q.width = 1440;
    q.height = 980;
    q.app.study.lang = Lang::De;
    q.idle();
    kh_wait_for(&mut q, "Test!C5", 14)?;
    ensure!(
        q.labels.iter().any(|(s, _)| s == "Formel geändert"),
        "Formelprüfung"
    );
    q.save(&dir, "Test-Formel-1440")?;
    q.app.study.lang = Lang::It;
    q.idle();
    q.key(Key::Escape, false);
    kh_wait_for(&mut q, "Progetto salvato", 15)?;
    q.key(Key::Escape, false);
    q.app.study.lang = Lang::De;
    kh_wait_for(&mut q, "Rechenklasse", 80)?;
    ensure!(
        q.app.study.selected == 1
            && before
                == q.app
                    .study
                    .project
                    .cases
                    .iter()
                    .map(|c| c.kh_static.clone())
                    .collect::<Vec<_>>(),
        "Zuweisung"
    );
    ensure!(hash == crate::store::file_hash(Path::new(&xlsm))?, "XLSM");
    eprintln!("BP-XLSM-UI 154 811598 OK");
    Ok(())
}

#[test]
#[ignore = "UI · Zeichenhilfe 2026 · DE / IT"]
fn klimahaus_137_planning_aid() -> Result<()> {
    let source = std::env::var("KIONOV_KH_AID_PROJECT")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let bytes = std::fs::read(&source)?;
    for (l, w, h) in [
        (Lang::De, 1440, 970),
        (Lang::It, 1280, 720),
        (Lang::De, 720, 660),
        (Lang::It, 720, 660),
    ] {
        let mut study = Study::open(Path::new(&source))?;
        study.lang = l;
        study.selected = 1;
        let settings = study.case().kh_static.clone();
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label(l.t("Pläne", "Tavole"))?;
        q.click_label(l.t("DXF-Hilfe", "Guida DXF"))?;
        let active = |q: &mut Rig, id: &str| -> Result<Pos2> {
            q.idle();
            q.idle();
            let prefix = format!("{id}   ·   ");
            q.labels
                .iter()
                .find(|(t, _)| t.starts_with(&prefix))
                .map(|(_, pos)| *pos)
                .with_context(|| {
                    format!(
                        "Blatt {id} bei {w} · {:?}",
                        q.labels
                            .iter()
                            .filter(|(t, _)| t.starts_with("KH-"))
                            .take(10)
                            .collect::<Vec<_>>()
                    )
                })
        };
        let mut from = active(&mut q, "KH-31-G-0")?;
        q.save(&out, &format!("Grundflaechen-{l:?}-{w}"))?;
        if w >= 1400 {
            kh_wait_for(&mut q, "3 / 3", 4)?;
            q.click_label(l.t("KH-03-0 · Nachrechnen", "KH-03-0 · Verifica"))?;
            active(&mut q, "KH-03-0")?;
            q.key(Key::Escape, false);
            from = active(&mut q, "KH-31-G-0")?;
        }
        q.click(from.x, from.y);
        let gallery = active(&mut q, "KH-31-G-1")?;
        q.click(gallery.x, gallery.y);
        let from = active(&mut q, "KH-31-G-1")?;
        q.save(&out, &format!("Galerie-{l:?}-{w}"))?;
        q.click(from.x, from.y);
        let at = active(&mut q, "KH-31-V-0-1")?;
        q.click(at.x, at.y);
        active(&mut q, "KH-31-V-0-1")?;
        q.save(&out, &format!("Waende-{l:?}-{w}"))?;
        if w < 900 {
            q.click_label(l.t("Eigenschaften", "Proprietà"))?;
        }
        kh_wait_for(
            &mut q,
            l.t(
                "DXF und Tabellen für alle Varianten",
                "DXF e tabelle di tutte le varianti",
            ),
            4,
        )?;
        q.save(&out, &format!("Layer-{l:?}-{w}"))?;
        if w >= 1400 {
            for _ in 0..6 {
                if q.labels.iter().any(|(t, _)| t.starts_with("KH-06-")) {
                    break;
                }
                kh_scroll(&mut q, 1250., 720., -160.);
            }
            let target = q
                .labels
                .iter()
                .find(|(t, _)| t.starts_with("KH-06-") && t.ends_with("Nachrechnen"))
                .map(|(s, _)| s.clone())
                .context("KH-06")?;
            q.click_label(&target)?;
            active(&mut q, target.split_whitespace().next().unwrap())?;
            q.key(Key::Escape, false);
            active(&mut q, "KH-31-V-0-1")?;
        }
        ensure!(q.app.study.case().kh_static == settings && q.app.study.selected == 1);
    }
    ensure!(std::fs::read(source)? == bytes);
    Ok(())
}

#[test]
#[ignore = "UI · Nature-Radon · Archive and declaration states"]
fn klimahaus_137_planning_aid_radon() -> Result<()> {
    use crate::klimahaus::static137::{
        Settings,
        review::{
            Target,
            radon::{self, Protection},
        },
    };
    let path = std::env::var("KIONOV_KH_AID_PROJECT")?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let bytes = std::fs::read(&path)?;
    for (l, no, w, h) in [
        (Lang::De, 20, 1440, 970),
        (Lang::It, 88, 1280, 790),
        (Lang::De, 8, 720, 690),
    ] {
        let mut study = Study::open(Path::new(&path))?;
        ensure!(study.project.sample && study.project.uid == "DEMO-HUELLE-6");
        study.lang = l;
        study.selected = 1;
        let d = radon::district(no).context("021")?;
        study.project.site.city = l.t(d.1, d.2).to_string();
        let mut cfg = Settings::for_case(&study.project, study.case());
        cfg.station(2, 0, match no { 8 => 9, 20 => 103, 88 => 55, _ => unreachable!() }, Some(0.))?;
        cfg.audit.target = Target::Nature;
        cfg.audit.radon = Protection {
            municipality: Some(no),
            contact: Some(true),
            ..Default::default()
        };
        cfg.reference = None;
        study.project.cases[1].kh_static = Some(cfg.clone());
        let next = study.project.cases[0].kh_static.clone();
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        kh_wait_for(&mut q, l.t("Prüfpunkte", "Verifiche"), 240)?;
        q.click_label(l.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.click_label(l.t("Anforderungen", "Requisiti"))?;
        q.idle();
        q.idle();
        // “Verifiche” also occurs in the global navigation while the run
        // is still in progress. Wait for the actual assumptions tab.
        let mark = l.t("Annahmen", "Ipotesi");
        let start = std::time::Instant::now();
        loop {
            q.idle();
            if let Some((title, _)) = q.labels.iter().find(|(s, _)| s == mark || s == "Ansatz") {
                q.click_label(&title.clone())?;
                break;
            }
            ensure!(
                start.elapsed().as_secs() < 90,
                "{:?}",
                q.labels.iter().map(|(s, _)| s).take(48).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(70));
        }
        q.idle();
        q.click_label("Nature")?;
        q.idle();
        q.idle();
        let find = |q: &Rig, title: &str| {
            q.labels
                .iter()
                .find(|(t, _)| t.contains(title))
                .map(|(_, p)| *p)
        };
        let move_to = |q: &mut Rig, title: &str| -> Result<Pos2> {
            for _ in 0..16 {
                if let Some(p) = find(q, title)
                    && p.y > 250.
                    && p.y < h as f32 - 70.
                {
                    return Ok(p);
                }
                kh_scroll(q, if w < 860 { 392. } else { 624. }, h as f32 - 149., -120.);
            }
            anyhow::bail!(
                "{} · {:?}",
                title,
                q.labels.iter().map(|(s, _)| s).take(43).collect::<Vec<_>>()
            )
        };
        let alert = if no != 8 {
            d.caution(l).context("Hinweis")?
        } else {
            "Radonschutz"
        };
        move_to(&mut q, alert)?;
        q.save(&out, &format!("Radon-{no}-{l:?}-{w}"))?;
        let title = l.t("Zeichenhilfe 2026 · Radon", "Guida 2026 · Radon");
        let p = move_to(&mut q, title)?;
        q.click(p.x, p.y);
        for _ in 0..14 {
            q.idle();
        }
        move_to(&mut q, "D7 ·")?;
        q.save(&out, &format!("Radon-Tabelle-{no}-{l:?}-{w}"))?;
        ensure!(
            q.app.study.case().kh_static.as_ref() == Some(&cfg)
                && q.app.study.project.cases[0].kh_static == next
        );
    }
    ensure!(std::fs::read(path)? == bytes);
    Ok(())
}

#[test]
#[ignore = "UI · DE / IT · Nature daylight and ventilation"]
fn klimahaus_137_planning_aid_nature() -> Result<()> {
    let source = std::env::var("KIONOV_KH_AID_LIGHT")?;
    let list = std::env::var("KIONOV_KH_VMC")?;
    let input = std::fs::read(&source)?;
    let study = Study::open(Path::new(&source))?;
    ensure!(study.project.sample && study.project.uid == "DEMO-HUELLE-6");
    let trial = crate::klimahaus::aid::ventilated(&study, Path::new(&list))?;
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    for (l, w, h) in [
        (Lang::De, 1440, 970),
        (Lang::It, 1280, 720),
        (Lang::De, 720, 660),
        (Lang::It, 720, 660),
    ] {
        let mut s = trial.clone();
        s.lang = l;
        s.selected = 1;
        let settings = s.case().kh_static.clone();
        let mut q = Rig::new(s);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        q.click_label(l.t("Pläne", "Tavole"))?;
        q.click_label(l.t("DXF-Hilfe", "Guida DXF"))?;
        if w < 900 {
            q.click_label(l.t("Eigenschaften", "Proprietà"))?;
        }
        kh_wait_for(
            &mut q,
            l.t(
                "DXF und Tabellen für alle Varianten",
                "DXF e tabelle di tutte le varianti",
            ),
            6,
        )?;
        for (tag, prefix) in [("Licht", "Tageslicht.csv"), ("Luft", "Lueftung.csv")] {
            let mut found = false;
            for _ in 0..28 {
                q.idle();
                if q.labels
                    .iter()
                    .any(|(t, p)| t.starts_with(prefix) && p.y > 145. && p.y < (h as f32 - 85.))
                {
                    found = true;
                    break;
                }
                kh_scroll(&mut q, w as f32 - 170., h as f32 - 175., -120.);
            }
            q.save(&out, &format!("Nature-{tag}-{l:?}-{w}"))?;
            ensure!(
                found,
                "{tag} {l:?} {w} · {:?}",
                q.labels.iter().rev().take(17).collect::<Vec<_>>()
            );
        }
        ensure!(q.app.study.case().kh_static == settings && q.app.study.selected == 1);
    }
    ensure!(std::fs::read(source)? == input);
    Ok(())
}

#[test]
#[ignore = "UI · DE / IT · local Bozen year and ventilation list"]
fn klimahaus_137_climate_examples_entry() -> Result<()> {
    use crate::klimahaus::static137::{HouseExample, review::Target};
    fn wait(q: &mut Rig) -> Result<()> {
        let start = std::time::Instant::now();
        while q.app.dialog == Some(Dialog::ClimateSamples) {
            q.idle();
            ensure!(q.app.problem.is_empty(), "{}", q.app.problem);
            ensure!(start.elapsed().as_secs() < 60, "Beispiel / Esempio");
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
        Ok(())
    }
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let annual = std::path::PathBuf::from(std::env::var("KIONOV_KH_RESIDENTIAL_BASE")?);
    let list = std::path::PathBuf::from(std::env::var("KIONOV_KH_VMC")?);
    let before = crate::store::file_hash(&annual)?;
    let table = crate::store::file_hash(&list)?;
    let _ = HouseExample::Ventilation(list.clone()).detached(None)?;
    for (l, w, h, mode) in [
        (Lang::De, 1440, 910, 0),
        (Lang::It, 1280, 720, 1),
        (Lang::De, 720, 660, 2),
        (Lang::It, 720, 660, 3),
        (Lang::De, 1280, 720, 4),
        (Lang::De, 1440, 900, 5),
        (Lang::It, 660, 540, 5),
    ] {
        let file = if matches!(mode, 0 | 1 | 4 | 5) {
            annual.clone()
        } else {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("Beispiel/Bauteile.kionovbp")
        };
        let mut study = Study::open(&file)?;
        let hours = study.project.weather.hours.len();
        let wd = study.project.weather.digest.clone();
        let name = study.project.name.clone();
        study.lang = l;
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.app.path = Some(file.clone());
        q.app.dirty = mode == 0;
        q.idle();
        let label = l.t("KlimaHaus-Beispiele", "Esempi CasaClima");
        q.key(Key::O, true);
        q.expect(q.app.dialog == Some(Dialog::Project), "Open")?;
        if mode < 2 {
            q.save(&out, &format!("Projekte-{l:?}-{w}"))?;
        }
        q.click_label(label)?;
        q.expect(q.app.dialog == Some(Dialog::ClimateSamples), "Examples")?;
        q.idle();
        q.save(&out, &format!("Beispiele-{l:?}-{w}"))?;
        if mode == 0 {
            q.click_label(l.t(
                "Umbau · Bestand und Entwurf",
                "Risanamento · Stato di fatto e progetto",
            ))?;
            wait(&mut q)?;
            q.expect(q.app.dialog == Some(Dialog::Replace), "Confirm")?;
            q.click_label("Abbrechen")?;
            ensure!(
                q.app.dirty
                    && q.app.pending.is_none()
                    && q.app.path.as_ref() == Some(&file)
                    && q.app.study.project.name == name
            );
            q.key(Key::O, true);
            q.click_label(label)?;
        }
        let title = [
            l.t(
                "Nature · Wasser und Solarenergie",
                "Nature · Acqua ed energia solare",
            ),
            l.t(
                "KlimaHaus R · Sanierung und Kosten",
                "CasaClima R · Risanamento e costi",
            ),
            l.t("Wohnen · Neubau", "Abitazione · Nuova costruzione"),
            l.t(
                "Umbau · Bestand und Entwurf",
                "Risanamento · Stato di fatto e progetto",
            ),
            l.t("Nature · Zentrale Lüftung", "Nature · VMC centralizzata"),
            l.t(
                "KlimaHaus R · Sockel und Wärmebrücken",
                "CasaClima R · Basamento e ponti termici",
            ),
        ][mode];
        q.click_label(title)?;
        wait(&mut q)?;
        if mode == 0 {
            q.expect(q.app.dialog == Some(Dialog::Replace), "Discard")?;
            q.click_label("Änderungen verwerfen und öffnen")?;
        }
        q.idle();
        ensure!(
            q.app.page == Page::Climate
                && q.app.dialog.is_none()
                && q.app.path.is_none()
                && !q.app.dirty
                && q.app.lang() == l
        );
        let s = &q.app.study;
        ensure!(
            s.project.weather.hours.len() == hours
                && s.project.weather.digest == wd
                && s.records.len() == 10
                && s.selected == 1
        );
        ensure!(s.project.name.contains(
            [
                "Nature",
                "KlimaHaus R",
                "Wohnen",
                "Umbau",
                "VMC",
                "F2 · A.11"
            ][mode]
        ));
        let cfg = s.case().kh_static.as_ref().unwrap();
        ensure!(cfg.reference.is_none() && cfg.example);
        if matches!(mode, 0 | 1 | 4 | 5) {
            ensure!(
                cfg.audit.target
                    == if matches!(mode, 1 | 5) {
                        Target::Renovation
                    } else {
                        Target::Nature
                    }
            );
        }
        if mode == 4 {
            ensure!(cfg.audit.mechanical.devices.len() == 1);
        }
        kh_wait_for(&mut q, l.t("Heizwärme", "Riscaldamento"), 50)?;
        q.save(&out, &format!("Beispiel-{l:?}-{w}-{mode}"))?;
        if matches!(mode, 1 | 5) {
            ensure!(
                q.app
                    .study
                    .case()
                    .kh_static
                    .as_ref()
                    .unwrap()
                    .audit
                    .joints
                    .conservative
                    == (mode == 5)
            );
            q.width = 1440;
            q.height = 900;
            kh_wait_for(&mut q, l.t("Prüfpunkte", "Verifiche"), 240)?;
            for width in [720, 1440] {
                q.width = width;
                q.idle();
                q.idle();
                let needle = if mode == 1 {
                    l.t("12 offen", "12 da verificare")
                } else {
                    "A.11 · 277,679 W/K"
                };
                let label = q
                    .labels
                    .iter()
                    .find(|(t, _)| t.contains(needle))
                    .map(|(s, _)| s.clone());
                q.save(&out, &format!("Sockel-{l:?}-{width}-{mode}"))?;
                let text = label.with_context(|| format!("{width} · {needle}"))?;
                if width == 1440 {
                    q.click_label(&text)?;
                    kh_wait_for(
                        &mut q,
                        l.t("Wärmebrückenbilanz", "Bilancio dei ponti termici"),
                        6,
                    )?;
                    ensure!(
                        q.labels
                            .iter()
                            .any(|(s, _)| s == if mode == 1 { "110 / 122" } else { "122 / 122" })
                    );
                    if mode == 1 {
                        ensure!(q.labels.iter().any(|(s, _)| s.contains("38,90 m")));
                    } else {
                        for expected in ["38,900 W/K", "305,506 W/K", "11,072 W/K", "277,679 W/K"] {
                            ensure!(q.labels.iter().any(|(s, _)| s == expected), "{expected}");
                        }
                    }
                    q.save(&out, &format!("Sockel-Bilanz-{l:?}-{mode}"))?;
                }
            }
        }
        println!("BP-OPEN-EXAMPLE {l:?} {w} {mode} {hours} OK");
    }
    ensure!(
        crate::store::file_hash(&annual)? == before && crate::store::file_hash(&list)? == table
    );
    Ok(())
}
