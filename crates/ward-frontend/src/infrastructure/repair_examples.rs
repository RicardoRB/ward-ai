//! The example of every repair of every language on the repair loop, for the tests that join them.

pub use ward_frontend_core::infrastructure::repair::RepairExample;

/// The examples of the rewrites and repairs of each language on the loop: C#, Java, Python, Rust,
/// TypeScript (`tsx` for what only a `.tsx` file has) and JavaScript.
#[must_use]
pub fn examples() -> Vec<RepairExample> {
    let mut examples = crate::infrastructure::csharp::repair_examples();
    examples.extend(crate::infrastructure::java::repair_examples());
    examples.extend(crate::infrastructure::python::repair_examples());
    examples.extend(crate::infrastructure::rust::repair_examples());
    examples.extend(crate::infrastructure::typescript::repair_examples());
    examples
}
