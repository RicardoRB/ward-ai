//! The rows of a corpus report that name a rule (`ward:<language>/<name> | ...` or
//! `security | ward:<language>/<name> | ...`), without the header lines of the projects. A run limited by
//! `WARD_CORPUS_CHANGED` compares only these rows. The report tests of Java, Kotlin, Swift, TypeScript and
//! JavaScript include this file with `#[path]`; `tests/precision.rs` of this crate tests it offline.

/// The rule rows of `report`, in order.
pub fn rule_rows(report: Vec<String>) -> Vec<String> {
    report.into_iter().filter(|line| line.starts_with("ward:") || line.starts_with("security | ward:")).collect()
}
