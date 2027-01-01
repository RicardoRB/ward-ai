//! Domain layer: no I/O, depends on nothing above it.

pub mod api;
pub mod declared;
pub mod dependency;
pub mod design;
pub mod documentation;
pub mod exempt;
mod flag_callers;
pub use flag_callers::FlagParameterCheck;
mod frame_protection;
pub use frame_protection::FrameProtectionCheck;
pub mod flow;
mod idioms;
mod modern;
mod names;
pub mod newer;
mod ordering;
mod query;
pub mod scan;
pub mod scopes;
pub mod smells;
mod style;
pub mod suppression;
pub mod syntax;
pub mod typed;
pub mod types;
