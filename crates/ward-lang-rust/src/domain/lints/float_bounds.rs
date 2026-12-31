//! An out-of-range test against a float constant of the file: NaN passes neither side, so it is not the negation of
//! a range.
use super::declared_paths::Declared;
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The `||` expressions of the file that compare with a constant of type `f32` or `f64`, and the expressions that
/// are evaluated in a constant, where `contains` cannot be called.
pub fn float_constant_bounds(root: &SyntaxNode) -> Vec<Span> {
    let constants = Declared::of(root, &["constantItem"], &["expression"]);
    let mut found = Vec::new();
    visit(root, &constants, &mut found);
    in_constants(root, false, &mut found);
    found
}

fn visit(node: &SyntaxNode, constants: &Declared<'_>, found: &mut Vec<Span>) {
    if node.kind == "expression" && child(node, "'||'").is_some() {
        let compares = node.children.iter().filter(|side| side.kind == "expression");
        let mut bounds = compares.filter_map(|side| side.children.iter().rfind(|c| c.kind == "expression"));
        if bounds.any(|bound| is_float(constants, &text(bound), node.span)) {
            found.push(node.span);
        }
    }
    node.children.iter().for_each(|c| visit(c, constants, found));
}

/// Whether the constant that `path` names is a float. A path the file cannot follow, such as one from the root of
/// the crate or through a type, counts when every constant of its name is one.
fn is_float(constants: &Declared<'_>, path: &str, at: Span) -> bool {
    let typed = |item: &SyntaxNode| child(item, "type_").is_some_and(|t| matches!(text(t).as_str(), "f32" | "f64"));
    if let Some(item) = constants.resolve(path, at) {
        return typed(item);
    }
    let Some((_, name)) = path.rsplit_once("::") else { return false };
    let mut named = constants.named(name).peekable();
    named.peek().is_some() && named.all(typed)
}

fn in_constants(node: &SyntaxNode, inside: bool, found: &mut Vec<Span>) {
    let constant = match node.kind.as_str() {
        "constantItem" | "staticItem" | "constBlockExpression" => true,
        "function_" => child(node, "functionQualifiers").is_some_and(|q| child(q, "'const'").is_some()),
        "closureExpression" => false,
        _ => inside,
    };
    if constant && node.kind == "expression" {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| in_constants(c, constant, found));
}
