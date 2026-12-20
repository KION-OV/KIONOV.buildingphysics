//! Read-only calculation of local Open XML workbooks.
//! Workbook expressions are evaluated in memory. No code, macros, links,
//! external data connections or interactive actions can be run by this crate.
mod eval;
mod functions;
mod power;
mod real;
mod syntax;
mod value;
mod xlsx;
pub use eval::{Calculation, Difference};
pub use value::{Fault, Value};
pub use xlsx::{Book, Control, DefinitionSummary, FormulaDifference, FormulaSummary, Key};
