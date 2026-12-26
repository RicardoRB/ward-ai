//! The tree helpers of the Swift flow lowering, as `SwiftFlowSyntax` gives them.

pub use crate::domain::checks::trees::{child, children};
use ward_analysis_api::domain::ir::{ControlFlowBuilder, Span, SyntaxNode};

/// The nodes that are bodies of their own, left out of the body that holds them.
pub const OTHER_BODIES: [&str; 10] = [
    "function_declaration",
    "initializer_declaration",
    "deinitializer_declaration",
    "class_declaration",
    "struct_declaration",
    "extension_declaration",
    "protocol_declaration",
    "enum_declaration",
    "union_style_enum",
    "raw_value_style_enum",
];

/// The tokens of `node` joined without spaces.
pub fn text(node: &SyntaxNode) -> String {
    crate::domain::checks::trees::compact(node)
}

/// The text of `node`, without the generic arguments of a name: `Box` for `Box<Int>`.
pub fn plain_text(node: &SyntaxNode) -> String {
    match node.children.as_slice() {
        [only] => plain_text(only),
        [name, arguments] if arguments.kind == "generic_argument_clause" => text(name),
        _ => text(node),
    }
}

/// `node` or its first descendant of kind `kind`.
pub fn find<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, kind))
}

/// The statements of a block, nested statement lists flattened.
pub fn statements(block: Option<&SyntaxNode>) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    if let Some(block) = block {
        collect(block, &mut found);
    }
    found
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for c in &node.children {
        if c.kind == "statement" {
            found.push(c);
        } else {
            collect(c, found);
        }
    }
}

/// Adds `node` as a step that throws when it calls or tries.
pub fn step(flow: &mut ControlFlowBuilder, node: &SyntaxNode) {
    flow.add(node.clone(), may_throw(node));
}

/// The span from the start of `from` to the end of `to`.
pub fn between(from: &Span, to: &Span) -> Span {
    Span::new(from.start_line(), from.start_column(), to.end_line(), to.end_column(), from.start_offset(), to.end_offset())
        .unwrap_or(*from)
}

/// Whether `node` holds a call or a `try` outside a nested body.
pub fn may_throw(node: &SyntaxNode) -> bool {
    !OTHER_BODIES.contains(&node.kind.as_str())
        && (node.kind == "function_call_argument_clause"
            || node.kind == "try_operator"
            || node.children.iter().any(may_throw))
}

/// Whether `text` is a capitalized name, as `[A-Z]\w*` matches it.
pub fn is_type_name(text: &str) -> bool {
    text.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && is_word(text)
}

/// Whether `text` is a plain name, as `[A-Za-z_]\w*` matches it.
pub fn is_plain(text: &str) -> bool {
    text.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && is_word(text)
}

fn is_word(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
