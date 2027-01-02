//! `single-character-string-argument`: `text.Contains("a")`, `builder.Append("a")` and the like,
//! where the overload that takes a `char` does the same work faster. The receiver must be a known
//! `string` or `StringBuilder`, because a collection of strings, a dictionary or a class of the
//! project has methods of these names whose argument is a string by meaning.
//!
//! `Contains`, `StartsWith` and `EndsWith` take a `char` only from .NET Core 3.0 and
//! `netstandard2.1`, so they are reported only when every target of the project has them; `IndexOf`,
//! `LastIndexOf` and `Append` take one everywhere.

use super::library::{MemberCall, conditional_calls, core, is_type, member_calls, type_of};
use super::project::core3_or_later;
use crate::domain::query::{path_to, translated};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("single-character-string-argument", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name", "argument_value"];
const STRING: &str = "System.String";
const BUILDER: &str = "System.Text.StringBuilder";
/// The hex digits that write one UTF-16 code unit: `\u` takes exactly these, `\x` at most these.
const CODE_UNIT_HEX_DIGITS: usize = 4;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .chain(conditional_calls(root))
        .filter(|call| one_argument_of_one_character(call) && takes_a_char(call, types))
        // A provider translates `string.Contains`, and may not know the `char` overload.
        .filter(|call| !translated(&path_to(root, &call.node.span), types))
        .map(|call| call.node.span)
        .collect()
}

fn one_argument_of_one_character(call: &MemberCall<'_>) -> bool {
    matches!(call.args.as_slice(), [argument] if is_one_character(argument))
}

/// Whether the method of this name on the receiver's type has an overload that takes a `char`.
fn takes_a_char(call: &MemberCall<'_>, types: &UnitTypeFacts) -> bool {
    let receiver = type_of(types, call.receiver);
    match call.name.as_str() {
        "Append" => is_type(receiver, BUILDER),
        "IndexOf" | "LastIndexOf" => is_type(receiver, STRING),
        "Contains" | "StartsWith" | "EndsWith" => is_type(receiver, STRING) && core3_or_later(types),
        _ => false,
    }
}

/// Whether the expression is a plain string literal that holds one UTF-16 code unit.
fn is_one_character(node: &SyntaxNode) -> bool {
    let inner = core(node);
    if inner.kind != "literal" {
        return false;
    }
    let written = text(inner);
    written.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).is_some_and(one_code_unit)
}

fn one_code_unit(body: &str) -> bool {
    match body.strip_prefix('\\') {
        Some(escape) => single_escape(escape),
        None => {
            let mut chars = body.chars();
            matches!((chars.next(), chars.next()), (Some(only), None) if only != '"' && only.len_utf16() == 1)
        }
    }
}

/// Whether what follows a backslash is one escape of one code unit.
fn single_escape(escape: &str) -> bool {
    let hex = |digits: &str| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_hexdigit());
    match escape.strip_prefix('u') {
        Some(digits) => digits.len() == CODE_UNIT_HEX_DIGITS && hex(digits),
        None => match escape.strip_prefix('x') {
            Some(digits) => digits.len() <= CODE_UNIT_HEX_DIGITS && hex(digits),
            None => matches!(escape, "'" | "\"" | "\\" | "0" | "a" | "b" | "e" | "f" | "n" | "r" | "t" | "v"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::one_code_unit;

    #[test]
    fn a_literal_of_one_code_unit_is_one_character_or_one_escape_of_it() {
        for body in ["a", " ", "é", "\\t", "\\\\", "\\\"", "\\u0041", "\\x41", "\\x9"] {
            assert!(one_code_unit(body), "{body}");
        }
        for body in ["", "ab", "\\tx", "\\u41", "\\U0001F600", "😀", "\\x12345", "\\q"] {
            assert!(!one_code_unit(body), "{body}");
        }
    }
}
