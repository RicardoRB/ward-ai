//! Names listed in `__all__` and `__slots__` in order, and a generator that returns a value.
use super::bodies::own_scope;
use super::helpers::{bare_name, of_kinds};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The names of a list or tuple that holds only plain string literals, or `None` for any other
/// value.
fn string_entries(value: &SyntaxNode) -> Option<Vec<String>> {
    let tokens: Vec<String> = leaves(value).into_iter().map(text).collect();
    let (open, rest) = tokens.split_first()?;
    let (close, inner) = rest.split_last()?;
    if !matches!((open.as_str(), close.as_str()), ("[", "]") | ("(", ")")) {
        return None;
    }
    let mut entries = Vec::new();
    for (at, token) in inner.iter().enumerate() {
        if at % 2 == 1 {
            if token != "," {
                return None;
            }
            continue;
        }
        let quote = token.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let name = token.strip_prefix(quote)?.strip_suffix(quote)?;
        if name.contains(quote) || name.contains('\\') {
            return None;
        }
        entries.push(name.to_owned());
    }
    Some(entries)
}

/// Constants first, then classes, then the other names, each group in plain order.
fn grouped_key(name: &str) -> (u8, String) {
    let constant = name.len() > 1 && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let class = name.chars().next().is_some_and(char::is_uppercase);
    (if constant { 0 } else if class { 1 } else { 2 }, name.to_owned())
}

fn plain_key(name: &str) -> (u8, String) {
    (0, name.to_owned())
}

/// Each statement `target = [...]` (or `+=` when `appending`) whose string entries are out of the
/// order of `key`.
fn unsorted_list(root: &SyntaxNode, target_name: &str, appending: bool, key: fn(&str) -> (u8, String)) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| {
            let [target, operator, value] = v.node.children.as_slice() else { return false };
            let operator = text(operator);
            bare_name(target).as_deref() == Some(target_name)
                && (operator == "=" || (appending && operator == "+="))
                && string_entries(value).is_some_and(|entries| entries.windows(2).any(|pair| key(&pair[0]) > key(&pair[1])))
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `__all__` that lists its names out of order.
#[must_use]
pub fn unsorted_dunder_all(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    unsorted_list(root, "__all__", true, grouped_key)
}

/// `__slots__` that lists its names out of order.
#[must_use]
pub fn unsorted_dunder_slots(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    unsorted_list(root, "__slots__", false, plain_key)
}

/// A `return value` in a function that also yields, outside an async function.
#[must_use]
pub fn return_in_generator(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| !v.ancestors.last().is_some_and(|a| a.kind == "async_stmt"))
        .filter(|v| !own_scope(v.node, &["yield_expr", "yield_stmt"]).is_empty())
        .flat_map(|v| {
            own_scope(v.node, &["return_stmt"])
                .into_iter()
                .filter(|r| r.children.get(1).is_some_and(|value| text(value) != "None"))
                .map(|r| Hit::at(r.span))
                .collect::<Vec<_>>()
        })
        .collect()
}
