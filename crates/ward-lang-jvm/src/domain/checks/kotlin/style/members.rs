//! The class-body checks: grouped constructors, overload order and hidden fields.
use super::super::support::{children_of, descendants, first_name, text_of};
use super::{visits_of, with_value};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;
use ward_analysis_engine::domain::rule::RuleMatch;

const CLASS_BODY: &str = "classBody";
const MEMBER: &str = "classMemberDeclaration";
const FUNCTION: &str = "functionDeclaration";
const PROPERTY: &str = "propertyDeclaration";

/// Each secondary constructor that follows another member, when a secondary constructor was
/// already declared before that member, as Checkstyle's ConstructorsDeclarationGrouping requires.
#[must_use]
pub fn constructor_grouping(
    root: &SyntaxNode,
    _unit: &SourceUnit,
    message: &str,
) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for visit in visits_of(root, CLASS_BODY) {
        let mut seen = false;
        let mut separated = false;
        for member in children_of(visit.node, MEMBER) {
            if member
                .children
                .iter()
                .any(|c| c.kind == "secondaryConstructor")
            {
                if separated {
                    matches.push(RuleMatch::at(member.span, message));
                }
                seen = true;
            } else {
                separated |= seen;
            }
        }
    }
    matches
}

/// Each function of a class body that has the name of an earlier function when another function
/// was declared between them, as Checkstyle's OverloadMethodsDeclarationOrder requires. An
/// extension function counts as an overload only of one with the same receiver type.
#[must_use]
pub fn overload_order(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for visit in visits_of(root, CLASS_BODY) {
        let mut seen = HashSet::new();
        let mut previous: Option<String> = None;
        for member in children_of(visit.node, MEMBER) {
            let Some(function) = member.children.iter().find(|c| c.kind == FUNCTION) else {
                continue;
            };
            let name = overload_name(function);
            if seen.contains(&name) && previous.as_deref() != Some(name.as_str()) {
                matches.push(RuleMatch::at(function.span, message));
            }
            seen.insert(name.clone());
            previous = Some(name);
        }
    }
    matches
}

/// The name with the receiver type, so that an extension is not an overload of a member.
fn overload_name(function: &SyntaxNode) -> String {
    let mut receiver = String::new();
    for pair in function.children.windows(2) {
        let is_receiver =
            pair[0].kind == "receiverType" || (pair[0].kind == "type" && text(&pair[1]) == ".");
        if is_receiver {
            receiver = text(&pair[0]);
        }
    }
    let plain = children_of(function, "identifier")
        .first()
        .and_then(|name| first_name(name))
        .map_or("", text_of);
    format!("{receiver}.{plain}")
}

/// Each parameter and local property of a function that has the name of a property of its class,
/// as Checkstyle's HiddenField does; constructor and setter parameters are not checked.
#[must_use]
pub fn hidden_field(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for visit in visits_of(root, CLASS_BODY) {
        let properties = properties(visit.node);
        if properties.is_empty() {
            continue;
        }
        let functions = children_of(visit.node, MEMBER)
            .into_iter()
            .flat_map(|member| children_of(member, FUNCTION));
        for function in functions {
            for name in names_declared_in(function) {
                if properties.contains(text_of(name)) {
                    matches.push(RuleMatch::at(name.span, with_value(message, text_of(name))));
                }
            }
        }
    }
    matches
}

/// The names of the properties that the members of `body` declare.
fn properties(body: &SyntaxNode) -> HashSet<&str> {
    children_of(body, MEMBER)
        .into_iter()
        .flat_map(|member| children_of(member, PROPERTY))
        // An extension property needs a receiver, so it is no field of the class a local can hide.
        .filter(|property| !property.children.iter().any(|c| text_of(c) == "."))
        .filter_map(|property| {
            children_of(property, "variableDeclaration")
                .first()
                .copied()
        })
        .filter_map(first_name)
        .map(text_of)
        .collect()
}

/// The parameter names and the local property names of a function, as leaves.
fn names_declared_in(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    let parameters = children_of(function, "functionValueParameters")
        .into_iter()
        .flat_map(|list| children_of(list, "functionValueParameter"))
        .filter_map(first_name);
    let locals = descendants(function)
        .into_iter()
        .filter(|node| node.kind == PROPERTY)
        .filter_map(first_name);
    parameters.chain(locals).collect()
}
