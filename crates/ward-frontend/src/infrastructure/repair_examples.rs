//! The example of every repair of every language on the repair loop, for the tests that join them.

pub use crate::infrastructure::repair::RepairExample;

/// The examples of the rewrites and repairs of each language on the loop, so far Rust.
#[must_use]
pub fn examples() -> Vec<RepairExample> {
    crate::infrastructure::rust::repair_examples()
}
