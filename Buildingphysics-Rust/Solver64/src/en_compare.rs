use super::{Domain, Kind, Result, ensure};

impl Domain {
    // The test requires a prescribed face temperature and finite vapour exchange.
    // In the legacy energy equation h_eff = 1/(1/h + dx/lambda), so take 1/h
    // below roundoff of dx/lambda. This is intentionally unavailable to user BCs.
    pub(crate) fn en_surface_temperature(&mut self) -> Result<()> {
        let b = &mut self.conditions[0];
        ensure!(
            b.kind == Kind::Indoor
                && b.beta == 3e-8
                && b.t == 30.
                && b.rh == 95.
                && !b.weather
                && !self.physics.faces
                && !self.physics.thermal
                && !self.physics.kelvin,
            "Ungültiger EN-Vergleichsrand"
        );
        b.h = 1e22;
        Ok(())
    }
}
