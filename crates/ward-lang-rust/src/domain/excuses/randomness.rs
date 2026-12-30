//! A random number that only names a file which is then created exclusively: whoever guesses the name makes the
//! creation fail and gets nothing.
use super::{Place, at_places, place};
use crate::domain::trees::{all, leaves, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

pub fn insecure_random(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let function = above.iter().rev().find(|one| one.kind == "function_");
        if function.is_some_and(|function| names_a_new_file(node, function)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// How far before the name of the file the `join` of `join(&name)` is.
const BORROWED_JOIN: usize = 3;

/// Whether `node` is pushed to a text whose only use is to make the path of a file that the function opens with
/// `create_new(true)`.
fn names_a_new_file(node: &SyntaxNode, function: &SyntaxNode) -> bool {
    let mut all_leaves = Vec::new();
    leaves(function, &mut all_leaves);
    let tokens: Vec<(usize, String)> =
        all_leaves.into_iter().map(|leaf| (leaf.span.start_offset(), text(leaf))).collect();
    let Some(start) = tokens.iter().position(|(at, _)| *at == node.span.start_offset()) else { return false };
    let [.., (_, built), (_, dot), (_, push), (_, open)] = &tokens[..start] else { return false };
    if dot != "." || push != "push" || open != "(" {
        return false;
    }
    let Some(path) = only_joined(function, built) else { return false };
    opened_as_new(function, &path)
}

/// The name of the path that `built` is joined into, when the text is used for nothing else.
fn only_joined(function: &SyntaxNode, built: &str) -> Option<String> {
    let mut found = Vec::new();
    leaves(function, &mut found);
    let tokens: Vec<String> = found.into_iter().map(text).collect();
    let mut path = None;
    for (at, token) in tokens.iter().enumerate() {
        if token != built {
            continue;
        }
        let before = |back: usize| at.checked_sub(back).map_or("", |i| tokens[i].as_str());
        let after = |ahead: usize| tokens.get(at + ahead).map_or("", String::as_str);
        let declared = matches!(before(1), "let" | "mut");
        let grown = after(1) == "." && matches!(after(2), "push" | "push_str" | "len");
        let joined = before(1) == "(" && before(2) == "join" || before(1) == "&" && before(BORROWED_JOIN) == "join";
        if joined && after(1) == ")" {
            path = let_of(function, at_join(&tokens, at));
        } else if !declared && !grown {
            return None;
        }
    }
    path
}

/// The tokens before the `.join(` that takes the token at `at`.
fn at_join(tokens: &[String], at: usize) -> usize {
    tokens[..at].iter().rposition(|one| one == "let").unwrap_or(0)
}

/// The name that the `let` whose keyword is the leaf at `keyword` binds.
fn let_of(function: &SyntaxNode, keyword: usize) -> Option<String> {
    let mut found = Vec::new();
    leaves(function, &mut found);
    let mut after = found.into_iter().skip(keyword + 1).map(text);
    after.next().filter(|one| one != "mut").or_else(|| after.next())
}

/// Whether the function opens `path` with `create_new(true)`.
fn opened_as_new(function: &SyntaxNode, path: &str) -> bool {
    all(function, "expression").into_iter().any(|call| {
        let written = text(call);
        written.contains(".create_new(true)")
            && [format!(".open(&{path})"), format!(".open({path})")].iter().any(|open| written.contains(open.as_str()))
    })
}
