//! Reading the nodes that declare, name and group things, in either grammar's shape.

use crate::domain::checks::flow::support::is_class;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

/// The kinds of the node that holds the name a declaration binds.
const NAME_HOLDERS: [&str; 8] = [
    "identifierOrPattern",
    "assignable",
    "identifierOrKeyWord",
    "propertyName",
    "classElementName",
    "identifier",
    "singleExpression",
    "privateIdentifier",
];
/// The modifiers that make a constructor parameter a field.
const PROPERTY_MODIFIERS: [&str; 3] = ["accessibilityModifier", "'readonly'", "'override'"];

/// The direct child of `kind`.
pub(crate) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The text of the tokens below `node`, without separators.
pub(crate) fn joined(node: &SyntaxNode) -> String {
    leaves(node).iter().map(|leaf| leaf_text(leaf)).collect()
}

/// The node below the wrappers that have one child each.
pub(super) fn only_child_chain(mut node: &SyntaxNode) -> &SyntaxNode {
    while let [only] = node.children.as_slice() {
        node = only;
    }
    node
}

/// The expression below the wrappers and the parentheses around one expression.
pub(crate) fn unwrap(node: &SyntaxNode) -> &SyntaxNode {
    let node = only_child_chain(node);
    match node.children.as_slice() {
        [open, inner, close] if open.kind == "'('" && close.kind == "')'" => unwrap(inner),
        _ => node,
    }
}

/// The expression below the parentheses, `!` and `satisfies`, which all keep its type.
pub(crate) fn peeled(node: &SyntaxNode) -> &SyntaxNode {
    let node = unwrap(node);
    match node.children.as_slice() {
        [inner, mark] if matches!(mark.kind.as_str(), "'!'" | "satisfiesClause") => peeled(inner),
        _ => node,
    }
}

/// The name a declaration binds, when it is no destructuring pattern. Decorators and modifiers
/// before the name are passed over.
pub(crate) fn declared_name(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let holder = declaration.children.iter().find(|child| NAME_HOLDERS.contains(&child.kind.as_str()))?;
    let name = only_child_chain(holder);
    if name.kind == "privateIdentifier" {
        return leaves(name).into_iter().find(|leaf| leaf.kind == "Identifier");
    }
    (name.kind == "Identifier").then_some(name)
}

/// The expression after `=`, also of a class field, which wraps it in an `initializer`.
pub(crate) fn initial_value(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let owner = child(declaration, "initializer").unwrap_or(declaration);
    let at = owner.children.iter().position(|part| part.kind == "'='")?;
    let value = owner.children[at + 1..].iter().find(|value| value.kind == "singleExpression")?;
    // `= <T>value` is a cast that the grammar reads as type parameters of the declaration
    let cast = child(owner, "typeParameters").is_some() && !is_function(only_child_chain(value));
    (!cast).then_some(value)
}

/// Whether the node is a function or arrow expression.
pub(super) fn is_function(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "anonymousFunction" | "arrowFunctionDeclaration")
}

/// The fields of a class: its members and the parameter properties of its constructor, without
/// those of a class nested in it.
pub(crate) fn fields(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut work: Vec<&SyntaxNode> = class.children.iter().collect();
    while let Some(node) = work.pop() {
        if is_class(node) {
            continue;
        }
        match node.kind.as_str() {
            "propertyMemberDeclaration" | "fieldDefinition" => found.push(node),
            "formalParameterArg" if is_property(node) => found.push(node),
            _ => {}
        }
        work.extend(&node.children);
    }
    found
}

fn is_property(parameter: &SyntaxNode) -> bool {
    parameter.children.iter().any(|part| PROPERTY_MODIFIERS.contains(&part.kind.as_str()))
}

/// The `classElement` nodes of a class, without those of a class nested in one.
pub(super) fn class_elements(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut work: Vec<&SyntaxNode> = class.children.iter().rev().collect();
    while let Some(node) = work.pop() {
        if node.kind == "classElement" {
            found.push(node);
        } else if !is_class(node) {
            work.extend(node.children.iter().rev());
        }
    }
    found
}

/// Whether the class element is `static`: a modifier of the member, or in JavaScript a word
/// before it.
pub(super) fn is_static(element: &SyntaxNode) -> bool {
    element.children.iter().any(|part| {
        (part.kind == "identifier" && joined(part) == "static")
            || child(part, "propertyMemberBase").is_some_and(|base| leaves(base).iter().any(|leaf| leaf_text(leaf) == "static"))
    })
}

/// The class whose instance, or constructor, `this` is where `ancestors` lead, and the class
/// element that holds the place. A nested function that is no arrow has its own `this`.
pub(super) fn this_class<'a>(ancestors: &[&'a SyntaxNode]) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    let mut element = None;
    for node in ancestors.iter().rev() {
        if is_class(node) {
            return Some((node, element?));
        }
        if node.kind == "classElement" {
            element = Some(*node);
        } else if binds_this(node) {
            return None;
        }
    }
    None
}

fn binds_this(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "functionDeclaration" | "generatorFunctionDeclaration" | "generatorMethod" => true,
        "anonymousFunction" => child(node, "'function'").is_some(),
        "propertyAssignment" => child(node, "functionBody").is_some(),
        _ => false,
    }
}

/// The argument expressions of a call, and whether each is spread. TypeScript wraps the arguments
/// in an `argumentList`, JavaScript not always.
pub(crate) fn arguments(arguments: &SyntaxNode) -> Vec<(&SyntaxNode, bool)> {
    let list = child(arguments, "argumentList").unwrap_or(arguments);
    list.children
        .iter()
        .filter(|part| part.kind == "argument")
        .filter_map(|part| Some((child(part, "singleExpression")?, child(part, "'...'").is_some())))
        .collect()
}
