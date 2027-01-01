//! The nodes a generic check looks at.
use super::declaration;
use super::modifier::ModifierTable;
use super::sources::Sources;
use super::walk::{Visit, visits_where};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The nodes a generic check looks at: the node kinds, and the filters every kind shares. A kind
/// may be written `parent>child`, which selects a node of kind `parent` that has a direct child of
/// kind `child`; the child may be a quoted token such as `'>'`.
#[derive(Debug, Clone)]
pub struct NodeFilter {
    kinds: BTreeSet<String>,
    /// `kinds` without the children that narrow a selector, kept as a list: with a few kinds, comparing
    /// lengths first beats a tree search over every node of every file.
    plain: Vec<String>,
    table: ModifierTable,
    modifiers: BTreeSet<String>,
    not_modifiers: BTreeSet<String>,
    inside: BTreeSet<String>,
    not_inside: BTreeSet<String>,
    sources: Sources,
}

/// The sets that narrow a filter beyond its kinds.
#[derive(Debug, Clone, Default)]
pub struct Narrowing {
    /// The modifier names a node must have.
    pub modifiers: BTreeSet<String>,
    /// The modifier names a node must not have.
    pub not_modifiers: BTreeSet<String>,
    /// The kinds of which some ancestor must be, if not empty.
    pub inside: BTreeSet<String>,
    /// The kinds of which no ancestor may be.
    pub not_inside: BTreeSet<String>,
}

impl NodeFilter {
    /// A filter over `kinds` in the files of `sources`, narrowed by `narrowing`.
    #[must_use]
    pub fn new(
        kinds: BTreeSet<String>,
        table: ModifierTable,
        narrowing: Narrowing,
        sources: Sources,
    ) -> Self {
        let plain = kinds.iter().map(|kind| parent_of(kind).to_owned()).collect::<BTreeSet<_>>().into_iter().collect();
        Self {
            kinds,
            plain,
            table,
            modifiers: narrowing.modifiers,
            not_modifiers: narrowing.not_modifiers,
            inside: narrowing.inside,
            not_inside: narrowing.not_inside,
            sources,
        }
    }

    /// Whether the filter looks at the file at `path`.
    #[must_use]
    pub fn admits(&self, path: &str) -> bool {
        self.sources.admits(path)
    }

    /// Whether `node` is one of the filter's kinds.
    #[must_use]
    pub fn is_kind_node(&self, node: &SyntaxNode) -> bool {
        self.is_kind(node)
    }

    /// The kinds of the filter as written, selectors included.
    #[must_use]
    pub const fn kinds(&self) -> &BTreeSet<String> {
        &self.kinds
    }

    /// The node kinds the filter looks at, without the children that narrow a selector.
    #[must_use]
    pub fn plain_kinds(&self) -> BTreeSet<String> {
        self.kinds
            .iter()
            .map(|kind| parent_of(kind).to_owned())
            .collect()
    }

    /// The nodes of the kinds that pass the filters, each with its ancestors.
    #[must_use]
    pub fn select<'a>(&self, root: &'a SyntaxNode, path: &str) -> Vec<Visit<'a>> {
        self.select_where(root, path, &|_| true)
    }

    /// The nodes of [`Self::select`] that `keep` accepts, asked as the tree is walked.
    #[must_use]
    pub fn select_where<'a>(&self, root: &'a SyntaxNode, path: &str, keep: &dyn Fn(&Visit<'a>) -> bool) -> Vec<Visit<'a>> {
        if !self.sources.admits(path) {
            return Vec::new();
        }
        visits_where(root, &|kind| self.plain.iter().any(|plain| plain == kind), &|visit| {
            self.is_kind(visit.node) && self.context_admits(visit) && self.modifiers_admit(visit) && keep(visit)
        })
    }

    fn is_kind(&self, node: &SyntaxNode) -> bool {
        self.kinds.iter().any(|selector| selects(selector, node))
    }

    fn context_admits(&self, visit: &Visit<'_>) -> bool {
        let inside_ok =
            self.inside.is_empty() || self.inside.iter().any(|s| has_ancestor(visit, s));
        inside_ok && !self.not_inside.iter().any(|s| has_ancestor(visit, s))
    }

    fn modifiers_admit(&self, visit: &Visit<'_>) -> bool {
        if self.modifiers.is_empty() && self.not_modifiers.is_empty() {
            return true;
        }
        let present = declaration::modifiers(visit, self.table.kinds());
        self.modifiers
            .iter()
            .all(|name| self.table.has(&present, name))
            && !self
            .not_modifiers
            .iter()
            .any(|name| self.table.has(&present, name))
    }
}

fn has_ancestor(visit: &Visit<'_>, selector: &str) -> bool {
    visit
        .ancestors
        .iter()
        .any(|ancestor| selects(selector, ancestor))
}

/// Whether `node` is selected by `selector`: its kind, or `parent>child>...` with each a direct
/// child.
#[must_use]
pub fn selects(selector: &str, node: &SyntaxNode) -> bool {
    match separator(selector) {
        None => selector == node.kind,
        Some(split) => {
            parent_of(selector) == node.kind
                && node
                    .children
                    .iter()
                    .any(|child| selects(&selector[split + 1..], child))
        }
    }
}

fn parent_of(selector: &str) -> &str {
    separator(selector).map_or(selector, |split| &selector[..split])
}

/// The `>` between parent and child, skipping a quoted token such as `'>'`.
fn separator(selector: &str) -> Option<usize> {
    let mut quoted = false;
    for (index, c) in selector.char_indices() {
        quoted ^= c == '\'';
        if c == '>' && !quoted {
            return Some(index);
        }
    }
    None
}
