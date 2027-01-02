//! The matches of a shape rule that another part of the file excuses, which the shape of the matched node cannot
//! say (#1414). Each rule keeps its shape; one walk of the file names the matched places to leave out, where the
//! source proves the advice wrong or leaves unknown a fact without which the guess is more often wrong than right.
mod declared;
mod expressions;
mod get_unwrap;
mod items;
mod iterators;
mod loops;
mod multiple_of;
mod opened;
mod processes;
mod randomness;
mod receivers;
mod semicolon;
mod types;
mod underscores;
mod unused_async;
mod unused_self;

pub use expressions::*;
pub use get_unwrap::*;
pub use iterators::*;
pub use items::*;
pub use loops::*;
pub use multiple_of::*;
pub use processes::*;
pub use randomness::*;
pub use receivers::*;
pub use semicolon::*;
pub use types::*;
pub use underscores::*;
pub use unused_async::*;
pub use unused_self::*;

use crate::domain::trees::{child, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// How far above a function the attributes written on its item can sit.
const ITEM_DEPTH: usize = 3;

/// A region of a file, by its start and end offset.
pub type Place = (usize, usize);

/// The places, among those the shape matched, at which the match is not reported.
pub type Excuse = fn(&SyntaxNode, &BTreeSet<Place>) -> BTreeSet<Place>;

struct Excusing {
    inner: Box<dyn RuleCheck>,
    excuse: Excuse,
}

/// The shape check `inner` without its matches at the places that `excuse` names. The file is walked only when the
/// shape matches.
#[must_use]
pub fn excusing(inner: Box<dyn RuleCheck>, excuse: Excuse) -> Box<dyn RuleCheck> {
    Box::new(Excusing { inner, excuse })
}

impl RuleCheck for Excusing {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        self.inner.needs()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.kept(root, self.inner.matches(root, unit))
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.kept(root, self.inner.matches_typed(root, unit, types))
    }
}

impl Excusing {
    fn kept(&self, root: &SyntaxNode, found: Vec<RuleMatch>) -> Vec<RuleMatch> {
        if found.is_empty() {
            return found;
        }
        let matched = found.iter().filter_map(|one| one.span.as_ref().map(|span| (span.start_offset(), span.end_offset()))).collect();
        let excused = (self.excuse)(root, &matched);
        found
            .into_iter()
            .filter(|one| !one.span.is_some_and(|span| excused.contains(&(span.start_offset(), span.end_offset()))))
            .collect()
    }
}

fn place(node: &SyntaxNode) -> Place {
    (node.span.start_offset(), node.span.end_offset())
}

/// Calls `see` for each node of the tree that covers a matched place, with its ancestors from the root down.
fn at_places<'a>(
    root: &'a SyntaxNode,
    matched: &BTreeSet<Place>,
    see: &mut dyn FnMut(&'a SyntaxNode, &[&'a SyntaxNode]),
) {
    fn walk<'a>(
        node: &'a SyntaxNode,
        above: &mut Vec<&'a SyntaxNode>,
        matched: &BTreeSet<Place>,
        see: &mut dyn FnMut(&'a SyntaxNode, &[&'a SyntaxNode]),
    ) {
        if matched.contains(&place(node)) {
            see(node, above);
        }
        above.push(node);
        node.children.iter().for_each(|below| walk(below, above, matched, see));
        above.pop();
    }
    walk(root, &mut Vec::new(), matched, see);
}

/// The name of each outer attribute written directly on `node`: `cfg`, `test`, `tokio::test`.
fn attributes(node: &SyntaxNode) -> impl Iterator<Item = String> + '_ {
    node.children
        .iter()
        .filter(|one| one.kind == "outerAttribute")
        .filter_map(|one| find(one, "simplePath"))
        .map(text)
}

/// The name a function declares.
fn function_name(function: &SyntaxNode) -> Option<String> {
    child(function, "identifier").map(name)
}

/// Whether the function takes `self`.
fn takes_self(function: &SyntaxNode) -> bool {
    child(function, "selfParam").is_some()
        || child(function, "functionParameters").is_some_and(|all| child(all, "selfParam").is_some())
}
