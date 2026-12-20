//! AC1021 uses UTF-8 layer names. $INSUNITS 6 makes a full-size metre
//! unambiguous. Both the combined file and the individual sheets use the
//! very same polygons. The aggregate arrangement only changes the origin.
use super::*;
use glam::DVec2;
use std::fmt::Write as _;
use views::native::Drawing;

fn start(width: f64, height: f64, l: Lang) -> String {
    let mut d = format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1021\n9\n$INSUNITS\n70\n6\n9\n$MEASUREMENT\n70\n1\n9\n$HANDSEED\n5\nFFFFFF\n9\n$EXTMIN\n10\n0.0\n20\n0.0\n30\n0.0\n9\n$EXTMAX\n10\n{width:.9}\n20\n{height:.9}\n30\n0.0\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n"
    );
    d.push_str("0\nTABLE\n2\nLTYPE\n5\n1\n330\n0\n100\nAcDbSymbolTable\n70\n1\n0\nLTYPE\n5\n2\n330\n1\n100\nAcDbSymbolTableRecord\n100\nAcDbLinetypeTableRecord\n2\nCONTINUOUS\n70\n0\n3\nSolid\n72\n65\n73\n0\n40\n0.0\n0\nENDTAB\n");
    let mut layers = vec![("0".to_owned(), 7)];
    let colours = [6, 1, 7, 5, 4, 3, 200, 30, 140, 21, 160, 40, 9, 180, 132];
    for n in 1..=30u8 {
        layers.push((labels::layer(n, l), colours[usize::from(n - 1) % 15]))
    }
    for (name, colour) in labels::fixed_layers(l)
        .into_iter()
        .zip([3, 5, 5, 5, 30, 7, 7, 8, 3, 1, 7])
    {
        layers.push((name.into(), colour));
    }
    for name in ["KH-CHECK", "KH-CUT-GROSS", "KH-CUT-NET", "KH-CUT-DECK"] {
        layers.push((name.into(), 1));
    }
    writeln!(
        d,
        "0\nTABLE\n2\nLAYER\n5\n3\n330\n0\n100\nAcDbSymbolTable\n70\n{}",
        layers.len()
    )
    .unwrap();
    for (i, (name, colour)) in layers.iter().enumerate() {
        writeln!(d,"0\nLAYER\n5\n{:X}\n330\n3\n100\nAcDbSymbolTableRecord\n100\nAcDbLayerTableRecord\n2\n{name}\n70\n0\n62\n{colour}\n6\nCONTINUOUS",i+32).unwrap();
    }
    d.push_str("0\nENDTAB\n0\nTABLE\n2\nSTYLE\n5\n4\n330\n0\n100\nAcDbSymbolTable\n70\n1\n0\nSTYLE\n5\n5\n330\n4\n100\nAcDbSymbolTableRecord\n100\nAcDbTextStyleTableRecord\n2\nSTANDARD\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n0.20\n3\ntxt\n4\n\n0\nENDTAB\n");
    d.push_str("0\nTABLE\n2\nBLOCK_RECORD\n5\n6\n330\n0\n100\nAcDbSymbolTable\n70\n2\n");
    let records = [(7, "*Model_Space"), (8, "*Paper_Space")];
    for (h, n) in records {
        writeln!(d,"0\nBLOCK_RECORD\n5\n{h}\n330\n6\n100\nAcDbSymbolTableRecord\n100\nAcDbBlockTableRecord\n2\n{n}\n70\n6").unwrap();
    }
    d.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n");
    for (h, n) in records {
        writeln!(d,"0\nBLOCK\n5\n{:X}\n330\n{h}\n100\nAcDbEntity\n8\n0\n100\nAcDbBlockBegin\n2\n{n}\n70\n0\n10\n0.0\n20\n0.0\n30\n0.0\n3\n{n}\n1\n\n0\nENDBLK\n5\n{:X}\n330\n{h}\n100\nAcDbEntity\n8\n0\n100\nAcDbBlockEnd",h*2,h*2+1).unwrap();
    }
    d.push_str("0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    d
}
fn entities(pages: &[Page], l: Lang) -> Result<String> {
    let height = |p: &Page| p.size.y + 2.;
    let mut top = pages.iter().map(height).sum::<f64>();
    let width = pages.iter().map(|p| p.size.x).fold(0., f64::max);
    let mut d = start(width, top, l);
    let mut handle = 0x100u64;
    let legend = labels::fixed_layers(l)[10];
    for p in pages {
        top -= height(p);
        ensure!(p.traces.len() == p.shapes.len(), "DXF · {}", p.code);
        for (r, sh) in p.traces.iter().zip(&p.shapes) {
            writeln!(
                d,
                "0\nLWPOLYLINE\n5\n{handle:X}\n330\n7\n100\nAcDbEntity\n8\n{}\n100\nAcDbPolyline\n90\n{}\n70\n1",
                r.layer,
                sh.points.len()
            )?;
            for pt in &sh.points {
                writeln!(d, "10\n{:.9}\n20\n{:.9}", pt.x, pt.y + top)?;
            }
            handle += 1;
        }
        let title = draw::Caption {
            key: p.code.clone(),
            layer: legend.into(),
            text: format!("{} / {}", p.code, p.title),
            at: Pt {
                x: p.size.x * 0.5,
                y: p.size.y + 0.7,
            },
            height: 0.29,
        };
        for cap in p.captions.iter().chain([&title]) {
            let (x, y) = (cap.at.x, cap.at.y + top);
            ensure!(
                !cap.text.contains(['\n', '\r', '\0']) && cap.text.len() < 255,
                "DXF TEXT"
            );
            writeln!(
                d,
                "0\nTEXT\n5\n{handle:X}\n330\n7\n100\nAcDbEntity\n8\n{}\n100\nAcDbText\n10\n{x:.9}\n20\n{y:.9}\n30\n0.0\n40\n{:.9}\n1\n{}\n7\nSTANDARD\n72\n1\n11\n{x:.9}\n21\n{y:.9}\n31\n0.0\n100\nAcDbText\n73\n2",
                cap.layer, cap.height, cap.text
            )?;
            handle += 1;
        }
    }
    ensure!(handle < 0xffffff, "DXF · Anzahl / numero");
    d.push_str("0\nENDSEC\n0\nEOF\n");
    Ok(d)
}

pub(super) fn combined(pages: &[Page], dir: &Path, l: Lang) -> Result<()> {
    if !pages.is_empty() {
        fs::write(dir.join("Zeichenhilfe.dxf"), entities(pages, l)?)?;
    }
    Ok(())
}

impl Page {
    pub(crate) fn drawing(&self, dir: &Path, l: Lang) -> Result<()> {
        fs::write(
            dir.join(format!("{}.dxf", self.code)),
            entities(std::slice::from_ref(self), l)?,
        )?;
        let shapes = self
            .shapes
            .iter()
            .cloned()
            .map(|mut p| {
                p.label.clear();
                p
            })
            .collect::<Vec<_>>();
        let mut doc = views::drawing(
            None,
            &self.code,
            &shapes.iter().collect::<Vec<_>>(),
            Drawing::default(),
            false,
        )?;
        let refs: BTreeMap<_, _> = self.traces.iter().map(|r| (r.key.as_str(), r)).collect();
        for link in &mut doc.links {
            if let Some(path) = link["source"].as_str().and_then(|k| refs.get(k)) {
                link["layer"] = path.layer.clone().into();
                link["label"] = path.source.clone().into();
            }
        }
        for cap in &self.captions {
            let s = Shape {
                floor: self.floor,
                layer: "KH-ID",
                points: vec![],
                closed: false,
                anchor: cap.at,
                label: cap.text.clone(),
                key: cap.key.clone(),
            };
            let text = cap.text.to_uppercase().replace('?', "X");
            let begin = doc.links.len();
            views::lettering::strokes(&mut doc, &s, &text, cap.at.v(), cap.height, DVec2::X);
            for link in &mut doc.links[begin..] {
                link["role"] = cap.layer.clone().into();
            }
        }
        ensure!(doc.items.len() <= 20000, "KIONOV.plan · 20000");
        views::output(dir, &self.code, &doc, None)
    }
}
