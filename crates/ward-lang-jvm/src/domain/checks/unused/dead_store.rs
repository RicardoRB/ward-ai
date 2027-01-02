//! Narrows the dead stores of the unused-assignment check to a kind that SpotBugs reports on its
//! own: a store of the literal `null`, or a store to a local variable that has the name of a field
//! of its class. A dead store whose declaration the tree does not show is left out.

use crate::domain::checks::jnodes::{field_names, members_of};
use crate::domain::checks::jsyntax::{assignment_target, assignment_value, is_assignment};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{
    RuleCheck, UnitViews, UnusedAssignmentCheck, Visit, text, visits,
};
use ward_analysis_engine::domain::rule::RuleMatch;

const DECLARATOR: &str = "variableDeclarator";
const CLASS_DECLARATION: &str = "classDeclaration";
const FIELD_DECLARATION: &str = "fieldDeclaration";
const ASSIGN: &str = "'='";
const DECLARATOR_PARTS: usize = 3;
const NULL_LITERAL: &str = "null";

/// Which dead stores are reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A dead store of `null`.
    Null,
    /// A dead store to a local variable named like a field of the enclosing class.
    ShadowsField,
}

/// The check: the dead stores of one kind.
pub struct DeadStoreCheck {
    kind: Kind,
    dead: UnusedAssignmentCheck,
}

impl DeadStoreCheck {
    /// A check of `kind` with the message of the rule.
    #[must_use]
    pub const fn new(kind: Kind, message: String) -> Self {
        Self {
            kind,
            dead: UnusedAssignmentCheck::new(message),
        }
    }

    fn accepts(&self, store: &Store) -> bool {
        match self.kind {
            Kind::Null => store.value == NULL_LITERAL,
            Kind::ShadowsField => store.shadows_field,
        }
    }
}

impl RuleCheck for DeadStoreCheck {
    /// Finds nothing: without the graphs of the unit the check has nothing to read.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let stores = stores(root);
        self.dead
            .matches_viewed(root, unit, views)
            .into_iter()
            .filter(|hit| {
                stores.iter().any(|store| {
                    hit.span
                        .is_some_and(|span| span.start_offset() == store.offset)
                        && self.accepts(store)
                })
            })
            .collect()
    }
}

/// A write of a variable that the tree shows: where the name starts and what is written.
struct Store {
    offset: usize,
    value: String,
    shadows_field: bool,
}

fn stores(root: &SyntaxNode) -> Vec<Store> {
    visits(root, &|kind| kind == DECLARATOR || kind == "expression")
        .iter()
        .filter_map(|visit| {
            if visit.node.kind == DECLARATOR {
                declarator(visit)
            } else if is_assignment(visit.node) {
                assignment(visit)
            } else {
                None
            }
        })
        .collect()
}

fn declarator(visit: &Visit<'_>) -> Option<Store> {
    let parts = &visit.node.children;
    if parts.len() != DECLARATOR_PARTS || parts[1].kind != ASSIGN {
        return None;
    }
    Some(Store {
        offset: parts[0].span.start_offset(),
        value: text(&parts[2]),
        shadows_field: field_set(visit).contains(&text(&parts[0])),
    })
}

fn assignment(visit: &Visit<'_>) -> Option<Store> {
    let node = visit.node;
    if node.children[1].kind != ASSIGN {
        return None;
    }
    Some(Store {
        offset: node.children[0].span.start_offset(),
        value: assignment_value(node),
        shadows_field: field_set(visit).contains(&assignment_target(node)),
    })
}

/// The names of the fields of the nearest enclosing class.
fn field_set(visit: &Visit<'_>) -> BTreeSet<String> {
    let Some(class) = visit
        .ancestors
        .iter()
        .rev()
        .find(|node| node.kind == CLASS_DECLARATION)
    else {
        return BTreeSet::new();
    };
    members_of(class)
        .iter()
        .filter(|member| member.node.kind == FIELD_DECLARATION)
        .flat_map(|member| field_names(member.node))
        .collect()
}
