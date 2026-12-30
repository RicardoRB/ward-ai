//! Working on the compact text of a written type.

use crate::domain::checks::type_text::{is_function_type, split_outer};
use ward_analysis_api::domain::types::TypeRef;

/// The members of a union, without the empty one a leading `|` leaves.
pub(crate) fn members(ty: &str) -> Vec<&str> {
    split_outer(ty, '|').into_iter().filter(|member| !member.is_empty()).collect()
}

/// The union of `types`, each member once, in the order first seen. A function type that is one of
/// several members stands in parentheses.
pub(super) fn union<'a>(types: impl IntoIterator<Item = &'a str>) -> String {
    let mut all: Vec<&str> = Vec::new();
    for member in types.into_iter().flat_map(members) {
        if !all.contains(&member) {
            all.push(member);
        }
    }
    let grouped = |member: &str| if is_function_type(member) { format!("({member})") } else { member.to_owned() };
    match all[..] {
        [only] => only.to_owned(),
        _ => all.into_iter().map(grouped).collect::<Vec<_>>().join("|"),
    }
}

/// `ty` without `null` and `undefined`, none when nothing is left.
pub(super) fn without_nullish(ty: &str) -> Option<String> {
    let kept: Vec<&str> = members(ty).into_iter().filter(|member| !matches!(*member, "null" | "undefined")).collect();
    (!kept.is_empty()).then(|| kept.join("|"))
}

/// The array of `element`.
pub(crate) fn array_of(element: &str) -> String {
    let grouped = members(element).len() > 1
        || is_function_type(element)
        || ["readonly ", "keyof ", "typeof "].iter().any(|prefix| element.starts_with(prefix));
    if grouped { format!("({element})[]") } else { format!("{element}[]") }
}

/// The text of a type fact, in the form the file writes a type.
pub(crate) fn text_of(ty: &TypeRef) -> String {
    (0..ty.array_depth).fold(ty.name.clone(), |element, _| array_of(&element))
}

/// The element type of an array type: `E[]`, `readonly E[]`, `Array<E>` or `ReadonlyArray<E>`.
pub(crate) fn element_of(ty: &str) -> Option<String> {
    let [only] = members(ty)[..] else { return None };
    let only = only.strip_prefix("readonly ").unwrap_or(only);
    if let Some(element) = only.strip_suffix("[]") {
        return Some(ungrouped(element).to_owned());
    }
    argument_of(only, "Array").or_else(|| argument_of(only, "ReadonlyArray"))
}

/// The element type of a set type: `Set<E>` or `ReadonlySet<E>`.
pub(super) fn set_element_of(ty: &str) -> Option<String> {
    argument_of(ty, "Set").or_else(|| argument_of(ty, "ReadonlySet"))
}

/// The only type argument of `name<...>`.
pub(super) fn argument_of(ty: &str, name: &str) -> Option<String> {
    let inner = ty.strip_prefix(name)?.strip_prefix('<')?.strip_suffix('>')?;
    let [only] = split_outer(inner, ',')[..] else { return None };
    (!only.is_empty()).then(|| only.to_owned())
}

/// `ty` without the parentheses around the whole of it.
pub(crate) fn ungrouped(ty: &str) -> &str {
    ty.strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .filter(|inner| !is_function_type(ty) && balanced(inner))
        .unwrap_or(ty)
}

fn balanced(ty: &str) -> bool {
    ty.chars()
        .try_fold(0_i32, |depth, c| match c {
            '(' => Some(depth + 1),
            ')' => (depth > 0).then(|| depth - 1),
            _ => Some(depth),
        })
        == Some(0)
}

/// The type a literal type is a value of, or the type itself: `"a"` is a `string`.
pub(super) fn widened(member: &str) -> &str {
    match member.chars().next() {
        Some('"' | '\'' | '`') => "string",
        Some(first) if first.is_ascii_digit() && member.ends_with('n') => "bigint",
        Some(first) if first.is_ascii_digit() => "number",
        _ if matches!(member, "true" | "false") => "boolean",
        _ => member,
    }
}
