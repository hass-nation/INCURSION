//! Platform-independent deterministic simulation. No wall-clock or graphics dependencies.
mod civilisation;
mod generation;
mod model;
mod simulation;

pub use civilisation::*;
pub use generation::generate;
pub use model::*;
pub use simulation::*;
