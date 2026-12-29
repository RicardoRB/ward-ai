//! The names that a string literal gives to a loader, which resolves a function or an attribute
//! by name at run time: the whole literal is a name or a path (`make_worker`, `pkg.mod:make`),
//! with or without the parentheses of a call. And the attributes that a literal spells as
//! `self.<name>`, such as a query text that is evaluated against the object.

use crate::domain::fstring::is_f_string;
use crate::domain::syntax::{children, dotted_name, is_identifier, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Marks, among the used names, a name that only a string literal spells. Only the unused
/// function and attribute rules read it.
const STRING_PREFIX: &str = "string:";
/// Marks, among the used names, an attribute that a string literal spells as `self.<name>`. Only
/// the unused attribute rule reads it.
const SELF_PREFIX: &str = "self-string:";
const SELF_DOT: &str = "self.";
/// The letters that follow a backslash in an escape that ends a word, as `\nself.name`.
const BLANK_ESCAPES: [char; 3] = ['n', 'r', 't'];
/// The node kinds whose sole child being a string makes the string a statement, such as a
/// docstring, which names nothing.
const STATEMENTS: [&str; 3] = ["simple_stmts", "simple_stmt", "stmt"];

/// The `string:` and `self-string:` entries of the module `tree`.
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
        names.extend(self_names(text(node)).map(|name| format!("{SELF_PREFIX}{name}")));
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

/// Every `<name>` that the string literal `literal` spells as a whole `self.<name>`; a token that
/// is no string gives none.
fn self_names(literal: &str) -> impl Iterator<Item = &str> {
    let quoted = literal.trim_start_matches(|c: char| c.is_ascii_alphabetic()).starts_with(['"', '\'']);
    let content = if quoted { literal } else { "" };
    content.match_indices(SELF_DOT).filter(|(at, _)| starts_a_word(&content[..*at])).filter_map(|(at, _)| {
        let rest = &content[at + SELF_DOT.len()..];
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        is_identifier(&rest[..end]).then(|| &rest[..end])
    })
}

/// Whether a word that follows `before` is neither the end of a longer one nor a member.
fn starts_a_word(before: &str) -> bool {
    let mut last = before.chars().rev();
    match (last.next(), last.next()) {
        (Some(letter), Some('\\')) if BLANK_ESCAPES.contains(&letter) => true,
        (Some(previous), _) => !(previous.is_alphanumeric() || matches!(previous, '_' | '.')),
        (None, _) => true,
    }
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
    use super::{loaded_name, self_names};

    #[test]
    fn a_literal_gives_every_whole_self_attribute_it_spells() {
        let found: Vec<&str> = self_names(r#""a > self.start and a < self.stop.x\nself.next (self.last)""#).collect();
        assert_eq!(found, ["start", "stop", "next", "last"]);
        for literal in ["\"myself.a\"", "\"x.self.a\"", "\"_self.a\"", "\"self. a\"", "\"self.1\"", "# self.a", "name"] {
            assert_eq!(self_names(literal).count(), 0, "{literal}");
        }
    }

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
