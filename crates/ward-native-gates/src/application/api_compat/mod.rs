//! The `api-compat` gate: the API of a baseline revision against the API of the working tree.

mod baseline;
mod gate;
mod scope;
mod sources;

pub use gate::ApiCompatGate;
