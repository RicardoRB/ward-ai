//! The names that a string literal gives to a loader, which resolves a function or an attribute
//! by name at run time: the whole literal is a name or a path (`make_worker`, `pkg.mod:make`),
//! with or without the parentheses of a call.

use crate::domain::fstring::is_f_string;
use crate::domain::syntax::{children, dotted_name, is_identifier, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Marks, among the used names, a name that only a string literal spells. Only the unused
/// function and attribute rules read it.
const STRING_PREFIX: &str = "string:";
/// The node kinds whose sole child being a string makes the string a statement, such as a
/// docstring, which names nothing.
const STATEMENTS: [&str; 3] = ["simple_stmts", "simple_stmt", "stmt"];

/// The `string:` entries of the module `tree`.
pub(super) fn loader_names(tree: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    collect(tree, &mut Vec::new(), &mut names);
    names
}

/// `inside` holds the names of the functions around `node`: a string in a function's own body does
/// not use it.
fn collect(node: &SyntaxNode, inside: &mut Vec<String>, names: &mut BTreeSet<String>) {
    if node.children.is_empty() {
        if let Some(name) = loaded_name(text(node)).filter(|name| !inside.iter().any(|own| own == name)) {
            names.insert(format!("{STRING_PREFIX}{name}"));
        }
        return;
    }
    if is_string_statement(node) {
        return;
    }
    let function = (node.kind == "funcdef").then(|| children(node, "name").into_iter().next()).flatten();
    if let Some(name) = function {
        inside.push(dotted_name(name));
    }
    node.children.iter().for_each(|child| collect(child, inside, names));
    if function.is_some() {
        inside.pop();
    }
}

fn is_string_statement(node: &SyntaxNode) -> bool {
    if !STATEMENTS.contains(&node.kind.as_str()) {
        return false;
    }
    let mut leaf = node;
    // A statement ends in a newline token; the expression is its first child.
    while let Some(first) = leaf.children.first() {
        leaf = first;
    }
    let value = text(leaf);
    value.ends_with(['"', '\'']) && node.children.iter().filter(|c| !text(c).trim().is_empty() || !c.children.is_empty()).count() == 1
}

/// The name a plain string literal gives to a loader, if its whole content is one.
fn loaded_name(literal: &str) -> Option<&str> {
    if is_f_string(literal) {
        return None;
    }
    let unprefixed = literal.trim_start_matches(['r', 'R', 'u', 'U', 'b', 'B']);
    let quote = unprefixed.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let content = unprefixed.trim_start_matches(quote).strip_suffix(quote)?.trim_end_matches(quote).trim();
    let path_end = content.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':'))).unwrap_or(content.len());
    let (path, call) = content.split_at(path_end);
    let parts: Vec<&str> = path.split(['.', ':']).collect();
    let named = parts.iter().all(|part| is_identifier(part)) && (call.trim().is_empty() || is_call(call.trim_start()));
    named.then(|| parts.last().copied()).flatten()
}

/// Whether `text` is one pair of parentheses with anything between them, as `("a", "b")`.
fn is_call(text: &str) -> bool {
    let mut depth = 0_usize;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 1 => return at == text.len() - 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => return false,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::loaded_name;

    #[test]
    fn a_literal_that_is_a_name_a_path_or_a_call_of_one_gives_the_name() {
        for literal in ["\"make_worker\"", "'make_worker(\"a\", \"b\")'", "\"pkg.mod:make_worker()\"", "\" make_worker () \"", "r\"pkg.make_worker\""] {
            assert_eq!(loaded_name(literal), Some("make_worker"), "{literal}");
        }
    }

    #[test]
    fn prose_paths_and_broken_calls_give_no_name() {
        for literal in ["\"call make_worker first\"", "\"a/make_worker\"", "\"make_worker(\"", "\"make_worker() now\"", "f\"make_worker\"", "\"make_worker-2\"", "\"\""] {
            assert_eq!(loaded_name(literal), None, "{literal}");
        }
    }
}
