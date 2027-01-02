//! An `equals` that calls `getClass()` on its argument and never looks whether it is null.
use crate::domain::checks::jnodes::{imported, kids, resolves};
use crate::domain::checks::scope::declares_type;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";
const OBJECTS: &str = "java.util.Objects";
/// The methods of `java.util.Objects` that compare with `null`.
const NULL_TESTS: [&str; 2] = ["isNull", "nonNull"];

/// `equals(o)` with `o.getClass()` and no `null`, no `instanceof` and no `Objects.isNull(o)`.
pub fn equals_broken_for_null() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == "methodDeclaration")
            .into_iter()
            .map(|visit| visit.node)
            .filter(|method| broken(root, method))
            .map(|method| Hit::at(method.span))
            .collect()
    })
}

fn broken(root: &SyntaxNode, method: &SyntaxNode) -> bool {
    if method.child("identifier").is_none_or(|id| text(id) != "equals") {
        return false;
    }
    let Some(parameter) = only_parameter(method) else {
        return false;
    };
    let below = all_descendants(method);
    below.iter().any(|node| asks_class(node, &parameter))
        && !below.iter().any(|node| matches!(node.kind.as_str(), "'null'" | "'instanceof'"))
        && !below.iter().any(|node| tests_null(root, node, &parameter))
}

fn only_parameter(method: &SyntaxNode) -> Option<String> {
    let list = method.child("formalParameters")?;
    let parameters: Vec<_> = all_descendants(list).into_iter().filter(|n| n.kind == "formalParameter").collect();
    match parameters.as_slice() {
        [only] => only.child("variableDeclaratorId").map(text),
        _ => None,
    }
}

/// The call that `node` makes: its receiver, name and arguments.
fn call(node: &SyntaxNode) -> Option<(Option<&SyntaxNode>, String, Vec<&SyntaxNode>)> {
    let (receiver, method) = match node.children.as_slice() {
        [method] => (None, method),
        [receiver, _, method] => (Some(receiver), method),
        _ => return None,
    };
    if node.kind != EXPRESSION || method.kind != "methodCall" {
        return None;
    }
    let arguments = method.child("arguments")
        .and_then(|list| list.child("expressionList"))
        .map(|list| kids(list, EXPRESSION))
        .unwrap_or_default();
    Some((receiver, method.child("identifier").map(text).unwrap_or_default(), arguments))
}

fn asks_class(node: &SyntaxNode, parameter: &str) -> bool {
    call(node).is_some_and(|(receiver, name, arguments)| {
        name == "getClass" && arguments.is_empty() && receiver.is_some_and(|r| text(r) == parameter)
    })
}

/// `Objects.isNull(parameter)` of `java.util`, written with the class or imported statically.
fn tests_null(root: &SyntaxNode, node: &SyntaxNode, parameter: &str) -> bool {
    let Some((receiver, name, arguments)) = call(node) else {
        return false;
    };
    if !NULL_TESTS.contains(&name.as_str()) || !matches!(arguments.as_slice(), [only] if text(only) == parameter) {
        return false;
    }
    match receiver.map(text) {
        Some(owner) if owner == OBJECTS => true,
        Some(owner) => owner == "Objects" && !declares_type(root, "Objects") && resolves(&imported(root), "Objects", OBJECTS),
        None => statically_imported(root, &name) && !declares_method(root, &name),
    }
}

fn statically_imported(root: &SyntaxNode, name: &str) -> bool {
    kids(root, "importDeclaration")
        .into_iter()
        .filter(|import| import.child("'static'").is_some())
        .any(|import| {
            let written = import.child("qualifiedName").map(text).unwrap_or_default();
            if import.child("'*'").is_some() {
                written == OBJECTS
            } else {
                written == format!("{OBJECTS}.{name}")
            }
        })
}

fn declares_method(root: &SyntaxNode, name: &str) -> bool {
    visits(root, &|kind| kind == "methodDeclaration")
        .iter()
        .any(|visit| visit.node.child("identifier").is_some_and(|id| text(id) == name))
}
