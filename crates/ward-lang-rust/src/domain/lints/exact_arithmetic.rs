//! Arithmetic on values that the file declares as floats, `Wrapping` or `Saturating`, which neither overflows nor
//! panics.
use crate::domain::trees::{all, child, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The operations of the file with an operand of such a type.
pub fn exact_arithmetic(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &BTreeSet::new(), &mut found);
    found
}

fn visit(node: &SyntaxNode, outer: &BTreeSet<String>, found: &mut Vec<Span>) {
    let declared;
    let names = if node.kind == "function_" {
        declared = exact_names(node);
        &declared
    } else {
        outer
    };
    if node.kind == "expression" && node.children.iter().any(|c| is_exact(c, names)) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, names, found));
}

/// Whether an operand names such a value, or casts to a float.
fn is_exact(operand: &SyntaxNode, names: &BTreeSet<String>) -> bool {
    if operand.kind != "expression" {
        return false;
    }
    let written = text(operand);
    let value = written.trim_start_matches(['&', '*', '-']);
    names.contains(value) || value.ends_with("asf64") || value.ends_with("asf32")
}

/// The parameters and `let`s of a function whose written type says so.
fn exact_names(function: &SyntaxNode) -> BTreeSet<String> {
    let parameters = all(function, "functionParam")
        .into_iter()
        .filter_map(|parameter| child(parameter, "functionParamPattern"));
    let bindings = all(function, "letStatement");
    parameters
        .chain(bindings)
        .filter(|declaration| child(declaration, "type_").is_some_and(|t| is_exact_type(&text(t))))
        .filter_map(|declaration| all(declaration, "identifierPattern").first().copied())
        .filter_map(|pattern| child(pattern, "identifier").map(text))
        .collect()
}

fn is_exact_type(written: &str) -> bool {
    let value = written.trim_start_matches('&').trim_start_matches("mut");
    let name = value.rsplit_once("::").map_or(value, |(_, last)| last);
    matches!(value, "f32" | "f64") || name.starts_with("Wrapping<") || name.starts_with("Saturating<")
}
