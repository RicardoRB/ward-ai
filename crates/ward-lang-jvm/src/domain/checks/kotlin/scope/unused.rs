//! The unused declarations: parameters, private functions and private classes.

use super::mentions::Mentions;
use super::source::{Source, has_word};
use ward_analysis_api::domain::scope::{
    Binding, BindingKind, ReferenceAccess, Scope, ScopeKind, UnitScopes,
};

/// The keyword that declares a function.
const FUN_KEYWORD: [char; 3] = ['f', 'u', 'n'];

/// The modifiers that fix the parameters of a function by a signature.
const SIGNATURE_MODIFIERS: [&str; 7] = [
    "override", "open", "abstract", "operator", "actual", "expect", "external",
];
/// The annotations of a function whose parameter list a framework reads: a Moshi adapter method
/// takes a parameter to say which type it handles, whether or not its body uses it.
const CONTRACT_ANNOTATIONS: [&str; 2] = ["ToJson", "FromJson"];
/// The parameter names detekt allows to stay unused.
const ALLOWED_NAMES: [&str; 3] = ["ignored", "expected", "_"];

/// Each parameter of a function that the body never reads, as detekt's `UnusedParameter` does. A
/// name the file mentions anywhere else, such as in a string template the scopes do not read,
/// counts as used. A function that is an override, open, abstract, operator, actual, expect or
/// external declaration is left alone, since its parameters are fixed by a signature, and so is a
/// function without a body.
pub(super) fn parameters<'a>(
    scopes: &'a UnitScopes,
    source: &Source,
    _: &Mentions,
) -> Vec<&'a Binding> {
    scopes
        .scopes()
        .iter()
        .filter(|scope| {
            scope.kind == ScopeKind::Function
                && !scope.open
                && !signature(scope, source)
                && !bodiless(scope, source)
        })
        .flat_map(|scope| &scope.bindings)
        .filter(|binding| unused_parameter(binding, scopes, source))
        .collect()
}

fn unused_parameter(binding: &Binding, scopes: &UnitScopes, source: &Source) -> bool {
    binding.kind == BindingKind::Parameter
        && !ALLOWED_NAMES.contains(&binding.name.as_str())
        && scopes
            .uses_of(binding)
            .iter()
            .all(|used| used.access == ReferenceAccess::Write)
            && !source.used_elsewhere(&binding.name, binding.declaration)
}

fn signature(scope: &Scope, source: &Source) -> bool {
    let modifiers = source.modifiers_before_fun(scope.span.start_offset());
    SIGNATURE_MODIFIERS
        .iter()
        .any(|word| has_word(&modifiers, word))
        || CONTRACT_ANNOTATIONS.iter().any(|name| modifiers.contains(&format!("@{name}")))
}

/// A function of an interface, or any other without a body, cannot use its parameters.
fn bodiless(scope: &Scope, source: &Source) -> bool {
    let function: Vec<char> = source
        .slice(scope.span.start_offset(), scope.span.end_offset())
        .chars()
        .collect();
    let text: String = function.iter().collect();
    let Some(fun) = fun_end(&text) else {
        return false;
    };
    let Some(open) = (fun..function.len()).find(|&i| function[i] == '(') else {
        return false;
    };
    closing(&function, open)
        .is_some_and(|close| !function[close..].contains(&'{') && !function[close..].contains(&'='))
}

/// The offset after the first whole word `fun` of `text`.
fn fun_end(text: &str) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).find_map(|at| {
        let word = chars.get(at..at + FUN_KEYWORD.len())?;
        let before = at == 0 || !is_word(chars[at - 1]);
        let after = chars.get(at + FUN_KEYWORD.len()).is_none_or(|&c| !is_word(c));
        (word == FUN_KEYWORD && before && after).then_some(at + FUN_KEYWORD.len())
    })
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// The offset of the parenthesis that closes the one at `open`.
fn closing(text: &[char], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (index, &current) in text.iter().enumerate().skip(open) {
        if current == '(' {
            depth += 1;
        } else if current == ')' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// Each private function that its file never mentions, as detekt's `UnusedPrivateMember` does.
/// Operator functions are left alone, and so are functions with an annotation other than
/// Composable, such as a Preview that tooling calls.
pub(super) fn private_members<'a>(
    scopes: &'a UnitScopes,
    source: &Source,
    _: &Mentions,
) -> Vec<&'a Binding> {
    scopes
        .scopes()
        .iter()
        .filter(|scope| matches!(scope.kind, ScopeKind::Class | ScopeKind::Module))
        .flat_map(|scope| &scope.bindings)
        .filter(|binding| unused_member(binding, source))
        .collect()
}

fn unused_member(binding: &Binding, source: &Source) -> bool {
    let prefix = source.prefix_on_line(binding.declaration);
    binding.kind == BindingKind::Function
        && binding.name != "main"
        && has_word(&prefix, "private")
        && !has_word(&prefix, "operator")
        && !source.annotated_besides(binding.declaration, "Composable")
        && !source.used_elsewhere(&binding.name, binding.declaration)
}

/// Each private class that its file never mentions, as detekt's `UnusedPrivateClass` does.
/// Annotated classes are left alone.
pub(super) fn private_classes<'a>(
    scopes: &'a UnitScopes,
    source: &Source,
    mentions: &Mentions,
) -> Vec<&'a Binding> {
    scopes
        .scopes()
        .iter()
        .flat_map(|scope| &scope.bindings)
        .filter(|binding| {
            binding.kind == BindingKind::Class
                && has_word(&source.prefix_on_line(binding.declaration), "private")
                && !source.annotated(binding.declaration)
                && !source.used_elsewhere(&binding.name, binding.declaration)
                // the word search does not see `$Name` in a string template
                && !mentions.elsewhere(&binding.name, binding.declaration)
        })
        .collect()
}

/// Each private property of a class or a file that its code never mentions again. Annotated
/// properties, `serialVersionUID` and properties that generated code reads are left alone.
pub(super) fn private_properties<'a>(
    scopes: &'a UnitScopes,
    source: &Source,
    mentions: &Mentions,
) -> Vec<&'a Binding> {
    scopes
        .scopes()
        .iter()
        .filter(|scope| matches!(scope.kind, ScopeKind::Class | ScopeKind::Module))
        .flat_map(|scope| &scope.bindings)
        .filter(|binding| unused_property(binding, source, mentions))
        .collect()
}

fn unused_property(binding: &Binding, source: &Source, mentions: &Mentions) -> bool {
    let prefix = source.prefix_on_line(binding.declaration);
    matches!(binding.kind, BindingKind::Variable | BindingKind::Constant)
        && binding.name != "serialVersionUID"
        && has_word(&prefix, "private")
        && (has_word(&prefix, "val") || has_word(&prefix, "var"))
        && !source.annotated(binding.declaration)
        && !mentions.elsewhere(&binding.name, binding.declaration)
        && !mentions.generated_reads(binding.declaration)
}
