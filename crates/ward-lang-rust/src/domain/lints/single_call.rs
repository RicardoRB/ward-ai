//! Private functions that the file calls from one place. The scan is limited to free functions without visibility in
//! a file that loads no module from another file, because only then every use of a private function is in this file.
use super::Found;
use crate::domain::test_code;
use crate::domain::trees::{child, children, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Attributes that a function may carry and still be a plain private function.
const PLAIN_ATTRIBUTES: [&str; 4] = ["inline", "must_use", "cold", "doc"];

/// A private function of a file that the file calls from one place.
pub(crate) fn single_call_fn(root: &SyntaxNode) -> Vec<Found> {
    if loads_files(root) {
        return Vec::new();
    }
    let mut found = Vec::new();
    visit(root, false, &mut found, root);
    found
}

/// Whether the file holds a `mod name;`, whose file may use the private functions of this one.
fn loads_files(node: &SyntaxNode) -> bool {
    (node.kind == "module" && child(node, "';'").is_some()) || node.children.iter().any(loads_files)
}

fn visit(node: &SyntaxNode, test: bool, found: &mut Vec<Found>, root: &SyntaxNode) {
    let test = test || test_code::is_test_item(node);
    if node.kind == "item" && !test {
        found.extend(single_call(node, root));
    }
    node.children.iter().for_each(|c| visit(c, test, found, root));
}

fn single_call(item: &SyntaxNode, root: &SyntaxNode) -> Option<Found> {
    let visible = child(item, "visItem")?;
    let function = child(visible, "function_")?;
    let plain = child(visible, "visibility").is_none() && children(item, "outerAttribute").all(is_plain);
    let name = child(function, "identifier").map(text)?;
    (plain && name != "main" && uses(root, &name) == 1).then(|| Found::unsure(function.span))
}

fn is_plain(attribute: &SyntaxNode) -> bool {
    let written = text(attribute);
    PLAIN_ATTRIBUTES.iter().any(|name| written.starts_with(&format!("#[{name}")))
}

/// How many places the file spells `name` as a path or a token, not counting its declaration, a method or field
/// after a dot, a binding, a struct field or a call of a macro that defines it.
fn uses(node: &SyntaxNode, name: &str) -> usize {
    let own = usize::from(node.kind == "identifier" && text(node) == name);
    let inner: usize = match node.kind.as_str() {
        "function_" | "identifierPattern" | "structExprField" | "structPatternField" => {
            // the name of a declaration or a binding is not a use, but what lies under it is
            node.children.iter().filter(|c| c.kind != "identifier").map(|c| uses(c, name)).sum()
        }
        "expression" => expression_uses(node, name),
        _ => node.children.iter().map(|c| uses(c, name)).sum(),
    };
    if matches!(node.kind.as_str(), "function_" | "identifierPattern" | "structExprField" | "structPatternField") {
        inner
    } else {
        own + inner
    }
}

/// The uses in an expression, leaving out the segment or field that follows a dot.
fn expression_uses(node: &SyntaxNode, name: &str) -> usize {
    let mut after_dot = false;
    let mut total = 0;
    for part in &node.children {
        if part.kind == "'.'" {
            after_dot = true;
            continue;
        }
        let member = after_dot && matches!(part.kind.as_str(), "pathExprSegment" | "identifier");
        if !member {
            total += uses(part, name);
        }
        after_dot = false;
    }
    total
}
