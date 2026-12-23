//! Platform-independent deterministic simulation. No wall-clock or graphics dependencies.
mod generation;
mod model;
mod simulation;

pub use generation::generate;
pub use model::*;
pub use simulation::*;
