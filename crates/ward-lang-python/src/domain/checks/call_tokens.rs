//! Checks that read a call's tokens, so text inside a string literal is never taken for code.
use super::helpers::of_kinds;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

fn tokens(node: &SyntaxNode) -> Vec<String> {
    leaves(node).into_iter().map(text).collect()
}

/// A `subprocess.run(...)` whose own arguments name no `check`; `**options` may carry it.
#[must_use]
pub fn subprocess_run_check(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            let words = tokens(visit.node);
            words.starts_with(&["subprocess".into(), ".".into(), "run".into(), "(".into()])
                && !names_check(&words[4..])
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn names_check(arguments: &[String]) -> bool {
    let mut depth = 1_usize;
    for (at, word) in arguments.iter().enumerate() {
        match word.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return false;
                }
            }
            "check" | "**" if depth == 1 => {
                let argument_start = at == 0 || arguments[at - 1] == ",";
                let keyword = arguments.get(at + 1).is_some_and(|next| next == "=");
                if word == "**" || (argument_start && keyword) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
