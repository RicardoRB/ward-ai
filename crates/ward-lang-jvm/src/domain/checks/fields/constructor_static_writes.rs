//! Constructors that change static fields.
use crate::domain::checks::node_readers::{classes, declared_names, fields_where};
use crate::domain::checks::jnodes::{
    members_of, name,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

// ---- static fields written by an instance ----

const ASSIGNMENTS: [&str; 11] = [
    "'='", "'+='", "'-='", "'*='", "'/='", "'%='", "'&='", "'|='", "'^='", "'<<='", "'>>='",
];

fn is_static_not_final(written: &[String]) -> bool {
    written.iter().any(|m| m == "static") && !written.iter().any(|m| m == "final")
}

/// The expressions that write to a variable, with the text of what they write to.
fn writes<'a>(node: &'a SyntaxNode, out: &mut Vec<(&'a SyntaxNode, String)>) {
    for child in &node.children {
        if child.kind == "classCreatorRest" || child.kind == "lambdaExpression" {
            continue;
        }
        if child.kind == "expression" {
            match child.children.as_slice() {
                [target, op, _] if ASSIGNMENTS.contains(&op.kind.as_str()) => {
                    out.push((child, text(target)));
                }
                [target, op] | [op, target] if matches!(op.kind.as_str(), "'++'" | "'--'") => {
                    out.push((child, text(target)));
                }
                _ => {}
            }
        }
        writes(child, out);
    }
}

/// A constructor that assigns a static field of its class, so each new object changes shared state.
pub fn static_assignment_in_constructor() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            let statics = fields_where(class, is_static_not_final);
            if statics.is_empty() {
                continue;
            }
            let class_name = name(class);
            for member in members_of(class) {
                if member.node.kind != members::CONSTRUCTOR {
                    continue;
                }
                let locals = declared_names(member.node);
                let mut found = Vec::new();
                writes(member.node, &mut found);
                for (assignment, target) in found {
                    let own = format!("{class_name}.");
                    let (written, qualified) = match target.strip_prefix(&own).or_else(|| target.strip_prefix("this.")) {
                        Some(rest) => (rest, true),
                        None => (target.as_str(), false),
                    };
                    if statics.contains(written) && (qualified || !locals.contains(written)) {
                        hits.push(Hit::with(assignment.span, written));
                    }
                }
            }
        }
        hits
    })
}
