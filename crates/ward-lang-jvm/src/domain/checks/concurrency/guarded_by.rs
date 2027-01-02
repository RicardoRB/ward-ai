//! Access to a `@GuardedBy` field from a method that holds no lock.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    Member, annotation_simple_name, annotation_texts, field_names, holder_modifiers, members_of,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const LOCK_CALLS: [&str; 6] = [
    "lock",
    "lockInterruptibly",
    "tryLock",
    "readLock",
    "writeLock",
    "synchronized",
];

/// A string literal, with its content.
static QUOTED: LazyLock<Builtin> = LazyLock::new(|| Builtin::new("\"([^\"]*)\""));

fn guarded_fields(all: &[Member<'_>]) -> BTreeMap<String, String> {
    let mut guarded = BTreeMap::new();
    for member in all.iter().filter(|m| m.node.kind == members::FIELD) {
        let Some(annotation) = annotation_texts(member.holder)
            .into_iter()
            .find(|a| annotation_simple_name(a) == "GuardedBy")
        else {
            continue;
        };
        if let Some(found) = QUOTED.captures(&annotation) {
            for name in field_names(member.node) {
                guarded.insert(name, found.text(1).to_owned());
            }
        }
    }
    guarded
}

fn unlocked(method: &Member<'_>) -> bool {
    let annotated = annotation_texts(method.holder)
        .iter()
        .any(|a| matches!(annotation_simple_name(a), "GuardedBy" | "HoldsLock"));
    !annotated
        && !holder_modifiers(method.holder)
            .iter()
            .any(|m| m == "synchronized")
            && !leaves(method.node)
            .into_iter()
            .any(|l| LOCK_CALLS.contains(&leaf_text(l)))
}

fn own_access(all: &[&SyntaxNode], index: usize) -> bool {
    let qualified = index > 0 && leaf_text(all[index - 1]) == ".";
    !qualified || (index > 1 && leaf_text(all[index - 2]) == "this")
}

fn accesses(method: &SyntaxNode, guarded: &BTreeMap<String, String>) -> Vec<Hit> {
    let all = leaves(method);
    let declared: BTreeSet<String> = all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect();
    all.iter()
        .enumerate()
        .filter(|(_, leaf)| leaf.kind == "IDENTIFIER")
        .filter_map(|(index, leaf)| {
            let name = leaf_text(leaf);
            let lock = guarded
                .get(name)
                .filter(|_| !declared.contains(name) && own_access(&all, index))?;
            Some(Hit::with_limit(leaf.span, name, lock.as_str()))
        })
        .collect()
}

/// An unlocked access to a guarded field.
pub fn guarded_by(skip_private: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            let all = members_of(visit.node);
            let guarded = guarded_fields(&all);
            if guarded.is_empty() {
                continue;
            }
            for method in all.iter().filter(|m| m.node.kind == members::METHOD) {
                let private = holder_modifiers(method.holder)
                    .iter()
                    .any(|m| m == "private");
                if (!skip_private || !private) && unlocked(method) {
                    hits.extend(accesses(method.node, &guarded));
                }
            }
        }
        hits
    })
}
