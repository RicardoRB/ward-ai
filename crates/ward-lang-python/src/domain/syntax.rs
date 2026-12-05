//! Reads children, names and token text from the syntax tree of a Python file.

use std::collections::HashSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kind of a name node.
pub const NAME: &str = "name";
/// The kind of an expression node.
pub const TEST: &str = "test";

const TEXT: &str = "text";
const DOT: &str = ".";
const BRACKETED_PARTS: usize = 3;

/// Node kinds that only wrap one expression.
static CHAIN: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    HashSet::from([
        "test",
        "or_test",
        "and_test",
        "not_test",
        "comparison",
        "expr",
        "xor_expr",
        "and_expr",
        "shift_expr",
        "arith_expr",
        "term",
        "factor",
        "power",
        "atom_expr",
        "atom",
        "testlist_star_expr",
        "testlist",
        "exprlist",
        "testlist_comp",
        "namedexpr_test",
    ])
});

const LISTS: [&str; 4] = [
    "testlist_star_expr",
    "testlist",
    "exprlist",
    "testlist_comp",
];

/// The direct children of `node` whose kind is `kind`, in source order.
#[must_use]
pub fn children<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    node.children
        .iter()
        .filter(|child| child.kind == kind)
        .collect()
}

/// The text of a token node, or an empty string for a rule node.
#[must_use]
pub fn text(node: &SyntaxNode) -> &str {
    node.fields.get(TEXT).map_or("", String::as_str)
}

/// The token nodes under `node` that carry text, comments excluded, in source order.
#[must_use]
pub fn tokens(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_tokens(node, &mut found);
    found
}

fn collect_tokens<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == "comment" {
        return;
    }
    if node.children.is_empty() {
        if node.fields.contains_key(TEXT) {
            found.push(node);
        }
        return;
    }
    for child in &node.children {
        collect_tokens(child, found);
    }
}

/// The dotted name under `node`: its name tokens joined with dots.
#[must_use]
pub fn dotted_name(node: &SyntaxNode) -> String {
    let parts: Vec<&str> = tokens(node)
        .into_iter()
        .map(text)
        .filter(|part| *part != DOT)
        .collect();
    parts.join(DOT)
}

/// The index of the first node among `parts` whose text is `word`.
#[must_use]
pub fn index_of(parts: &[SyntaxNode], word: &str) -> Option<usize> {
    parts.iter().position(|part| text(part) == word)
}

/// Whether `atom` is a parenthesized or bracketed expression: three parts, the first `(` or `[`.
#[must_use]
pub fn is_bracketed(atom: &SyntaxNode) -> bool {
    let open = atom.children.first().map_or("", text);
    atom.kind == "atom" && atom.children.len() == BRACKETED_PARTS && (open == "(" || open == "[")
}

/// `node` with the single-child expression levels above it removed.
#[must_use]
pub fn unwrap(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while CHAIN.contains(current.kind.as_str()) && current.children.len() == 1 {
        current = &current.children[0];
    }
    current
}

/// The name node `node` stands for, when it is only a name.
#[must_use]
pub fn plain_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = unwrap(node);
    (inner.kind == NAME).then_some(inner)
}

/// Whether `node` is a comma-separated list of expressions.
#[must_use]
pub fn is_list(node: &SyntaxNode) -> bool {
    LISTS.contains(&node.kind.as_str())
}

/// The elements of a list node, commas left out.
#[must_use]
pub fn elements(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|child| text(child) != ",")
        .collect()
}

/// The identifier a name node spells.
#[must_use]
pub fn identifier(name: &SyntaxNode) -> String {
    dotted_name(name)
}

/// The number of parts of a binary construct such as `target = value`.
pub const THREE_PARTS: usize = 3;

/// Whether `node` is a token (no children) that spells `word`.
#[must_use]
pub fn is_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.is_empty() && text(node) == word
}

/// The index of the first token among `parts` that spells `word`.
#[must_use]
pub fn index_of_token(parts: &[SyntaxNode], word: &str) -> Option<usize> {
    parts.iter().position(|part| is_token(part, word))
}

/// The text of the first token under `node`, empty when there is none.
#[must_use]
pub fn first_text(node: &SyntaxNode) -> String {
    tokens(node)
        .first()
        .map_or_else(String::new, |t| text(t).to_owned())
}

/// The first node of kind `kind` in `node` or below it, in source order.
#[must_use]
pub fn first_of_kind<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| first_of_kind(child, kind))
}

/// The texts of the tokens under `node`.
#[must_use]
pub fn words(node: &SyntaxNode) -> Vec<String> {
    tokens(node)
        .into_iter()
        .map(|t| text(t).to_owned())
        .collect()
}

/// Whether `word` is an ASCII identifier: a letter or `_`, then letters, digits or `_`.
#[must_use]
pub fn is_identifier(word: &str) -> bool {
    let mut chars = word.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The statements of a block or file, the sequence levels and one-child wrappers removed.
#[must_use]
pub fn leaves(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_leaves(node, &mut found);
    found
}

const SEQUENCES: [&str; 4] = ["file_input", "block", "stmt", "simple_stmts"];
const WRAPPERS: [&str; 6] = [
    "simple_stmt",
    "small_stmt",
    "flow_stmt",
    "import_stmt",
    "compound_stmt",
    "async_stmt",
];

fn collect_leaves<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let parts: Vec<&SyntaxNode> = node
        .children
        .iter()
        .filter(|child| !child.children.is_empty())
        .collect();
    if SEQUENCES.contains(&node.kind.as_str()) {
        for part in parts {
            collect_leaves(part, found);
        }
    } else if WRAPPERS.contains(&node.kind.as_str()) && parts.len() == 1 {
        collect_leaves(parts[0], found);
    } else {
        found.push(node);
    }
}
