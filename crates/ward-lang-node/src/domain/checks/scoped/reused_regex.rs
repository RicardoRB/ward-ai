//! A regular expression literal that a function builds again at each call, where one built once
//! would do the same. A global or sticky expression keeps the position where `exec` and `test` left
//! it, so sharing it changes what they find; `match`, `replace` and their kin start at the beginning
//! each time, so a global expression that only they take is reported.

use super::support::{leaf_texts, nodes_of};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The methods of a string that carry no position from one call to the next.
const RESTARTING: [&str; 6] = ["match", "matchAll", "replace", "replaceAll", "search", "split"];

/// The check over the literals that `inner` finds.
#[derive(Debug, Clone)]
pub struct ReusedRegexCheck<C>(C);

impl<C> ReusedRegexCheck<C> {
    /// The check over the findings of `inner`.
    #[must_use]
    pub const fn new(inner: C) -> Self {
        Self(inner)
    }
}

impl<C: RuleCheck> RuleCheck for ReusedRegexCheck<C> {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let flags = flags_by_start(root);
        let restarted = restarted_starts(root);
        let mut found = self.0.matches(root, unit);
        found.retain(|matched| {
            matched.span.is_none_or(|span| match flags.get(&span.start_offset()) {
                Some(flags) if flags.contains('y') => false,
                Some(flags) if flags.contains('g') => restarted.contains(&span.start_offset()),
                _ => true,
            })
        });
        found
    }
}

/// The flags of each regular expression literal, by its start.
fn flags_by_start(root: &SyntaxNode) -> BTreeMap<usize, String> {
    nodes_of(root, "RegularExpressionLiteral")
        .into_iter()
        .filter_map(|literal| {
            let written = leaf_texts(literal).concat();
            let (_, flags) = written.rsplit_once('/')?;
            Some((literal.span.start_offset(), flags.to_owned()))
        })
        .collect()
}

/// The starts of the expressions that only a restarting method takes: its first argument, or the
/// value of a variable whose name the file writes nowhere else than as such an argument.
fn restarted_starts(root: &SyntaxNode) -> BTreeSet<usize> {
    let mut starts: BTreeSet<usize> = nodes_of(root, "singleExpression")
        .into_iter()
        .filter_map(restarted_argument)
        .map(|argument| argument.span.start_offset())
        .collect();
    let mut written: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for name in nodes_of(root, "Identifier") {
        written.entry(leaf_texts(name).concat()).or_default().push(name.span.start_offset());
    }
    for declaration in nodes_of(root, "variableDeclaration") {
        let [name, _, value] = declaration.children.as_slice() else {
            continue;
        };
        let others: Vec<usize> = written
            .get(&leaf_texts(name).concat())
            .map(|places| places.iter().copied().filter(|at| *at != name.span.start_offset()).collect())
            .unwrap_or_default();
        if !others.is_empty() && others.iter().all(|at| starts.contains(at)) {
            starts.insert(value.span.start_offset());
        }
    }
    starts
}

/// The first argument of a call of a restarting method.
fn restarted_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, arguments] = call.children.as_slice() else {
        return None;
    };
    if arguments.kind != "arguments" || !RESTARTING.contains(&leaf_texts(callee).last()?.as_str()) {
        return None;
    }
    let list = arguments.children.get(1)?;
    if list.kind == "argumentList" { list.children.first() } else { Some(list) }
}
