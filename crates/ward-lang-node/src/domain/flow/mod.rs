//! The control-flow lowering of TypeScript and JavaScript bodies: statements, variable accesses,
//! flow sites and the guards that prove a value safe.

mod accesses;
mod branches;
mod content_types;
mod control;
mod control_flow;
mod declarations;
mod facts;
mod guards;
mod imports;
mod listings;
mod lowering;
mod markup;
mod marks;
mod names;
mod never;
mod null_checks;
mod params;
mod program;
mod references;
mod rewritten;
mod shapes;
mod sites;
mod syntax;
mod tokens;
mod types;
mod value_flow;
mod values;

pub use control_flow::NodeControlFlow;
pub(crate) use values::{NodeSafeValues, SafeMode, loopback_names, sink_value};
