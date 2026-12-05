//! The Python checks of the declarative rules: each finds the places in a tree, and the rule's
//! message is reported at each. Registration by name is in `application::checks`.
mod batch1;
pub mod bodies;
pub mod shapes;
pub mod support;

pub use batch1::*;
pub use support::{Find, Hit};
