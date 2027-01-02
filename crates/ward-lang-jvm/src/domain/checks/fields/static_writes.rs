//! Writes to static fields from instance methods.
use crate::domain::checks::node_readers::{written, has_modifier, field_members};
use crate::domain::checks::jnodes::{
    field_names, members_of,
};
use crate::domain::checks::jsyntax::{assignment_target, assignments};
use crate::domain::checks::members::{self};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const CLASS: &str = "classDeclaration";

fn is_this_lock(node: &SyntaxNode) -> bool {
    let parts = &node.children;
    node.kind == "statement"
        && parts.len() > 2
        && parts[0].kind == "'synchronized'"
        && text(&parts[2]) == "this"
}

fn static_fields(class: &SyntaxNode) -> BTreeSet<String> {
    field_members(class)
        .into_iter()
        .filter(|(member, _)| has_modifier(member, "static") && !has_modifier(member, "final"))
        .flat_map(|(_, declaration)| field_names(declaration))
        .collect()
}

fn instance_writes(member: &SyntaxNode, statics: &BTreeSet<String>, locked: bool) -> Vec<Hit> {
    if has_modifier(member, "static") {
        return Vec::new();
    }
    let method = members::declaration_of(member);
    let declared: BTreeSet<String> = all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect();
    let fields: BTreeSet<&String> = statics.difference(&declared).collect();
    let scopes: Vec<&SyntaxNode> = if !locked || has_modifier(member, "synchronized") {
        vec![method]
    } else {
        all_descendants(method)
            .into_iter()
            .filter(|n| is_this_lock(n))
            .collect()
    };
    let mut hits = Vec::new();
    for scope in scopes {
        for assignment in assignments(scope) {
            let target = assignment_target(assignment);
            if fields.contains(&written(&target).to_owned()) {
                hits.push(Hit::with(assignment.span, written(&target)));
            }
        }
    }
    hits
}

/// A write to a non-final static field from an instance method.
pub fn static_write_from_instance(locked: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let statics = static_fields(visit.node);
            if statics.is_empty() {
                continue;
            }
            for member in members_of(visit.node)
                .into_iter()
                .filter(|m| m.node.kind == members::METHOD)
            {
                hits.extend(instance_writes(member.holder, &statics, locked));
            }
        }
        hits
    })
}
