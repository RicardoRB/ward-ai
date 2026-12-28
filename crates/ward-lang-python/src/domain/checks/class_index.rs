//! The classes of a module by name, read from their text.
use super::helpers::of_kinds;
use super::shapes::{class_name, class_name_of};
use super::support::{Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

static BASES: Pattern =
    Pattern::new(|| java_pattern("^(?:async\\s*)?class\\s*\\w+\\s*\\(([^)]*)\\)"));
static ASSIGNMENT: Pattern = Pattern::new(|| java_pattern("^([A-Za-z_]\\w*)(?::[^=]*)?=(?!=)"));

/// What the text of a class declares.
pub struct Info<'t> {
    /// The text of the class.
    pub text: String,
    /// The base expressions, without keyword arguments.
    pub bases: Vec<String>,
    /// The names after `def` anywhere in the text.
    pub members: BTreeSet<String>,
    /// The class node.
    pub node: &'t SyntaxNode,
}

/// The classes of the tree by name; the first of two with one name wins.
#[must_use]
pub fn classes(root: &SyntaxNode) -> BTreeMap<String, Info<'_>> {
    let mut found = BTreeMap::new();
    for visit in of_kinds(root, &["classdef"]) {
        let source = text(visit.node);
        let name = class_name_of(&source);
        if !name.is_empty() {
            found.entry(name).or_insert_with(|| Info {
                bases: bases_of(&source),
                members: members(visit.node),
                text: source,
                node: visit.node,
            });
        }
    }
    found
}

/// The base expressions of a class text, without keyword arguments.
#[must_use]
pub fn bases_of(class_text: &str) -> Vec<String> {
    BASES.captures(class_text).map_or_else(Vec::new, |header| {
        header
            .text(1)
            .split(',')
            .filter(|base| !base.contains('=') && !base.trim().is_empty())
            .map(|base| base.trim().to_owned())
            .collect()
    })
}

fn members(class_node: &SyntaxNode) -> BTreeSet<String> {
    // Read from the syntax tree, so a `def` inside a string literal is not a member.
    of_kinds(class_node, &["funcdef"])
        .iter()
        .filter_map(|visit| visit.node.children.get(1))
        .map(text)
        .collect()
}

/// The names each class assigns directly in its body, by class name; assignments outside every
/// class body are under the empty name.
#[must_use]
pub fn assignments_by_class(root: &SyntaxNode) -> HashMap<String, BTreeSet<String>> {
    let mut found: HashMap<String, BTreeSet<String>> = HashMap::new();
    for visit in of_kinds(root, &["expr_stmt", "annassign"]) {
        if let Some(assigned) = ASSIGNMENT.captures(&text(visit.node)) {
            found
                .entry(super::shapes::nearest_scope_class(&visit.ancestors))
                .or_default()
                .insert(assigned.text(1).to_owned());
        }
    }
    found
}

static ENUM_MEMBER: Pattern = Pattern::new(|| {
    java_pattern("^([A-Za-z_]\\w*)(?::[^=]*)?=(?!=)(?!(?:enum\\.)?nonmember\\()")
});

/// The names the enum class `name` defines as members: its assignments, except `nonmember(...)`
/// values and the sunder and dunder names (`_ignore_`, `__doc__`), which are not members.
#[must_use]
pub fn enum_member_names(root: &SyntaxNode, name: &str) -> BTreeSet<String> {
    of_kinds(root, &["expr_stmt", "annassign"])
        .into_iter()
        .filter(|visit| super::shapes::nearest_scope_class(&visit.ancestors) == name)
        .filter_map(|visit| {
            ENUM_MEMBER
                .captures(&text(visit.node))
                .map(|found| found.text(1).to_owned())
        })
        .filter(|member| !(member.starts_with('_') && member.ends_with('_')))
        .collect()
}

/// The name of the closest class around a node with these ancestors, or empty.
#[must_use]
pub fn enclosing_class(ancestors: &[&SyntaxNode]) -> String {
    ancestors
        .iter()
        .rev()
        .find(|a| a.kind == "classdef")
        .map(|a| class_name(a))
        .unwrap_or_default()
}
