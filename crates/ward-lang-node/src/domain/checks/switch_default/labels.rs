//! The value a `case` label or a literal type stands for, as a key that two spellings share.

use crate::domain::checks::written::syntax::{joined, unwrap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::leaf_text;

/// The key of a label: a literal, `undefined`, or a member `m:Owner.Name`. None for a label whose
/// value the syntax does not say, such as a constant or a call.
pub(super) fn key(label: &SyntaxNode) -> Option<String> {
    let label = unwrap(label);
    match label.children.as_slice() {
        [] => literal(leaf_text(label)),
        [sign, number] if leaf_text(sign) == "-" => literal(&format!("-{}", joined(number))),
        [_, dot, name] if dot.kind == "'.'" => Some(member(&format!("{}.{}", joined(&label.children[0]), joined(name)))),
        _ if label.kind == "templateStringLiteral" => literal(&joined(label)),
        _ => None,
    }
}

/// The key of the member `text`, written as `Owner.Name` with any qualifiers before.
pub(super) fn member(text: &str) -> String {
    let mut parts = text.rsplit('.');
    let name = parts.next().unwrap_or_default();
    let owner = parts.next().unwrap_or_default();
    format!("m:{owner}.{name}")
}

/// The key of the text of a literal, none for any other text.
pub(super) fn literal(text: &str) -> Option<String> {
    if let Some(quote @ ('"' | '\'' | '`')) = text.chars().next() {
        let inner = text.get(1..)?.strip_suffix(quote)?;
        return (!(quote == '`' && inner.contains("${"))).then(|| format!("s:{inner}"));
    }
    match text {
        "true" | "false" => Some(format!("b:{text}")),
        "null" | "undefined" => Some(text.to_owned()),
        _ if is_number(text) => Some(format!("n:{}", text.replace('_', ""))),
        _ => None,
    }
}

fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    crate::domain::types::starts_number(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_spellings_of_a_value_share_one_key() {
        assert_eq!(literal("'a'"), literal("\"a\""));
        assert_eq!(literal("`a`"), literal("'a'"));
        assert_eq!(literal("1_000"), literal("1000"));
        assert_eq!(member("ns.Color.Red"), "m:Color.Red");
        assert_eq!(literal("`a${b}`"), None);
        assert_eq!(literal("name"), None);
    }
}
