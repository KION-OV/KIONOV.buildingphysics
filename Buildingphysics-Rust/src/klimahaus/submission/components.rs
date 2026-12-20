//! Paper drawings and CSV schedules for the assigned constructions.
use super::*;
use crate::klimahaus::assemblies::*;
mod drawing;
pub(crate) use drawing::Panel;
pub(super) use drawing::sheets;
impl Schedule {
    pub(super) fn write(&self, folder: &Path, pages: &[Page]) -> Result<()> {
        let mut positions = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(folder.join("Bauteilpositionen.csv"))?;
        positions.write_record(["product", "floor", "position", "location", "model_m2"])?;
        for (product, pos) in self
            .components
            .iter()
            .flat_map(|c| c.positions.iter().map(|pos| (c.product.as_str(), pos)))
            .chain(self.unassigned.iter().map(|p| ("", p)))
        {
            positions.write_record([
                text(product),
                pos.floor.to_string(),
                text(&pos.key),
                text(&pos.location),
                pos.area_m2.to_string(),
            ])?;
        }
        positions.flush()?;
        let mut layers = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(folder.join("Bauteilschichten.csv"))?;
        layers.write_record([
            "sheet",
            "product",
            "name",
            "model_m2",
            "course",
            "mm",
            "path",
            "fraction",
            "material",
            "material_name",
            "density_kg_m3",
            "volume_m3",
            "model_kg",
            "source",
        ])?;
        for page in pages {
            for panel in &page.components {
                let obj = &self.components[panel.index];
                for course in &obj.courses[panel.start..panel.end] {
                    for (i, p) in course.paths.iter().enumerate() {
                        layers.write_record([
                            page.code.clone(),
                            text(&obj.product),
                            text(&obj.name),
                            obj.area_m2.to_string(),
                            course.number.to_string(),
                            course.mm.to_string(),
                            (i + 1).to_string(),
                            p.fraction.to_string(),
                            text(&p.material),
                            text(&p.name),
                            p.density_kg_m3.to_string(),
                            p.volume_m3.to_string(),
                            p.model_kg.to_string(),
                            text(&p.source),
                        ])?;
                    }
                }
            }
        }
        layers.flush()?;
        Ok(())
    }
}
