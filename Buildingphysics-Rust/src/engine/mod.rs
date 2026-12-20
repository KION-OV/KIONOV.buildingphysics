pub mod acoustic;
pub mod energy;
pub mod fem;
pub mod hygro;
pub mod joint_hygro;
pub mod light;
pub mod room;
pub mod thermal;
use anyhow::{Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Default, Clone)]
pub struct Cancel(pub Arc<AtomicBool>);
impl Cancel {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Release)
    }
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub fn check(&self) -> Result<()> {
        ensure!(!self.stopped(), "Abgebrochen / Interrotto");
        Ok(())
    }
}
