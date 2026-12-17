//! The control flow of Java: one graph for each body, with the variable accesses and the sites
//! of its nodes, as the data-flow rules read them.

mod accesses;
mod branches;
mod calls;
mod control_flow;
mod fields;
mod guards;
mod kotlin;
mod loops;
mod lowering;
mod names;
mod parameter_sites;
mod queries;
mod regions;
mod responses;
mod site_parts;
mod sites;
mod strips;
mod switches;
mod syntax;
mod tries;
mod types;

pub use control_flow::{JavaControlFlow, SUPERTYPE_MARK};
pub use kotlin::KotlinControlFlow;
