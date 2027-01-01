//! How the scopes around a place bind a local name: the parameter, or the values assigned to it.
use super::bodies::own_scope;
use super::helpers::{bare_name, binding_targets, binding_value};
use crate::domain::syntax::{leaves, words};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The statements that can bind a name.
pub(super) const BINDERS: [&str; 9] = ["expr_stmt", "for_stmt", "sync_comp_for", "with_item", "except_clause", "namedexpr_test", "global_stmt", "nonlocal_stmt", "tfpdef"];

/// Where the name stands in `except Error as name`.
const EXCEPT_NAME: usize = 3;

/// A parameter of a function.
#[derive(Clone, Copy)]
pub(super) struct Parameter<'t> {
    pub annotation: Option<&'t SyntaxNode>,
}

/// What one scope says about a name.
#[derive(Default)]
pub(super) struct Bound<'t> {
    /// The name is a parameter.
    pub parameter: Option<Parameter<'t>>,
    /// The annotations of `name: annotation` statements.
    pub annotations: Vec<&'t SyntaxNode>,
    /// The values of `name = value` statements.
    pub values: Vec<&'t SyntaxNode>,
    /// The values of the statements that unpack into the name, as in `name, other = value`.
    pub unpacked: Vec<&'t SyntaxNode>,
    /// The name is bound in another way, such as a loop target.
    pub other: bool,
    /// Where the first `name = value` that is a statement of the scope itself, in no branch or
    /// loop, ends.
    pub assigned_first: Option<usize>,
}

impl Bound<'_> {
    pub(super) fn binds(&self) -> bool {
        self.parameter.is_some() || self.other || !(self.annotations.is_empty() && self.values.is_empty() && self.unpacked.is_empty())
    }
}

/// How the nearest scope that binds `name` does it: the functions of `ancestors`, the innermost
/// first, then the file `root`. None when no statement of them binds it.
pub(super) fn binding<'t>(root: &'t SyntaxNode, ancestors: &[&'t SyntaxNode], name: &str) -> Option<Bound<'t>> {
    let functions = ancestors.iter().rev().filter(|a| a.kind == "funcdef").copied();
    functions.chain(std::iter::once(root)).map(|scope| bound_in(scope, name)).find(Bound::binds)
}

pub(super) fn bound_in<'t>(scope: &'t SyntaxNode, name: &str) -> Bound<'t> {
    let mut bound = Bound::default();
    for node in own_scope(scope, &BINDERS) {
        match node.kind.as_str() {
            "tfpdef" => add_parameter(&mut bound, node, name),
            "expr_stmt" => add_assignment(&mut bound, node, name),
            _ => bound.other |= other_target(node).is_some_and(|target| mentions(target, name)),
        }
    }
    bound.assigned_first = scope.children.last().and_then(|body| assigned_directly(body).get(name).copied());
    bound
}

/// Where the first `name = value` that is a statement of the body itself ends, by name.
pub(super) fn assigned_directly(body: &SyntaxNode) -> HashMap<String, usize> {
    let mut found = HashMap::new();
    for statement in leaves(body).into_iter().filter(|statement| statement.kind == "expr_stmt") {
        for name in binding_targets(statement).into_iter().filter_map(bare_name) {
            found.entry(name).or_insert(statement.span.end_offset());
        }
    }
    found
}

fn add_parameter<'t>(bound: &mut Bound<'t>, parameter: &'t SyntaxNode, name: &str) {
    if parameter.children.first().is_some_and(|first| text(first) == name) {
        bound.parameter = Some(Parameter { annotation: parameter.children.get(2) });
    }
}

fn add_assignment<'t>(bound: &mut Bound<'t>, statement: &'t SyntaxNode, name: &str) {
    let parts = &statement.children;
    let annotated = parts.get(1).filter(|part| part.kind == "annassign");
    if let Some(annotation) = annotated.and_then(|part| part.children.get(1))
        && bare_name(&parts[0]).as_deref() == Some(name)
    {
        bound.annotations.push(annotation);
    }
    let augmented = parts.iter().any(|part| part.kind == "augassign");
    bound.other |= augmented && bare_name(&parts[0]).as_deref() == Some(name);
    for target in binding_targets(statement) {
        if bare_name(target).as_deref() == Some(name) {
            bound.values.push(binding_value(statement));
        } else if unpacks_into(target, name) {
            bound.unpacked.push(binding_value(statement));
        }
    }
}

/// The part of a statement other than an assignment that names what it binds.
pub(super) fn other_target(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "for_stmt" | "sync_comp_for" => node.children.get(1),
        "with_item" => node.children.get(2),
        "except_clause" => node.children.get(EXCEPT_NAME),
        // the grammar wraps every condition in this node; only `name := value` binds
        "namedexpr_test" => node.children.get(1).filter(|operator| text(operator) == ":=").and(node.children.first()),
        _ => Some(node),
    }
}

pub(super) fn mentions(node: &SyntaxNode, name: &str) -> bool {
    words(node).iter().any(|word| word == name)
}

/// Whether a target list such as `name, other` or `[name]` binds `name` itself, not a member of it.
pub(super) fn unpacks_into(target: &SyntaxNode, name: &str) -> bool {
    let words = words(target);
    words.iter().enumerate().any(|(at, word)| {
        word == name && !matches!(words.get(at + 1).map(String::as_str), Some("." | "[" | "(")) && (at == 0 || words[at - 1] != ".")
    }) && bare_name(target).is_none() && words.iter().any(|word| word == ",")
}
