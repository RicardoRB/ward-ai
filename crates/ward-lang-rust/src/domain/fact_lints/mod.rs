//! The checks that read the type facts of Rust files (#681): each reports a place only where the
//! facts say what its decision rests on, and nothing where a type or a target is unknown.
mod batch14;
mod blocks_and_numbers;
mod clamp;
mod expression_types;
mod expressions;
mod gate;
mod format;
mod indexing;
mod peekable;
mod receivers;
mod refined;
mod resolution;
mod resolved;
mod shapes;
mod slicing;
mod typed;
mod uninhabited;
mod usage;
mod zombie;

pub use peekable::*;
pub use receivers::*;
pub use refined::*;
pub use batch14::*;
pub use expression_types::*;
pub use expressions::*;
pub use resolution::*;
pub use resolved::*;
pub use blocks_and_numbers::*;
pub use format::*;
pub use gate::*;
pub use clamp::*;
pub use slicing::*;
pub use indexing::*;
pub use zombie::*;
pub use uninhabited::*;
pub use typed::*;
pub use usage::*;

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, Resolved, UnitTypeFacts};
use std::collections::BTreeSet;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// Finds the places of one check in a tree, given the facts of its unit.
type Find = fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>;

/// A check that reports its message at each place its finder returns. Without facts it reports
/// nothing, because only [`RuleCheck::matches_typed`] runs it.
struct FactCheck {
    message: String,
    need: FactNeed,
    find: Find,
}

impl FactCheck {
    fn boxed(message: String, kinds: &[&str], find: Find) -> Box<dyn RuleCheck> {
        Box::new(Self { message, need: FactNeed::of(kinds, &[FactKind::Type, FactKind::Call, FactKind::Members]), find })
    }
}

impl RuleCheck for FactCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut spans = (self.find)(root, types);
        spans.sort_by_key(|span| (span.start_line(), span.start_column()));
        spans.dedup();
        spans.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

/// The kinds whose spans most checks ask the facts about.
const EXPRESSIONS: [&str; 3] = ["expression", "pathExpression", "literalExpression"];

/// A check that reports every node of `kinds` that the compiler's resolution marks with `fact`
/// (#1248). Where the facts are missing it reports nothing.
struct ResolvedCheck {
    message: String,
    need: FactNeed,
    fact: Resolved,
}

impl RuleCheck for ResolvedCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        collect_resolved(root, &self.need.node_kinds, types, self.fact, &mut found);
        found.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn collect_resolved(node: &SyntaxNode, kinds: &BTreeSet<String>, types: &UnitTypeFacts, fact: Resolved, found: &mut Vec<Span>) {
    if kinds.contains(node.kind.as_str()) && types.at(&node.span).more.resolved.contains(&fact) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| collect_resolved(child, kinds, types, fact, found));
}

pub(super) fn resolved(message: String, kinds: &[&str], fact: Resolved) -> Box<dyn RuleCheck> {
    Box::new(ResolvedCheck { message, need: FactNeed::of(kinds, &[FactKind::Resolution]), fact })
}
