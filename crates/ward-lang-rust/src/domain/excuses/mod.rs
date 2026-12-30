//! The matches of a shape rule that another part of the file excuses, which the shape of the matched node cannot
//! say (#1414). Each rule keeps its shape; one walk of the file names the matched places to leave out, where the
//! source proves the advice wrong or leaves unknown a fact without which the guess is more often wrong than right.
mod declared;
mod expressions;
mod get_unwrap;
mod items;
mod loops;
mod multiple_of;
mod processes;
mod randomness;
mod receivers;
mod semicolon;
mod underscores;
mod unused_async;
mod unused_self;

pub use expressions::{as_ptr_cast_mut, assign_op_pattern, assigning_clones, manual_bit_width, manual_inspect, ok_expect};
pub use get_unwrap::get_unwrap;
pub use items::{explicit_outlives_requirements, macro_metavars_in_unsafe, used_underscore_items};
pub use loops::{explicit_iter_loop, needless_range_loop, while_immutable_condition, while_let_on_iterator};
pub use multiple_of::is_multiple_of;
pub use processes::zombie_processes;
pub use randomness::insecure_random;
pub use receivers::{iter_count, redundant_as_str, seek_to_start};
pub use semicolon::unnecessary_semicolon;
pub use underscores::used_underscore_binding;
pub use unused_async::unused_async;
pub use unused_self::unused_self;

use crate::domain::trees::{child, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// A region of a file, by its start and end offset.
pub type Place = (usize, usize);

/// The places, among those the shape matched, at which the match is not reported.
pub type Excuse = fn(&SyntaxNode, &BTreeSet<Place>, &UnitTypeFacts) -> BTreeSet<Place>;

struct Excusing {
    inner: Box<dyn RuleCheck>,
    excuse: Excuse,
    typed: bool,
}

/// The shape check `inner` without its matches at the places that `excuse` names. The file is walked only when the
/// shape matches.
#[must_use]
pub fn excusing(inner: Box<dyn RuleCheck>, excuse: Excuse) -> Box<dyn RuleCheck> {
    Box::new(Excusing { inner, excuse, typed: false })
}

/// Like [`excusing`], for an excuse that also asks the type facts of expressions.
#[must_use]
pub fn excusing_typed(inner: Box<dyn RuleCheck>, excuse: Excuse) -> Box<dyn RuleCheck> {
    Box::new(Excusing { inner, excuse, typed: true })
}

impl RuleCheck for Excusing {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        if self.typed {
            FactNeed::of(&["expression", "pathExpression", "literalExpression"], &[FactKind::Type])
        } else {
            self.inner.needs()
        }
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.kept(root, self.inner.matches(root, unit), &UnitTypeFacts::default())
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.kept(root, self.inner.matches_typed(root, unit, types), types)
    }
}

impl Excusing {
    fn kept(&self, root: &SyntaxNode, found: Vec<RuleMatch>, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        if found.is_empty() {
            return found;
        }
        let matched = found.iter().filter_map(|one| one.span.as_ref().map(|span| (span.start_offset(), span.end_offset()))).collect();
        let excused = (self.excuse)(root, &matched, types);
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
