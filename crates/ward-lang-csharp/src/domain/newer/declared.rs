//! The type that the file writes for the variable a name stands for, resolved by scope.

use crate::domain::scopes::CSharpScopes;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, UnitScopes};

/// Whether the name at the byte `at` of `unit`, in `tree`, is a parameter, a local, a field or a
/// property that the file declares with the type `written`. A name from another file, one declared
/// with `var` and one of a nullable or generic type are not.
pub(super) fn has_type(tree: &SyntaxNode, unit: &SourceUnit, at: usize, written: &str) -> bool {
    declaration(&CSharpScopes::of(tree), unit, at).and_then(|declared| unit.text().get(..declared)).is_some_and(|before| ends_with_type(before, written))
}

/// The byte where the declaration of the name used at `at` writes it.
fn declaration(scopes: &UnitScopes, unit: &SourceUnit, at: usize) -> Option<usize> {
    let used = scopes.references().iter().find(|reference| reference.span.byte_range(unit.text()).is_some_and(|range| range.start == at))?;
    let binding = used.resolved.as_ref()?;
    matches!(binding.kind, BindingKind::Variable | BindingKind::Parameter | BindingKind::Constant).then(|| binding.declaration.byte_range(unit.text()).map(|range| range.start))?
}

/// Whether `before` ends with the type `written`, and not with a longer name that ends alike.
fn ends_with_type(before: &str, written: &str) -> bool {
    let trimmed = before.trim_end();
    trimmed.len() < before.len() && trimmed.strip_suffix(written).is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.'))
}
