//! `Mutex<bool>` beside a `Condvar`, which waits on a mutex and has no atomic form.
use crate::domain::trees::{all, leaf, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DECLARATIONS: [&str; 5] = ["struct_", "function_", "enumeration", "typeAlias", "staticItem"];

/// The path segments of the declarations of the file that name a `Condvar`.
pub fn beside_condvar(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if DECLARATIONS.contains(&node.kind.as_str()) && names_condvar(node) {
        found.extend(all(node, "typePathSegment").iter().map(|segment| segment.span));
        return;
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn names_condvar(node: &SyntaxNode) -> bool {
    leaf(node, "NON_KEYWORD_IDENTIFIER").is_some()
        && all(node, "identifier").iter().any(|name| text(name) == "Condvar")
}
