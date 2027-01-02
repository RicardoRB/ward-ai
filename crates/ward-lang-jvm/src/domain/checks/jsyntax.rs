//! Small readers over the Java syntax tree that many checks share.
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const MODIFIER: &str = "modifier";
const TYPE_MODIFIER: &str = "classOrInterfaceModifier";
const TYPE_DECLARATION: &str = "typeDeclaration";
const MEMBER: &str = "classBodyDeclaration";
const INTERFACE_MEMBER: &str = "interfaceBodyDeclaration";
const MEMBER_HOLDER: &str = "memberDeclaration";
const INTERFACE_HOLDER: &str = "interfaceMemberDeclaration";
const GENERIC_PREFIX: &str = "generic";
const TEST_ANNOTATIONS: [&str; 5] = [
    "Test",
    "RepeatedTest",
    "ParameterizedTest",
    "TestFactory",
    "TestTemplate",
];

/// The kinds of type declaration.
pub const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

/// The text of the first identifier child, empty when there is none.
#[must_use]
pub fn name_of(node: &SyntaxNode) -> String {
    node.children
        .iter()
        .find(|child| child.kind == "identifier")
        .map(text)
        .unwrap_or_default()
}

/// The members of a class body.
#[must_use]
pub fn class_members(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    body.children.iter().filter(|c| c.kind == MEMBER).collect()
}

/// The method declaration a member wraps.
#[must_use]
pub fn method_of(member: &SyntaxNode) -> Option<&SyntaxNode> {
    member
        .children
        .iter()
        .filter(|c| c.kind == MEMBER_HOLDER)
        .flat_map(|holder| holder.children.iter())
        .find(|c| c.kind == "methodDeclaration")
}

pub(super) fn simple_annotation(annotation: &str) -> String {
    let bare = annotation.strip_prefix('@').unwrap_or(annotation);
    let name = bare.split('(').next().unwrap_or(bare);
    name.rsplit('.').next().unwrap_or(name).to_owned()
}

/// The simple names of the annotations among the modifiers of a member.
#[must_use]
pub fn annotations_of(member: &SyntaxNode) -> BTreeSet<String> {
    member
        .children
        .iter()
        .filter(|c| c.kind == MODIFIER || c.kind == TYPE_MODIFIER)
        .flat_map(all_descendants_with_self)
        .filter(|node| node.kind == "annotation")
        .map(|node| simple_annotation(&text(node)))
        .collect()
}

fn all_descendants_with_self(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = vec![node];
    found.extend(all_descendants(node));
    found
}

/// Whether a member carries a JUnit test annotation.
#[must_use]
pub fn is_test(member: &SyntaxNode) -> bool {
    annotations_of(member)
        .iter()
        .any(|a| TEST_ANNOTATIONS.contains(&a.as_str()))
}

/// The test methods of every class body.
#[must_use]
pub fn test_methods(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == "classBody")
        .into_iter()
        .flat_map(|visit| class_members(visit.node))
        .filter(|member| is_test(member))
        .filter_map(method_of)
        .collect()
}

/// Whether a method calls something named like an assertion.
#[must_use]
pub fn calls_probable_assertion(method: &SyntaxNode) -> bool {
    all_descendants(method)
        .into_iter()
        .filter(|node| node.kind == "methodCall")
        .flat_map(|node| node.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .any(|name| {
            name.starts_with("assert")
                || name.starts_with("check")
                || name.starts_with("verify")
                || matches!(
                    name.as_str(),
                    "fail"
                        | "andExpect"
                        | "andExpectAll"
                        | "expectStatus"
                        | "expectHeader"
                        | "expectBody"
                        | "expectCookie"
                        | "expectAll"
                )
        })
}

/// The number of formal parameters a method or constructor declares.
#[must_use]
pub fn parameter_count(callable: &SyntaxNode) -> usize {
    all_descendants(callable)
        .into_iter()
        .filter(|node| node.kind == "formalParameter")
        .count()
}

/// Every type declaration with its ancestors.
#[must_use]
pub fn types(root: &SyntaxNode) -> Vec<Visit<'_>> {
    visits(root, &|kind| TYPE_KINDS.contains(&kind))
}

/// Whether a type declaration is at the top of the file.
#[must_use]
pub fn top_level(visit: &Visit) -> bool {
    visit
        .ancestors
        .iter()
        .all(|a| a.kind == "compilationunit" || a.kind == TYPE_DECLARATION)
}

pub fn modifier_texts(wrapper: &SyntaxNode) -> Vec<String> {
    wrapper
        .children
        .iter()
        .filter(|c| c.kind == MODIFIER || c.kind == TYPE_MODIFIER)
        .map(text)
        .collect()
}

fn wrapper<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    let mut index = ancestors.len().checked_sub(1)?;
    while ancestors[index].kind.starts_with(GENERIC_PREFIX) {
        index = index.checked_sub(1)?;
    }
    let last = ancestors[index];
    if last.kind == TYPE_DECLARATION {
        return Some(last);
    }
    let holder = last.kind == MEMBER_HOLDER || last.kind == INTERFACE_HOLDER;
    let before = index.checked_sub(1).map(|i| ancestors[i]);
    before.filter(|b| holder && (b.kind == MEMBER || b.kind == INTERFACE_MEMBER))
}

/// The modifier texts of a type declaration.
#[must_use]
pub fn type_modifiers(visit: &Visit) -> Vec<String> {
    wrapper(&visit.ancestors)
        .map(modifier_texts)
        .unwrap_or_default()
}

const ASSIGNMENT_OPERATORS: [&str; 12] = [
    "'='", "'+='", "'-='", "'*='", "'/='", "'%='", "'&='", "'|='", "'^='", "'<<='", "'>>='",
    "'>>>='",
];
const ASSIGNMENT_PARTS: usize = 3;

/// Whether a node is an assignment expression.
#[must_use]
pub fn is_assignment(node: &SyntaxNode) -> bool {
    node.kind == "expression"
        && node.children.len() == ASSIGNMENT_PARTS
        && ASSIGNMENT_OPERATORS.contains(&node.children[1].kind.as_str())
}

/// The assignment expressions below `root`.
#[must_use]
pub fn assignments(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(root)
        .into_iter()
        .filter(|node| is_assignment(node))
        .collect()
}

/// The text of the target of an assignment.
#[must_use]
pub fn assignment_target(assignment: &SyntaxNode) -> String {
    text(&assignment.children[0])
}

/// The text of the value of an assignment.
#[must_use]
pub fn assignment_value(assignment: &SyntaxNode) -> String {
    text(&assignment.children[ASSIGNMENT_PARTS - 1])
}
