//! An `if` or `elif` on `sys.version_info` whose answer the project's target version already
//! fixes (#1233). Each place names the target version from which it is decided, so the gate that
//! knows the project's version keeps the place only when the project reaches it.
use super::helpers::{is_token, of_kinds, unwrap_any};
use super::support::Hit;
use crate::domain::syntax::words;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// The encoding of a Python 3 version: `300` plus its minor version.
const PYTHON_3_BASE: u32 = 300;

/// The Python 3 minor version a comparison of `sys.version_info` with a tuple `(3, minor)` is
/// decided from: `sys.version_info >= (3, 8)` holds on every interpreter of 3.8 or later, and
/// `< (3, 8)` fails on all of them. The tuple must have exactly two integers, since a longer one
/// splits one minor version, and the version of the tuple must be 3.
fn decided_from(words: &[String]) -> Option<u32> {
    let text: Vec<&str> = words.iter().map(String::as_str).collect();
    match text.as_slice() {
        ["sys", ".", "version_info", op, "(", "3", ",", minor, ")"] if is_order(op) => minor.parse::<u32>().ok().map(|minor| PYTHON_3_BASE + minor),
        ["sys", ".", "version_info", "[", "0", "]", "<" | ">=" | "==" | "!=", "3"] => Some(PYTHON_3_BASE),
        _ => None,
    }
}

fn is_order(operator: &str) -> bool {
    matches!(operator, "<" | "<=" | ">" | ">=")
}

/// Each `if` or `elif` test that compares `sys.version_info` with a two-number tuple.
#[must_use]
pub fn outdated_version_block(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .flat_map(|visit| {
            let kids = &visit.node.children;
            kids.iter()
                .enumerate()
                .filter(|(_, kid)| is_token(kid, "if") || is_token(kid, "elif"))
                .filter_map(|(at, _)| kids.get(at + 1))
                .map(unwrap_any)
                .filter(|test| test.kind == "comparison")
                .filter_map(|test| decided_from(&words(test)).map(|version| Hit::at(test.span).needing_target(version)))
                .collect::<Vec<_>>()
        })
        .collect()
}
