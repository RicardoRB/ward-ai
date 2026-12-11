//! The request parameters that a `.param(name, callback)` callback of the file rewrites.

use super::shapes::is_member;
use crate::domain::syntax::{parts, text};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

static COERCION: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("\\b(?:Number|parseInt|parseFloat)\\(").expect("the coercion pattern"));
static WRITE: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("\\.params\\.([A-Za-z_$][\\w$]*)\\s*=[^=]").expect("the write pattern"));

/// The names `n` such that a `.param(...)` call has a callback that converts a value with Number,
/// parseInt or parseFloat and assigns `.params.n`, each with the span of the function around that
/// call: handlers in that function read `n` after the conversion. shortcut: handlers are matched
/// by the enclosing function, not by the router they are registered on.
pub(super) fn rewritten_params(tree: &SyntaxNode) -> Vec<(Span, String)> {
    let mut names = Vec::new();
    collect(tree, tree.span, &mut names);
    names
}

const FUNCTIONS: [&str; 4] = ["functionDeclaration", "anonymousFunction", "arrowFunctionDeclaration", "methodDefinition"];

fn collect(node: &SyntaxNode, scope: Span, names: &mut Vec<(Span, String)>) {
    if node.kind == "singleExpression" {
        let inner = parts(node);
        if inner.len() == 2 && inner[1].kind == "arguments" {
            let callee = parts(inner[0]);
            if is_member(&callee) && text(callee[callee.len() - 1]) == "param" {
                let call = text(inner[1]);
                if COERCION.is_match(&call) {
                    names.extend(WRITE.captures_all(&call).iter().map(|found| (scope, found.text(1).to_owned())));
                }
            }
        }
    }
    let inside = if FUNCTIONS.contains(&node.kind.as_str()) { node.span } else { scope };
    for child in &node.children {
        collect(child, inside, names);
    }
}
