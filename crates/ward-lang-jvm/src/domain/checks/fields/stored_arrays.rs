//! Array parameters stored in a field without a copy.
use crate::domain::checks::jnodes::{field_names, holder_modifiers, kids};
use crate::domain::checks::jsyntax::{assignment_target, assignment_value, assignments, class_members};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn marks_array(child: &SyntaxNode) -> bool {
    let written = text(child);
    written == "..."
        || (written.ends_with(']')
            && matches!(child.kind.as_str(), "typeType" | "variableDeclaratorId"))
}

fn array_parameters(callable: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(callable)
        .into_iter()
        .filter(|n| n.kind == "formalParameter" && n.children.iter().any(marks_array))
        .flat_map(|p| kids(p, "variableDeclaratorId"))
        .filter_map(|id| id.children.first().map(text))
        .collect()
}

/// An assignment that stores an array parameter in a field without copying it.
pub fn array_is_stored_directly() -> FindBoxed {
    Box::new(|root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "classBody") {
            let fields: BTreeSet<String> = class_members(visit.node)
                .into_iter()
                .filter_map(members::declaration)
                .filter(|d| d.kind == members::FIELD)
                .flat_map(field_names)
                .collect();
            for member in class_members(visit.node) {
                if holder_modifiers(member).iter().any(|w| w == "private") {
                    continue;
                }
                let callable = members::declaration(member)
                    .filter(|d| d.kind == members::METHOD || d.kind == members::CONSTRUCTOR);
                let Some(callable) = callable else {
                    continue;
                };
                let arrays = array_parameters(callable);
                for assignment in assignments(callable) {
                    let value = assignment_value(assignment);
                    let target = assignment_target(assignment);
                    let bare = target.strip_prefix("this.").unwrap_or(&target);
                    if arrays.contains(&value) && fields.contains(bare) {
                        found.push(Hit::with(assignment.span, value));
                    }
                }
            }
        }
        found
    })
}
