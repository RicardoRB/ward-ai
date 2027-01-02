//! The example of every repair of every language of this crate on the repair loop, for the tests that join them.

pub use ward_frontend_core::infrastructure::repair::RepairExample;

/// The examples of the rewrites and repairs of each language of this crate on the loop: C#, Java,
/// Python and Rust.
#[must_use]
pub fn examples() -> Vec<RepairExample> {
    let mut examples = crate::infrastructure::csharp::repair_examples();
    examples.extend(crate::infrastructure::java::repair_examples());
    examples.extend(crate::infrastructure::python::repair_examples());
    examples.extend(crate::infrastructure::rust::repair_examples());
    examples
}
