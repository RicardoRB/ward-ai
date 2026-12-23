//! The checks over local and member declarations: var-could-be-val, nested-class visibility and
//! name shadowing.

use super::mentions::Mentions;
use super::source::{Source, has_word};
use ward_analysis_api::domain::scope::{
    Binding, BindingFlag, BindingKind, ReferenceAccess, Scope, ScopeKind, UnitScopes,
};

/// The scopes whose bindings are locals for var-could-be-val.
const LOCAL_SCOPES: [ScopeKind; 4] = [
    ScopeKind::Block,
    ScopeKind::Function,
    ScopeKind::Lambda,
    ScopeKind::Comprehension,
];

/// Each `var` that is initialized where it is declared and never assigned again, as detekt's
/// `VarCouldBeVal` does. The check covers local variables and private class properties. A write
/// from a lambda counts as an assignment.
pub(super) fn var_could_be_val<'a>(
    scopes: &'a UnitScopes,
    source: &Source,
    _: &Mentions,
) -> Vec<&'a Binding> {
    let mut found = Vec::new();
    for scope in scopes.scopes() {
        for binding in &scope.bindings {
            if var_candidate(binding, scope, source)
                && never_reassigned(binding, scopes)
                && !(writable_by_name(scope, source) && assigned_by_name(binding, source))
            {
                found.push(binding);
            }
        }
    }
    found
}

/// Whether a write to the name can hide from the scopes: any write of a class property, and any
/// write of a local when the file embeds JavaScript, which Kotlin does not parse.
fn writable_by_name(scope: &Scope, source: &Source) -> bool {
    scope.kind == ScopeKind::Class || source.slice(0, usize::MAX).contains("js(")
}

fn var_candidate(binding: &Binding, scope: &Scope, source: &Source) -> bool {
    let local = LOCAL_SCOPES.contains(&scope.kind);
    let private_property = scope.kind == ScopeKind::Class
        && has_word(&source.prefix_on_line(binding.declaration), "private");
    binding.kind == BindingKind::Variable
        && !binding.has(BindingFlag::Destructured)
        && (local || private_property)
}

fn never_reassigned(binding: &Binding, scopes: &UnitScopes) -> bool {
    let uses = scopes.uses_of(binding);
    let mut writes = uses
        .iter()
        .filter(|used| used.access == ReferenceAccess::Write)
        .peekable();
    writes.peek().is_some() && writes.all(|write| write.span == binding.declaration)
}

// shortcut: any assignment to the name in the file counts, such as this.name = value in a
// function whose parameter has the same name; a local variable of that name hides a finding.
fn assigned_by_name(binding: &Binding, source: &Source) -> bool {
    let text: Vec<char> = source.slice(0, usize::MAX).chars().collect();
    let name: Vec<char> = binding.name.chars().collect();
    (0..text.len()).any(|at| {
        at != binding.declaration.start_offset()
            && (written_after(&text, at, &name) || updated_before(&text, at, &name))
    })
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

fn skip_space(text: &[char], mut at: usize) -> usize {
    while text.get(at).is_some_and(|&c| is_space(c)) {
        at += 1;
    }
    at
}

/// `name` at `at`, then an assignment, a compound assignment or an increment.
fn written_after(text: &[char], at: usize, name: &[char]) -> bool {
    if text.get(at..at + name.len()) != Some(name) || (at > 0 && is_word(text[at - 1])) {
        return false;
    }
    let mut next = skip_space(text, at + name.len());
    let rest = &text[next.min(text.len())..];
    if rest.starts_with(&['+', '+']) || rest.starts_with(&['-', '-']) {
        return true;
    }
    if rest.first().is_some_and(|c| "-+*/%".contains(*c)) {
        next += 1;
    }
    text.get(next) == Some(&'=') && text.get(next + 1) != Some(&'=')
}

/// An increment or decrement at `at`, then `name`.
fn updated_before(text: &[char], at: usize, name: &[char]) -> bool {
    let operator = text.get(at..at + 2);
    if operator != Some(&['+', '+']) && operator != Some(&['-', '-']) {
        return false;
    }
    let start = skip_space(text, at + 2);
    text.get(start..start + name.len()) == Some(name)
        && text.get(start + name.len()).is_none_or(|&c| !is_word(c))
}

/// Each nested class of an `internal` top-level class that writes `public` or `protected`
/// explicitly, as detekt's `NestedClassesVisibility` does. Enum classes and companion objects are
/// left alone.
pub(super) fn nested_classes_visibility<'a>(
    scopes: &'a UnitScopes,
    source: &Source,
    _: &Mentions,
) -> Vec<&'a Binding> {
    let mut found = Vec::new();
    for scope in scopes.scopes() {
        for binding in &scope.bindings {
            if binding.kind == BindingKind::Class
                && explicitly_public(binding, source)
                && inner_of_internal_top_level(scope, scopes, source)
            {
                found.push(binding);
            }
        }
    }
    found
}

fn explicitly_public(binding: &Binding, source: &Source) -> bool {
    let prefix = source.prefix_on_line(binding.declaration);
    ["public", "protected"]
        .iter()
        .any(|word| has_word(&prefix, word))
        && !has_word(&prefix, "enum")
        && !has_word(&prefix, "companion")
}

fn inner_of_internal_top_level(declaring: &Scope, scopes: &UnitScopes, source: &Source) -> bool {
    declaring.kind == ScopeKind::Class
        && scopes
            .parent(declaring)
            .is_some_and(|outer| outer.kind == ScopeKind::Module)
            && has_word(&source.modifiers_before_type(declaring.span.start_offset()), "internal")
}

/// The scopes the name-shadowing walk goes through.
const SHADOWING_SCOPES: [ScopeKind; 3] = [ScopeKind::Block, ScopeKind::Lambda, ScopeKind::Function];
/// The kinds of the bindings that hold values.
const VALUE_KINDS: [BindingKind; 3] = [
    BindingKind::Variable,
    BindingKind::Constant,
    BindingKind::Parameter,
];

/// Each local value, variable, lambda parameter or destructuring entry whose name an enclosing
/// block or lambda of the same function already binds, as detekt's `no-name-shadowing` does. The
/// walk goes outward through blocks and lambdas and stops at the enclosing function, so names of
/// another function are not compared, and at a class, so members are not compared. A name is only
/// shadowed when the outer declaration comes before the inner one, and `_` and the implicit `it`
/// are never reported.
pub(super) fn name_shadowing<'a>(
    scopes: &'a UnitScopes,
    _: &Source,
    _: &Mentions,
) -> Vec<&'a Binding> {
    scopes
        .scopes()
        .iter()
        .filter(|scope| SHADOWING_SCOPES.contains(&scope.kind) && scope.kind != ScopeKind::Function)
        .flat_map(|scope| scope.bindings.iter().map(move |binding| (scope, binding)))
        .filter(|(scope, binding)| {
            VALUE_KINDS.contains(&binding.kind)
                && binding.name != "_"
                && binding.name != "it"
                && shadows_outer(binding, scope, scopes)
        })
        .map(|(_, binding)| binding)
        .collect()
}

fn shadows_outer(binding: &Binding, scope: &Scope, scopes: &UnitScopes) -> bool {
    let mut current = scope;
    while let Some(outer) = scopes.parent(current) {
        if !SHADOWING_SCOPES.contains(&outer.kind) {
            return false;
        }
        if outer.bindings.iter().any(|other| {
            other.visible_from <= binding.declaration.start_offset()
                && other.name == binding.name
                && VALUE_KINDS.contains(&other.kind)
        }) {
            return true;
        }
        if outer.kind == ScopeKind::Function {
            return false;
        }
        current = outer;
    }
    false
}
