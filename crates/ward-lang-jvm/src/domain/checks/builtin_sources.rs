//! Compiles the patterns that the checks write as literals.
use ward_analysis_engine::domain::regex::Builtin;

/// The pattern of a literal; a pattern that does not compile matches nothing.
pub(crate) fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}
