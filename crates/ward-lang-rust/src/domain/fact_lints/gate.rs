//! The checks of the last default lints of the external gate (#1283): each reports the places the
//! compiler's facts mark with its note, and nothing where the facts are missing.
use super::usage::noted;
use ward_analysis_engine::domain::check::RuleCheck;

/// `slice.chunks_exact(4)` of the standard slice, in a package that may use `as_chunks`.
#[must_use]
pub fn chunks_exact_to_as_chunks(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["expression"], "gate:chunks-exact")
}

/// An inherent `to_string` on a type that implements the standard `Display`.
#[must_use]
pub fn inherent_to_string_shadow_display(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["inherentImpl"], "gate:inherent-to-string-shadow-display")
}

/// A `Box<T>` parameter that the function only reads through.
#[must_use]
pub fn boxed_local(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["identifier"], "gate:boxed-local")
}

/// A `&x` passed for a generic parameter that `x` satisfies as it is.
#[must_use]
pub fn needless_borrows_for_generic_args(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["expression"], "gate:needless-borrow-for-generic-arg")
}

/// A loop that drains all of a local collection nothing reads afterwards.
#[must_use]
pub fn iter_with_drain(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["iteratorLoopExpression"], "gate:iter-with-drain")
}
