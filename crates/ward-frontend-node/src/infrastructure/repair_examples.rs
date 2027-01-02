//! The example of every repair of TypeScript and JavaScript on the repair loop, for the tests that
//! join them.

pub use ward_frontend_core::infrastructure::repair::RepairExample;

/// The examples of the rewrites and repairs of TypeScript (`tsx` for what only a `.tsx` file has)
/// and JavaScript.
#[must_use]
pub fn examples() -> Vec<RepairExample> {
    crate::infrastructure::typescript::repair_examples()
}
