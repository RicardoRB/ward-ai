//! Casts between types a rule lists.
use crate::domain::tree_shapes::CAST_PARTS;
use crate::domain::checks::dominance::{dominated, member_start, written_targets};
use crate::domain::checks::jnodes::{kid, simple_name};
use crate::domain::checks::fields::replaced_field::replaced_by_call;
use crate::domain::checks::finder_checks::TypedFind;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

// ---- cast-types ----

/// What `cast-types` reads.
#[must_use]
pub fn cast_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Type])
}

/// Whether an `instanceof` of the same value and the type of the cast dominates the cast, and
/// nothing in the member, nor a method it calls in between, assigns the value.
fn narrowed(ancestors: &[&SyntaxNode], cast: &SyntaxNode) -> bool {
    let [_, ty, _, value] = cast.children.as_slice() else {
        return false;
    };
    let raw = |written: &str| simple_name(written.split('<').next().unwrap_or_default()).to_owned();
    let target = raw(&text(ty));
    let subject = text(value);
    let assigned = member_start(ancestors).is_some_and(|at| {
        written_targets(ancestors[at]).iter().any(|(written, _)| text(written) == subject)
    });
    let named = match value.children.as_slice() {
        [primary] => primary.kind == "primary" && kid(primary, "identifier").is_some(),
        [owner, _, member] => text(owner) == "this" && member.kind == "identifier",
        _ => false,
    };
    named
        && !assigned
        && dominated(ancestors, cast, &|condition, truth| {
            truth
                && matches!(condition.children.as_slice(), [tested, word, checked, ..]
                    if text(word) == "instanceof" && text(tested) == subject && raw(&text(checked)) == target)
                && !replaced_by_call(ancestors, cast, &subject, condition.span.end_offset())
        })
}

/// A cast between two listed types.
pub fn cast_types(from: BTreeSet<String>, to: BTreeSet<String>) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| {
                let parts = &visit.node.children;
                parts.len() == CAST_PARTS
                    && parts[1].kind == "typeType"
                    && to.contains(simple_name(
                        text(&parts[1]).split('<').next().unwrap_or_default(),
                    ))
                    && types
                        .type_of(&parts[3].span)
                        .is_some_and(|ty| ty.array_depth == 0 && from.contains(&ty.name))
            })
            // Asked of the listed casts alone: it reads the member around the node.
            .filter(|visit| !narrowed(&visit.ancestors, visit.node))
            .map(|visit| visit.node.span)
            .collect()
    })
}
