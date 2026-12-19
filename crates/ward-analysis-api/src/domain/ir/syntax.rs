//! The syntax tree that rules see.

use super::span::Span;
use std::borrow::Borrow;
use std::collections::BTreeMap;

/// One node of the syntax tree: a kind, the region it covers, named fields and children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    /// The grammar rule or token kind.
    pub kind: String,
    /// The region the node covers.
    pub span: Span,
    /// Extra facts of the node by name.
    pub fields: Fields,
    /// The nodes below this one, in source order.
    pub children: Vec<SyntaxNode>,
}

impl SyntaxNode {
    /// A node without fields or children.
    #[must_use]
    pub fn leaf(kind: impl Into<String>, span: Span) -> Self {
        Self {
            kind: kind.into(),
            span,
            fields: Fields::default(),
            children: Vec::new(),
        }
    }

    /// The number of nodes in the tree, this one included. It walks with its own stack, so a tree
    /// of any depth is counted.
    #[must_use]
    pub fn node_count(&self) -> u64 {
        let (mut count, mut pending) = (0, vec![self]);
        while let Some(node) = pending.pop() {
            count += 1;
            pending.extend(&node.children);
        }
        count
    }
}

/// The named facts of a node, ordered by name. A syntax tree holds millions of nodes that carry one
/// or two facts, so the facts sit in one exact-size array instead of a `BTreeMap`, whose smallest
/// node is over 500 bytes (#1207).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields(Vec<(String, String)>);

impl Fields {
    fn position<Q: ?Sized + Ord>(&self, key: &Q) -> Result<usize, usize>
    where
        String: Borrow<Q>,
    {
        self.0.binary_search_by(|(name, _)| name.borrow().cmp(key))
    }

    /// The value of `key`.
    #[must_use]
    pub fn get<Q: ?Sized + Ord>(&self, key: &Q) -> Option<&String>
    where
        String: Borrow<Q>,
    {
        self.position(key).ok().map(|at| &self.0[at].1)
    }

    /// Whether `key` has a value.
    #[must_use]
    pub fn contains_key<Q: ?Sized + Ord>(&self, key: &Q) -> bool
    where
        String: Borrow<Q>,
    {
        self.position(key).is_ok()
    }

    /// Sets `key`, returning the value it had.
    pub fn insert(&mut self, key: String, value: String) -> Option<String> {
        match self.position(key.as_str()) {
            Ok(at) => Some(std::mem::replace(&mut self.0[at].1, value)),
            Err(at) => {
                self.0.reserve_exact(1);
                self.0.insert(at, (key, value));
                None
            }
        }
    }

    /// Removes `key`, returning its value.
    pub fn remove<Q: ?Sized + Ord>(&mut self, key: &Q) -> Option<String>
    where
        String: Borrow<Q>,
    {
        self.position(key).ok().map(|at| self.0.remove(at).1)
    }

    /// The facts, ordered by name.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &String)> + Clone {
        self.0.iter().map(|(key, value)| (key, value))
    }

    /// The names, in order.
    pub fn keys(&self) -> impl Iterator<Item = &String> + Clone {
        self.0.iter().map(|(key, _)| key)
    }

    /// The values, in the order of their names.
    pub fn values(&self) -> impl Iterator<Item = &String> + Clone {
        self.0.iter().map(|(_, value)| value)
    }

    /// Drops every fact.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// How many facts there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no facts.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<(String, String)> for Fields {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(facts: I) -> Self {
        let mut fields = Self::default();
        facts.into_iter().for_each(|(key, value)| {
            fields.insert(key, value);
        });
        fields
    }
}

impl Extend<(String, String)> for Fields {
    fn extend<I: IntoIterator<Item = (String, String)>>(&mut self, facts: I) {
        facts.into_iter().for_each(|(key, value)| {
            self.insert(key, value);
        });
    }
}

impl<const N: usize> From<[(String, String); N]> for Fields {
    fn from(facts: [(String, String); N]) -> Self {
        facts.into_iter().collect()
    }
}

impl From<BTreeMap<String, String>> for Fields {
    fn from(facts: BTreeMap<String, String>) -> Self {
        Self(facts.into_iter().collect())
    }
}

impl std::ops::Index<&str> for Fields {
    /// A fact that is missing reads as the empty text.
    type Output = String;

    fn index(&self, key: &str) -> &String {
        static NONE: String = String::new();
        self.get(key).unwrap_or(&NONE)
    }
}

impl<'a> IntoIterator for &'a Fields {
    type Item = (&'a String, &'a String);
    type IntoIter = std::iter::Map<std::slice::Iter<'a, (String, String)>, fn(&'a (String, String)) -> (&'a String, &'a String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().map(|(key, value)| (key, value))
    }
}

impl IntoIterator for Fields {
    type Item = (String, String);
    type IntoIter = std::vec::IntoIter<(String, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_are_ordered_by_name_and_replace_a_value_of_the_same_name() {
        let mut fields = Fields::default();
        assert_eq!(fields.insert("b".to_owned(), "1".to_owned()), None);
        assert_eq!(fields.insert("a".to_owned(), "2".to_owned()), None);
        assert_eq!(fields.insert("b".to_owned(), "3".to_owned()), Some("1".to_owned()));
        assert_eq!(fields.keys().map(String::as_str).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(fields.get("b").map(String::as_str), Some("3"));
        assert!(fields.contains_key("a") && !fields.contains_key("c"));
        assert_eq!(fields.remove("a"), Some("2".to_owned()));
        assert_eq!(fields.len(), 1);
    }

    #[test]
    fn a_node_stays_small_because_a_project_holds_millions_of_them() {
        assert_eq!(std::mem::size_of::<Span>(), 24, "six 32-bit positions");
        assert!(std::mem::size_of::<SyntaxNode>() <= 96, "kind, span, facts and children");
    }

    #[test]
    fn a_node_with_one_fact_takes_far_less_than_a_btree_node() {
        let one = Fields::from([("text".to_owned(), "x".to_owned())]);
        assert_eq!(one.0.capacity(), 1, "exactly one slot");
        assert!(std::mem::size_of::<(String, String)>() < 100);
    }

    #[test]
    fn the_node_count_includes_every_node_of_a_tree_as_deep_as_it_is_wide() {
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        let mut deep = SyntaxNode::leaf("a", span);
        for _ in 0..5_000 {
            deep = SyntaxNode { children: vec![deep], ..SyntaxNode::leaf("b", span) };
        }
        let wide = SyntaxNode { children: vec![SyntaxNode::leaf("c", span), deep], ..SyntaxNode::leaf("d", span) };
        assert_eq!(wide.node_count(), 5_003);
    }
}
