//! The syntax tree that rules see.

use super::span::Span;
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// One node of the syntax tree: a kind, the region it covers, named fields and children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    /// The grammar rule or token kind.
    pub kind: Kind,
    /// The region the node covers.
    pub span: Span,
    /// Extra facts of the node by name.
    pub fields: Fields,
    /// The nodes below this one, in source order.
    pub children: Children,
}

impl SyntaxNode {
    /// A node without fields or children.
    #[must_use]
    pub fn leaf(kind: impl Into<Kind>, span: Span) -> Self {
        Self {
            kind: kind.into(),
            span,
            fields: Fields::default(),
            children: Children::default(),
        }
    }

    /// The first direct child of `kind`.
    #[must_use]
    pub fn child(&self, kind: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.kind == kind)
    }

    /// The direct children of `kind`, in source order.
    pub fn children_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children.iter().filter(move |child| child.kind == kind)
    }

    /// The first node of `kind` at or below this one, in source order: this node itself when it is
    /// of `kind`.
    #[must_use]
    pub fn find_kind(&self, kind: &str) -> Option<&Self> {
        if self.kind == kind {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find_kind(kind))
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

/// The grammar rule or token kind of a node. A grammar names its kinds with static text, which
/// every node of that kind borrows, and a kind made while parsing is shared by the nodes of that
/// kind (see [`KindNames`]): a tree of millions of nodes then holds no copy of a kind name for each
/// node (#1300). It reads, compares, orders and prints as its text.
#[derive(Clone)]
pub struct Kind(Name);

#[derive(Clone)]
enum Name {
    Static(&'static str),
    Shared(Arc<str>),
}

impl Kind {
    /// The kind named `name`, a grammar's static text.
    #[must_use]
    pub const fn of(name: &'static str) -> Self {
        Self(Name::Static(name))
    }

    /// The name of the kind.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Name::Static(name) => name,
            Name::Shared(name) => name,
        }
    }
}

impl Default for Kind {
    fn default() -> Self {
        Self::of("")
    }
}

impl PartialEq for Kind {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Kind {}

impl PartialOrd for Kind {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Kind {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl std::hash::Hash for Kind {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

/// The kinds a parse makes from text, each name made once and shared by every node of that kind.
#[derive(Default)]
pub struct KindNames(std::collections::HashMap<Box<str>, Kind>);

impl KindNames {
    /// The kind named `name`, shared with every other kind of that name this parse made.
    pub fn kind(&mut self, name: &str) -> Kind {
        if let Some(kind) = self.0.get(name) {
            return kind.clone();
        }
        let kind = Kind(Name::Shared(Arc::from(name)));
        self.0.insert(name.into(), kind.clone());
        kind
    }
}

impl Deref for Kind {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for Kind {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for Kind {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Debug for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), formatter)
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), formatter)
    }
}

impl From<&'static str> for Kind {
    fn from(name: &'static str) -> Self {
        Self::of(name)
    }
}

impl From<String> for Kind {
    fn from(name: String) -> Self {
        Self(Name::Shared(Arc::from(name)))
    }
}

impl From<&String> for Kind {
    fn from(name: &String) -> Self {
        Self(Name::Shared(Arc::from(name.as_str())))
    }
}

impl From<Kind> for String {
    fn from(kind: Kind) -> Self {
        kind.as_str().to_owned()
    }
}

impl PartialEq<str> for Kind {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Kind {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Kind {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<Kind> for str {
    fn eq(&self, other: &Kind) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<Kind> for &str {
    fn eq(&self, other: &Kind) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<Kind> for String {
    fn eq(&self, other: &Kind) -> bool {
        *self == other.as_str()
    }
}

/// The nodes below a node. A clone shares them until one of the copies changes, so the graphs of a
/// file, which hold the statements of its tree, cost one node each and not a copy of the subtree
/// (#1300). It reads as a slice; a change to the nodes of a shared list copies the list first.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Children(Option<Arc<[SyntaxNode]>>);

impl Children {
    /// The nodes as a list that this value alone holds, to change in place.
    fn listed(&mut self) -> Vec<SyntaxNode> {
        std::mem::take(&mut self.0).map_or_else(Vec::new, |shared| shared.to_vec())
    }

    /// Changes the list of nodes with `change`. shortcut: the list is copied as a whole, so a loop
    /// of changes to one list costs the square of its length; build a `Vec` and convert it with
    /// `into()` instead.
    pub fn change<T>(&mut self, change: impl FnOnce(&mut Vec<SyntaxNode>) -> T) -> T {
        let mut nodes = self.listed();
        let result = change(&mut nodes);
        *self = nodes.into();
        result
    }

    /// The nodes, in source order.
    #[must_use]
    pub fn as_slice(&self) -> &[SyntaxNode] {
        self
    }

    /// Adds `node` after the others.
    pub fn push(&mut self, node: SyntaxNode) {
        self.change(|nodes| nodes.push(node));
    }
}

impl Deref for Children {
    type Target = [SyntaxNode];

    fn deref(&self) -> &[SyntaxNode] {
        self.0.as_deref().unwrap_or(&[])
    }
}

impl DerefMut for Children {
    fn deref_mut(&mut self) -> &mut [SyntaxNode] {
        let Some(shared) = self.0.as_mut() else { return &mut [] };
        if Arc::get_mut(shared).is_none() {
            *shared = shared.iter().cloned().collect();
        }
        Arc::get_mut(shared).unwrap_or(&mut [])
    }
}

impl fmt::Debug for Children {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

impl From<Vec<SyntaxNode>> for Children {
    fn from(nodes: Vec<SyntaxNode>) -> Self {
        Self((!nodes.is_empty()).then(|| Arc::from(nodes)))
    }
}

impl FromIterator<SyntaxNode> for Children {
    fn from_iter<I: IntoIterator<Item = SyntaxNode>>(nodes: I) -> Self {
        nodes.into_iter().collect::<Vec<_>>().into()
    }
}

impl Extend<SyntaxNode> for Children {
    fn extend<I: IntoIterator<Item = SyntaxNode>>(&mut self, nodes: I) {
        self.change(|listed| listed.extend(nodes));
    }
}

/// Drops the nodes below a node with a stack of its own, as deep as the tree is: the frames of a
/// recursive drop of a tree thousands of levels deep overflow the stack of a worker.
impl Drop for Children {
    fn drop(&mut self) {
        let mut pending = Vec::new();
        take_below(self, &mut pending);
        while let Some(mut lower) = pending.pop() {
            take_below(&mut lower, &mut pending);
        }
    }
}

/// Moves the lists below the nodes of `children`, when nothing else holds them, into `pending`.
fn take_below(children: &mut Children, pending: &mut Vec<Children>) {
    if let Some(nodes) = children.0.as_mut().and_then(Arc::get_mut) {
        pending.extend(nodes.iter_mut().filter(|node| !node.children.is_empty()).map(|node| std::mem::take(&mut node.children)));
    }
}

impl IntoIterator for Children {
    type Item = SyntaxNode;
    type IntoIter = std::vec::IntoIter<SyntaxNode>;

    fn into_iter(mut self) -> Self::IntoIter {
        self.listed().into_iter()
    }
}

impl<'a> IntoIterator for &'a Children {
    type Item = &'a SyntaxNode;
    type IntoIter = std::slice::Iter<'a, SyntaxNode>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut Children {
    type Item = &'a mut SyntaxNode;
    type IntoIter = std::slice::IterMut<'a, SyntaxNode>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl PartialEq<Vec<SyntaxNode>> for Children {
    fn eq(&self, other: &Vec<SyntaxNode>) -> bool {
        **self == **other
    }
}

/// The named facts of a node, ordered by name. A syntax tree holds millions of nodes that carry one
/// or two facts, so the facts sit in one exact-size array instead of a `BTreeMap`, whose smallest
/// node is over 500 bytes (#1207); a node without facts holds no array, and a name is a [`Kind`],
/// so the static name a frontend writes (such as `text`) is not copied for each node (#1300).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields(Option<Box<[(Kind, String)]>>);

// Reading the facts of a node.
impl Fields {
    fn entries(&self) -> &[(Kind, String)] {
        self.0.as_deref().unwrap_or_default()
    }

    fn position(&self, key: &str) -> Result<usize, usize> {
        self.entries().binary_search_by(|(name, _)| name.as_str().cmp(key))
    }

    /// The value of `key`.
    #[must_use]
    pub fn get<Q: ?Sized + Borrow<str>>(&self, key: &Q) -> Option<&String> {
        self.position(key.borrow()).ok().map(|at| &self.entries()[at].1)
    }

    /// Whether `key` has a value.
    #[must_use]
    pub fn contains_key<Q: ?Sized + Borrow<str>>(&self, key: &Q) -> bool {
        self.position(key.borrow()).is_ok()
    }

    /// The facts, ordered by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &String)> + Clone {
        self.entries().iter().map(|(key, value)| (key.as_str(), value))
    }

    /// The names, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> + Clone {
        self.entries().iter().map(|(key, _)| key.as_str())
    }

    /// The values, in the order of their names.
    pub fn values(&self) -> impl Iterator<Item = &String> + Clone {
        self.entries().iter().map(|(_, value)| value)
    }

    /// How many facts there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries().len()
    }

    /// Whether there are no facts.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }
}

// Changing the facts of a node.
impl Fields {
    /// Changes the facts as a list, kept exact-size and absent when empty.
    fn change<T>(&mut self, change: impl FnOnce(&mut Vec<(Kind, String)>) -> T) -> T {
        let mut entries = self.0.take().map(Vec::from).unwrap_or_default();
        let result = change(&mut entries);
        self.0 = (!entries.is_empty()).then(|| entries.into_boxed_slice());
        result
    }

    /// Sets `key`, returning the value it had.
    pub fn insert(&mut self, key: impl Into<Kind>, value: String) -> Option<String> {
        let key = key.into();
        match self.position(key.as_str()) {
            Ok(at) => self.0.as_mut().map(|entries| std::mem::replace(&mut entries[at].1, value)),
            Err(at) => {
                self.change(|entries| entries.insert(at, (key, value)));
                None
            }
        }
    }

    /// Removes `key`, returning its value.
    pub fn remove<Q: ?Sized + Borrow<str>>(&mut self, key: &Q) -> Option<String> {
        let at = self.position(key.borrow()).ok()?;
        Some(self.change(|entries| entries.remove(at).1))
    }

    /// Drops every fact.
    pub fn clear(&mut self) {
        self.0 = None;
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
        facts.into_iter().collect()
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
    type Item = (&'a str, &'a String);
    type IntoIter = std::iter::Map<std::slice::Iter<'a, (Kind, String)>, fn(&'a (Kind, String)) -> (&'a str, &'a String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries().iter().map(|(key, value)| (key.as_str(), value))
    }
}

impl IntoIterator for Fields {
    type Item = (String, String);
    type IntoIter = std::iter::Map<std::vec::IntoIter<(Kind, String)>, fn((Kind, String)) -> (String, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.map(Vec::from).unwrap_or_default().into_iter().map(|(key, value)| (key.into(), value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_are_ordered_by_name_and_replace_a_value_of_the_same_name() {
        let mut fields = Fields::default();
        assert_eq!(fields.insert("b", "1".to_owned()), None);
        assert_eq!(fields.insert("a", "2".to_owned()), None);
        assert_eq!(fields.insert("b", "3".to_owned()), Some("1".to_owned()));
        assert_eq!(fields.keys().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(fields.get("b").map(String::as_str), Some("3"));
        assert!(fields.contains_key("a") && !fields.contains_key("c"));
        assert_eq!(fields.remove("a"), Some("2".to_owned()));
        assert_eq!(fields.len(), 1);
    }

    #[test]
    fn a_node_stays_small_because_a_project_holds_millions_of_them() {
        assert_eq!(std::mem::size_of::<Span>(), 24, "six 32-bit positions");
        assert!(std::mem::size_of::<SyntaxNode>() <= 80, "kind, span, facts and children");
    }

    #[test]
    fn a_node_with_one_fact_takes_far_less_than_a_btree_node() {
        let one = Fields::from([("text".to_owned(), "x".to_owned())]);
        assert_eq!(one.entries().len(), 1, "exactly one slot");
        assert!(std::mem::size_of::<(Kind, String)>() < 100);
        assert!(Fields::default().0.is_none() && std::mem::size_of::<Fields>() == 16, "no facts, no array");
    }

    /// #1300: a static kind or fact name is borrowed, never copied, and a kind made while parsing
    /// is made once and shared by every node of that kind.
    #[test]
    fn kinds_and_fact_names_are_shared_not_copied_for_each_node() {
        static TEXT: &str = "text";
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        let mut leaf = SyntaxNode::leaf(TEXT, span);
        leaf.fields.insert(TEXT, "x".to_owned());
        assert_eq!((leaf.kind.as_str().as_ptr(), leaf.fields.keys().next().map(str::as_ptr)), (TEXT.as_ptr(), Some(TEXT.as_ptr())));
        let mut names = KindNames::default();
        let (first, second) = (names.kind(&format!("'{}'", "if")), names.kind("'if'"));
        assert_eq!((first.as_str(), first.as_str().as_ptr()), ("'if'", second.as_str().as_ptr()));
        let owned: Kind = String::from("'if'").into();
        assert!(owned == first && first == "'if'" && "'if'" == first);
        assert_eq!(String::from(first.clone()), "'if'");
        assert_eq!(format!("{first:?}"), format!("{:?}", "'if'"), "a kind prints as its text");
    }

    #[test]
    fn a_clone_shares_the_nodes_below_it_until_one_copy_changes() {
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        let original = SyntaxNode { children: vec![SyntaxNode::leaf("a", span), SyntaxNode::leaf("b", span)].into(), ..SyntaxNode::leaf("root", span) };
        let mut copy = original.clone();
        assert!(std::ptr::eq(original.children.as_ptr(), copy.children.as_ptr()), "a clone costs no copy of the subtree");
        copy.children.push(SyntaxNode::leaf("c", span));
        assert_eq!(original.children.len(), 2, "the original keeps its nodes");
        assert_eq!(copy.children.len(), 3);
        assert!(!std::ptr::eq(original.children.as_ptr(), copy.children.as_ptr()));
        assert_ne!(original, copy);
    }

    #[test]
    fn a_node_without_children_holds_no_allocation_and_one_with_children_reads_like_a_list() {
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        let leaf = SyntaxNode::leaf("a", span);
        assert!(leaf.children.is_empty());
        let parent = SyntaxNode { children: vec![leaf.clone()].into(), ..SyntaxNode::leaf("p", span) };
        assert_eq!(parent.children.len(), 1);
        assert_eq!((&parent.children).into_iter().count(), 1);
        assert_eq!(parent.children.into_iter().map(|node| node.kind).collect::<Vec<_>>(), ["a"]);
    }

    #[test]
    fn children_read_write_compare_and_print_like_the_list_they_hold() {
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        let list = vec![SyntaxNode::leaf("a", span), SyntaxNode::leaf("b", span)];
        let mut children: Children = list.iter().cloned().collect();
        assert_eq!(children.as_slice(), list.as_slice());
        assert!(children == list && children != vec![SyntaxNode::leaf("a", span)]);
        assert_eq!(format!("{children:?}"), format!("{list:?}"));
        let shared = children.clone();
        children[0].kind = "x".into();
        for node in &mut children {
            node.kind = format!("{}!", node.kind).into();
        }
        children.extend([SyntaxNode::leaf("c", span)]);
        assert_eq!(children.iter().map(|node| node.kind.as_str()).collect::<Vec<_>>(), ["x!", "b!", "c"]);
        assert_eq!(shared, list, "a change copies a shared list and leaves the other holder as it was");
    }

    #[test]
    fn a_tree_far_deeper_than_the_stack_is_dropped_without_overflowing_it() {
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        let mut deep = SyntaxNode::leaf("a", span);
        for _ in 0..200_000 {
            deep = SyntaxNode { children: vec![deep].into(), ..SyntaxNode::leaf("b", span) };
        }
        let shared = deep.clone();
        drop(deep);
        assert_eq!(shared.node_count(), 200_001, "the copy that is left still holds the whole tree");
    }

    #[test]
    fn the_node_count_includes_every_node_of_a_tree_as_deep_as_it_is_wide() {
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        let mut deep = SyntaxNode::leaf("a", span);
        for _ in 0..5_000 {
            deep = SyntaxNode { children: vec![deep].into(), ..SyntaxNode::leaf("b", span) };
        }
        let wide = SyntaxNode { children: vec![SyntaxNode::leaf("c", span), deep].into(), ..SyntaxNode::leaf("d", span) };
        assert_eq!(wide.node_count(), 5_003);
    }
}

#[cfg(test)]
mod lookup_tests {
    use super::*;

    fn tree(kind: &'static str, at: usize, children: Vec<SyntaxNode>) -> SyntaxNode {
        let span = Span::new(1, at + 1, 1, at + 1, at, at).expect("a valid span");
        let mut node = SyntaxNode::leaf(kind, span);
        node.children = children.into();
        node
    }

    /// `block(statement@1(name@2), name@3, name@4)`
    fn block() -> SyntaxNode {
        let statement = tree("statement", 1, vec![tree("name", 2, Vec::new())]);
        tree("block", 0, vec![statement, tree("name", 3, Vec::new()), tree("name", 4, Vec::new())])
    }

    fn at(node: Option<&SyntaxNode>) -> Option<usize> {
        node.map(|node| node.span.start_offset())
    }

    #[test]
    fn the_child_of_a_kind_is_the_first_direct_one() {
        let block = block();
        assert_eq!(at(block.child("name")), Some(3));
        assert_eq!(at(block.child("block")), None);
        assert_eq!(at(block.child("missing")), None);
    }

    #[test]
    fn the_children_of_a_kind_are_the_direct_ones_in_source_order() {
        let block = block();
        let found: Vec<usize> = block.children_of("name").map(|node| node.span.start_offset()).collect();
        assert_eq!(found, [3, 4]);
        assert_eq!(block.children_of("block").count(), 0);
    }

    #[test]
    fn the_first_node_of_a_kind_is_sought_in_source_order_from_the_node_itself_down() {
        let block = block();
        assert_eq!(at(block.find_kind("name")), Some(2));
        assert_eq!(at(block.find_kind("block")), Some(0));
        assert_eq!(at(block.find_kind("missing")), None);
    }
}
