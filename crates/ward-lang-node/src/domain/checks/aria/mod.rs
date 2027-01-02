//! The checks of JSX elements and their ARIA attributes, mirroring Biome 2.5.15's accessibility
//! rules. The ARIA tables are parsed from text the application layer gives; nothing here reads a
//! file.
pub mod attributes;
mod autofill;
mod condition;
pub mod controls;
pub mod elements;
pub mod forward_ref;
pub mod fragments;
pub mod interactions;
pub mod jsx;
pub mod markup;
pub mod roles;
mod subtags;
pub mod table;

pub use attributes::*;
pub use controls::*;
pub use forward_ref::*;
pub use fragments::*;
pub use interactions::*;
pub use markup::*;
pub use roles::*;
pub use table::*;
