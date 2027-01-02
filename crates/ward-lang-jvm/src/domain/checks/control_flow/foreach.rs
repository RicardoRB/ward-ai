//! The `for-loop-can-be-foreach` check: a counting loop whose index only reads elements.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::control_flow::foreach_mutation::Loop;
use crate::domain::checks::finder_checks::all_descendants;
use crate::domain::checks::written_names::is_word;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The group of the loop bound that holds `.size()` or `.length`.
const SUFFIX_GROUP: usize = 3;

const ITERABLES: [&str; 3] = [
    "java.lang.Iterable",
    "java.util.Collection",
    "java.util.List",
];
const ASSIGNED: &str = "(?!(?:[-+*/%&|^]|<<|>>>?)?=(?!=)|\\+\\+|--)";
const CONTROL_PARTS: usize = 3;
const EXPRESSION: &str = "expression";

/// Reports a loop `for (int i = 0; i < c.size(); i++)` that only reads `c.get(i)` or `c[i]` and
/// does not change `c`.
pub struct ForeachCheck {
    message: String,
    bound: Builtin,
}

impl ForeachCheck {
    /// The check; `{value}` in the message is the collection.
    #[must_use]
    pub fn new(message: String) -> Self {
        let bound = Builtin::new("^([A-Za-z_]\\w*)<([A-Za-z_][\\w.]*)(\\.size\\(\\)|\\.length)$");
        Self { message, bound }
    }

    fn loops(&self, root: &SyntaxNode, types: Option<&UnitTypeFacts>) -> Vec<RuleMatch> {
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|visit| {
                let chain = visit.chain();
                let control = visit
                    .node
                    .children
                    .iter()
                    .find(|c| c.kind == "forControl")?;
                let collection = self.collection_of(control, &chain, types)?;
                Some(RuleMatch::at(
                    visit.node.span,
                    self.message.replace("{value}", &collection),
                ))
            })
            .collect()
    }

    fn collection_of(
        &self,
        control: &SyntaxNode,
        chain: &[&SyntaxNode],
        types: Option<&UnitTypeFacts>,
    ) -> Option<String> {
        let parts: Vec<&SyntaxNode> = control
            .children
            .iter()
            .filter(|c| !c.kind.starts_with('\''))
            .collect();
        if parts.len() < CONTROL_PARTS || parts[0].kind != "forInit" {
            return None;
        }
        let index = index_name(parts[0]);
        if !counts_up_from_zero(&parts, &index) {
            return None;
        }
        let bound = self.bound.whole_captures(&text(parts[1]))?;
        if bound.text(1) != index {
            return None;
        }
        let collection = bound.text(2).to_owned();
        let body = chain.last()?.children.last()?;
        let array = bound.text(SUFFIX_GROUP) == ".length";
        let walked = Loop { body, chain, collection: &collection, index: &index, array };
        (only_reads(body, &index, &collection, types, array) && !walked.changes_collection(types))
            .then_some(collection)
    }
}

fn index_name(init: &SyntaxNode) -> String {
    all_descendants(init)
        .into_iter()
        .find(|n| n.kind == "variableDeclarator")
        .and_then(|d| {
            all_descendants(d)
                .into_iter()
                .find(|n| n.kind == "identifier")
        })
        .map(text)
        .unwrap_or_default()
}

/// Whether `init` is the declaration or the assignment `index=0`, after a type or a qualifier.
fn starts_at_zero(init: &str, index: &str) -> bool {
    init.strip_suffix("=0")
        .and_then(|target| target.strip_suffix(index))
        .is_some_and(|before| before.chars().all(|c| is_word(c) || c == '.'))
}

fn counts_up_from_zero(parts: &[&SyntaxNode], index: &str) -> bool {
    let update = text(parts[2]);
    !index.is_empty()
        && starts_at_zero(&text(parts[0]), index)
        && (update == format!("{index}++") || update == format!("++{index}"))
}

fn only_reads(
    body: &SyntaxNode,
    index: &str,
    collection: &str,
    types: Option<&UnitTypeFacts>,
    array: bool,
) -> bool {
    let named = all_descendants(body)
        .into_iter()
        .filter(|n| n.kind == "identifier" && text(n) == index)
        .count();
    let reads = Builtin::new(&format!(
        "(?<![\\w.])\\Q{collection}\\E(\\[\\Q{index}\\E\\]|\\.get\\(\\Q{index}\\E\\)){ASSIGNED}"
    ));
    let written = text(body);
    let allowed = reads.captures_all(&written).len();
    // An array element at another index, such as a compaction `a[n++] = a[i]`, is not a read of the element.
    let other_index = array && written.matches(&format!("{collection}[")).count() != allowed;
    allowed > 0 && allowed == named && !other_index && (array || iterable(body, collection, types))
}

fn iterable(body: &SyntaxNode, collection: &str, types: Option<&UnitTypeFacts>) -> bool {
    types.is_some_and(|facts| {
        all_descendants(body)
            .into_iter()
            .filter(|n| {
                n.kind == EXPRESSION && n.children.len() > 1 && text(&n.children[0]) == collection
            })
            .any(|n| is_iterable(&n.children[0], facts))
    })
}

fn is_iterable(receiver: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&receiver.span)
        .is_some_and(|ty| ITERABLES.contains(&ty.name.as_str()))
        || types.members_of(&receiver.span).is_some_and(|m| {
            m.ancestors
                .iter()
                .any(|ty| ITERABLES.contains(&ty.name.as_str()))
        })
}

impl RuleCheck for ForeachCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        self.loops(root, None)
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Members, FactKind::Call])
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        self.loops(root, Some(types))
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

#[cfg(test)]
mod tests {
    use super::starts_at_zero;
    use ward_analysis_engine::domain::regex::Builtin;

    #[test]
    fn a_start_at_zero_is_what_the_pattern_of_the_name_matches() {
        let mut starts = 0;
        for index in ["i", "i$", "é"] {
            let expected = Builtin::new(&format!("[\\w.]*\\Q{index}\\E=0"));
            for before in ["", "int", "java.lang.Integer", "final int", "List<", "$", "é"] {
                for name in [index, "j", ""] {
                    for after in ["=0", "=1", "=00", "==0", "=0,n=9", ""] {
                        let init = format!("{before}{name}{after}");
                        let matched = expected.is_whole_match(&init);
                        assert_eq!(starts_at_zero(&init, index), matched, "{init}");
                        starts += usize::from(matched);
                    }
                }
            }
        }
        assert!(starts > 0);
    }
}
