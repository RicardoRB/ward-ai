//! A node reported by the method that encloses it. Without `annotation`, each node whose text
//! matches `text` and that is not inside a method named in `methods`; with it, each node inside a
//! method that has an annotation matching it.
use crate::domain::checks::jnodes::{holder_modifiers, name};
use crate::domain::checks::members::{MEMBER, METHOD};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

/// What a reported node meets.
pub struct Criteria {
    /// The kinds of the nodes that are looked at, `expression` when empty.
    pub kinds: BTreeSet<String>,
    /// A pattern the compact text of the node matches, none for any.
    pub text: Option<JavaRegex>,
    /// Names of the methods in which the node is allowed.
    pub methods: BTreeSet<String>,
    /// A pattern an annotation of the enclosing method matches, none for the first mode.
    pub annotation: Option<JavaRegex>,
    /// The kind of a direct child the node must have, none for no condition.
    pub child: Option<String>,
    /// Whether a node of a `throw` statement is allowed.
    pub outside_throw: bool,
}

/// The finder of the `enclosing-method` check.
pub fn enclosing_method(mut criteria: Criteria) -> FindBoxed {
    if criteria.kinds.is_empty() {
        criteria.kinds.insert("expression".to_owned());
    }
    Box::new(move |root, _| {
        visits(root, &|kind| criteria.kinds.contains(kind))
            .iter()
            .filter(|visit| {
                text_meets(visit.node, &criteria)
                    && child_meets(visit.node, &criteria)
                    && context_meets(&visit.ancestors, &criteria)
                    && !(criteria.outside_throw && thrown(&visit.ancestors))
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

/// Whether a `throw` statement holds the node, a lambda or a class in it excepted.
fn thrown(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .take_while(|a| !matches!(a.kind.as_str(), "lambdaExpression" | "classBody"))
        .any(|a| a.kind == "statement" && a.children.first().is_some_and(|c| c.kind == "'throw'"))
}

fn text_meets(node: &SyntaxNode, criteria: &Criteria) -> bool {
    criteria
        .text
        .as_ref()
        .is_none_or(|pattern| pattern.is_match(&text(node)))
}

fn child_meets(node: &SyntaxNode, criteria: &Criteria) -> bool {
    criteria
        .child
        .as_ref()
        .is_none_or(|kind| node.children.iter().any(|child| &child.kind == kind))
}

fn context_meets(ancestors: &[&SyntaxNode], criteria: &Criteria) -> bool {
    let method = ancestors.iter().rposition(|a| a.kind == METHOD);
    if let Some(pattern) = &criteria.annotation {
        return method.is_some_and(|index| annotated(&ancestors[..index], pattern));
    }
    method.is_none_or(|index| !criteria.methods.contains(&name(ancestors[index])))
}

fn annotated(above: &[&SyntaxNode], pattern: &JavaRegex) -> bool {
    above
        .iter()
        .rfind(|ancestor| ancestor.kind == MEMBER)
        .is_some_and(|member| {
            holder_modifiers(member)
                .iter()
                .any(|written| pattern.is_match(written))
        })
}
