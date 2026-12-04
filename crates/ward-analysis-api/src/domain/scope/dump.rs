//! The text form of a unit's scopes, which the golden tests compare with the Java one.

use super::model::{Binding, NameReference, Scope, ScopeKind};
use super::unit::{BUILTIN_ID, UnitScopes};
use crate::domain::ir::Span;

const INDENT: &str = "  ";

/// The scope tree with its bindings, then every reference and what it resolved to, as
/// `ScopeDump.of`.
#[must_use]
pub fn dump(unit: &UnitScopes) -> String {
    let mut out = String::new();
    scope(unit, &unit.scopes()[BUILTIN_ID], 0, &mut out);
    out.push_str("references\n");
    for reference in unit.references() {
        out.push_str(&format!(
            "{INDENT}{} {} {} -> {}\n",
            position(reference.span),
            reference.name,
            reference.access.name(),
            target(unit, reference)
        ));
    }
    out
}

fn scope(unit: &UnitScopes, current: &Scope, depth: usize, out: &mut String) {
    let hidden = current.kind == ScopeKind::Builtin && current.bindings.is_empty();
    if !hidden {
        out.push_str(&INDENT.repeat(depth));
        out.push_str(&label(current));
        out.push('\n');
        for binding in &current.bindings {
            out.push_str(&binding_line(binding, depth + 1));
        }
    }
    let next = if hidden { 0 } else { depth + 1 };
    for child in unit.children(current) {
        scope(unit, child, next, out);
    }
}

fn label(scope: &Scope) -> String {
    let open = if scope.open { " open" } else { "" };
    match scope.kind {
        ScopeKind::Builtin | ScopeKind::Module => format!("{}{open}", scope.kind.name()),
        other => format!("{} @{}{open}", other.name(), position(scope.span)),
    }
}

fn binding_line(binding: &Binding, depth: usize) -> String {
    let mut line = format!("{}{}", INDENT.repeat(depth), describe(binding));
    if !binding.flags.is_empty() {
        let flags: Vec<&str> = binding.flags.iter().map(|flag| flag.name()).collect();
        line.push_str(&format!(" [{}]", flags.join(",")));
    }
    if let Some(origin) = &binding.origin {
        line.push_str(" from ");
        line.push_str(&origin.specifier);
    }
    line.push('\n');
    line
}

fn describe(binding: &Binding) -> String {
    format!(
        "{} {} @{}",
        binding.kind.name(),
        binding.name,
        position(binding.declaration)
    )
}

fn target(unit: &UnitScopes, reference: &NameReference) -> String {
    let Some(binding) = &reference.resolved else {
        let open = if unit.is_open(reference) { " open" } else { "" };
        return format!("unresolved{open}");
    };
    let before = if reference.before_declaration { " before-declaration" } else { "" };
    let owner = &unit.scopes()[binding.scope];
    format!("{} {}{before}", owner.kind.name(), describe(binding))
}

fn position(span: Span) -> String {
    format!("{}:{}", span.start_line(), span.start_column())
}
