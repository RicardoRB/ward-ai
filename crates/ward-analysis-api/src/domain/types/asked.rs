//! The spans that several rules of a file ask type facts about, found in one walk of its tree.

use super::unit::UnitTypeFacts;
use crate::domain::ir::{Span, SyntaxNode};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

/// The spans of the nodes of some kinds in one tree, in source order, with the kind of each.
#[derive(Debug, Default)]
pub struct AskedSpans {
    kinds: HashMap<String, usize>,
    spans: Vec<(Span, usize)>,
    /// The kinds of the nodes at each span key, built by the first restricted facts.
    by_key: OnceLock<HashMap<String, Vec<usize>>>,
}

impl AskedSpans {
    /// The spans of the nodes of `root` whose kind is in `node_kinds`.
    #[must_use]
    pub fn read(root: &SyntaxNode, node_kinds: &BTreeSet<&str>) -> Self {
        let kinds = node_kinds.iter().enumerate().map(|(id, kind)| ((*kind).to_owned(), id)).collect();
        let mut spans = Vec::new();
        collect(root, &kinds, &mut spans);
        Self { kinds, spans, by_key: OnceLock::new() }
    }

    /// The spans of the nodes whose kind is in `node_kinds`, in source order.
    #[must_use]
    pub fn of_kinds<'k>(&self, node_kinds: impl IntoIterator<Item = &'k str>) -> Vec<Span> {
        let wanted = self.wanted(node_kinds);
        self.spans.iter().filter(|(_, kind)| wanted[*kind]).map(|(span, _)| *span).collect()
    }

    /// For each kind by its number, whether it is in `node_kinds`.
    fn wanted<'k>(&self, node_kinds: impl IntoIterator<Item = &'k str>) -> Vec<bool> {
        let mut wanted = vec![false; self.kinds.len()];
        for kind in node_kinds {
            if let Some(id) = self.kinds.get(kind) {
                wanted[*id] = true;
            }
        }
        wanted
    }

    fn by_key(&self) -> &HashMap<String, Vec<usize>> {
        self.by_key.get_or_init(|| {
            let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
            for (span, kind) in &self.spans {
                by_key.entry(UnitTypeFacts::key(span)).or_default().push(*kind);
            }
            by_key
        })
    }
}

fn collect(node: &SyntaxNode, kinds: &HashMap<String, usize>, spans: &mut Vec<(Span, usize)>) {
    if let Some(id) = kinds.get(node.kind.as_str()) {
        spans.push((node.span, *id));
    }
    node.children.iter().for_each(|child| collect(child, kinds, spans));
}

/// The part of the asked spans that one rule asked about: the facts of the others are hidden from
/// it, so it sees what it would see had it asked alone.
#[derive(Debug, Clone)]
pub(super) struct OwnSpans {
    spans: Arc<AskedSpans>,
    own: Arc<[bool]>,
}

impl OwnSpans {
    pub(super) fn new<'k>(spans: &Arc<AskedSpans>, node_kinds: impl IntoIterator<Item = &'k str>) -> Self {
        Self { spans: Arc::clone(spans), own: spans.wanted(node_kinds).into() }
    }

    /// Whether the rule sees the facts at `key`: no other rule asked for them, or it did too.
    pub(super) fn shows(&self, key: &str) -> bool {
        self.spans.by_key().get(key).is_none_or(|kinds| kinds.iter().any(|kind| self.own[*kind]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{MoreFacts, SpanFacts};
    use std::collections::BTreeMap;

    const TEXT: &str = "a.b(c)";

    fn node(kind: &'static str, range: std::ops::Range<usize>, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind, Span::from_byte_range(TEXT, range).expect("span"));
        node.children = children.into();
        node
    }

    fn tree() -> SyntaxNode {
        node("call", 0..6, vec![node("name", 0..1, Vec::new()), node("argument", 4..5, vec![node("name", 4..5, Vec::new())])])
    }

    fn hidden() -> SpanFacts {
        SpanFacts { more: MoreFacts { hidden_cast: true, ..MoreFacts::default() }.into(), ..SpanFacts::default() }
    }

    fn known(spans: &[Span]) -> UnitTypeFacts {
        UnitTypeFacts::new(spans.iter().map(|span| (UnitTypeFacts::key(span), hidden())).collect())
    }

    #[test]
    fn the_spans_of_some_kinds_come_in_source_order() {
        let asked = AskedSpans::read(&tree(), &BTreeSet::from(["call", "name", "absent"]));
        let columns = |kinds: &[&str]| asked.of_kinds(kinds.iter().copied()).iter().map(Span::start_column).collect::<Vec<_>>();
        assert_eq!(columns(&["name", "call"]), [1, 1, 5]);
        assert_eq!(columns(&["name"]), [1, 5]);
        assert!(columns(&["absent", "argument"]).is_empty());
    }

    #[test]
    fn a_rule_sees_the_facts_of_the_spans_it_asked_about_and_not_those_of_another_rule() {
        let root = tree();
        let asked = Arc::new(AskedSpans::read(&root, &BTreeSet::from(["call", "name", "argument"])));
        let all = known(&asked.of_kinds(["call", "name", "argument"]));
        let own = all.clone().asked_by(&asked, ["argument"]);
        assert!(!own.hidden_cast(&root.span), "the call is another rule's");
        assert!(!own.hidden_cast(&root.children[0].span), "the receiver is another rule's");
        // The name inside the argument has the same span, so the facts of the argument are its facts.
        assert!(own.hidden_cast(&root.children[1].children[0].span));
        assert!(all.hidden_cast(&root.span), "the shared facts stay whole");
    }

    #[test]
    fn facts_are_empty_for_a_rule_that_sees_none_of_them() {
        let root = tree();
        let asked = Arc::new(AskedSpans::read(&root, &BTreeSet::from(["call", "argument"])));
        let all = known(&[root.span]);
        assert!(all.clone().asked_by(&asked, ["argument"]).is_empty());
        assert!(!all.clone().asked_by(&asked, ["call"]).is_empty());
        assert_eq!(all.clone().asked_by(&asked, ["argument"]), UnitTypeFacts::default());
        assert_eq!(all.clone().asked_by(&asked, ["call"]), all);
    }

    #[test]
    fn a_fact_at_a_key_no_rule_asked_about_stays_visible() {
        let root = tree();
        let asked = Arc::new(AskedSpans::read(&root, &BTreeSet::from(["call", "argument"])));
        let start = BTreeMap::from([(UnitTypeFacts::start_key(&root.span), hidden())]);
        assert!(UnitTypeFacts::new(start).asked_by(&asked, ["argument"]).hidden_cast(&root.span));
    }
}
