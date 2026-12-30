//! The type of a literal, as 0.12.x `Literals` reads it: a string or number literal keeps its value,
//! and widening turns it into `string`, `number` or `boolean`.

use super::model::TsType;
use super::tree::{leaves, unquote};
use ward_analysis_api::domain::ir::SyntaxNode;

pub const NUMBER: &str = "number";
pub const STRING: &str = "string";
pub const BOOLEAN: &str = "boolean";

/// The type of `literal`, none for a template with substitutions.
pub fn of(literal: &SyntaxNode) -> Option<TsType> {
    let tokens = leaves(literal);
    if tokens.len() != 1 {
        return tokens.first().is_some_and(|first| first.starts_with('`')).then(|| TsType::named(STRING));
    }
    let token = &tokens[0];
    if token.starts_with('"') || token.starts_with('\'') {
        return Some(TsType::named(format!("\"{}\"", unquote(token))));
    }
    Some(match token.as_str() {
        "true" | "false" | "null" => TsType::named(token.clone()),
        _ if token.starts_with('/') => TsType::named("RegExp"),
        _ if (token.ends_with('n') && !token.starts_with("0x")) || literal.kind == "bigintLiteral" => TsType::named("bigint"),
        _ => TsType::named(token.clone()),
    })
}

/// Whether `text` starts like a number literal: a digit, or a `.` and a digit (`.5`).
pub(crate) fn starts_number(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_ascii_digit() => true,
        Some('.') => chars.next().is_some_and(|second| second.is_ascii_digit()),
        _ => false,
    }
}

/// `ty` with its literal types widened.
pub fn widen(ty: TsType) -> TsType {
    match ty {
        TsType::Named(name, args, reference) if args.is_empty() => widen_name(name, reference),
        TsType::Union(parts) => TsType::Union(parts.into_iter().map(widen).collect()),
        other => other,
    }
}

/// The result of a function that returns values of the types `returned` and nothing else: as the
/// compiler does, a choice of two or more literals of one type keeps them, and every other result
/// is widened.
pub fn inferred_result(returned: &[TsType]) -> TsType {
    let members: Vec<&TsType> = returned.iter().flat_map(|ty| if let TsType::Union(parts) = ty { parts.iter().collect() } else { vec![ty] }).collect();
    let keep = is_choice_of_literals(&members);
    let mut distinct: Vec<TsType> = Vec::new();
    for ty in members {
        let ty = if keep { ty.clone() } else { widen(ty.clone()) };
        if !distinct.iter().any(|seen| seen.print() == ty.print()) {
            distinct.push(ty);
        }
    }
    if distinct.len() == 1 { distinct.remove(0) } else { TsType::Union(distinct) }
}

/// Whether `members` are two or more different literals of one type, `null` and `undefined` aside.
fn is_choice_of_literals(members: &[&TsType]) -> bool {
    let mut base: Option<String> = None;
    let one_type = members.iter().all(|ty| {
        let Some(name) = ty.name() else { return false };
        if matches!(name, "null" | "undefined") {
            return true;
        }
        let widened = widen((*ty).clone()).print();
        widened != name && *base.get_or_insert_with(|| widened.clone()) == widened
    });
    one_type && members.windows(2).any(|pair| pair[0].print() != pair[1].print())
}

fn widen_name(name: String, reference: Option<std::sync::Arc<super::program::NameRef>>) -> TsType {
    if name.starts_with('"') {
        return TsType::named(STRING);
    }
    if name == "true" || name == "false" {
        return TsType::named(BOOLEAN);
    }
    let number = starts_number(name.strip_prefix('-').unwrap_or(&name)) || name.starts_with('-');
    if number { TsType::named(NUMBER) } else { TsType::Named(name, Vec::new(), reference) }
}
