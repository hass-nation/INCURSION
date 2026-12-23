//! Platform-independent deterministic simulation. No wall-clock or graphics dependencies.
pub mod audit;
mod civilisation;
mod generation;
mod intelligence;
mod model;
mod persistence;
pub mod presentation;
mod research;
pub mod save_store;
mod simulation;
pub mod soundscape;
mod story;
mod timeline;
mod warfare;

pub use civilisation::*;
pub use generation::generate;
pub use intelligence::*;
pub use model::*;
pub use persistence::*;
pub use research::*;
pub use simulation::*;
pub use story::*;
pub use timeline::*;
pub use warfare::*;
