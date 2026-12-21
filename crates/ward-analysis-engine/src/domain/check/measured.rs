//! `count` and `depth`: report the nodes that hold too many of something or sit too deep.
use super::node_filter::NodeFilter;
use super::rule_check::RuleCheck;
use super::walk::{Visit, text};
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

fn report(node: &SyntaxNode, message: &str, value: usize, max: usize) -> RuleMatch {
    RuleMatch::at(
        node.span,
        message
            .replace("{value}", &value.to_string())
            .replace("{max}", &max.to_string()),
    )
}

/// Where a [`CountCheck`] puts its finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountPlace {
    /// At the selected node.
    #[default]
    Node,
    /// At the first counted descendant beyond the limit, in source order.
    FirstExcess,
}

/// Reports each selected node that has more than `max` descendants of the counted kinds.
#[derive(Debug, Clone)]
pub struct CountCheck {
    scope: NodeFilter,
    counted: BTreeSet<String>,
    skip: BTreeSet<String>,
    max: usize,
    message: String,
    place: CountPlace,
}

impl CountCheck {
    /// A check over the nodes of `scope`; descendants below a `skip` kind are not counted.
    #[must_use]
    pub const fn new(
        scope: NodeFilter,
        counted: BTreeSet<String>,
        skip: BTreeSet<String>,
        max: usize,
        message: String,
    ) -> Self {
        Self {
            scope,
            counted,
            skip,
            max,
            message,
            place: CountPlace::Node,
        }
    }

    /// The same check, reporting at `place`.
    #[must_use]
    pub const fn placed(mut self, place: CountPlace) -> Self {
        self.place = place;
        self
    }

    /// The counted descendants of `node` in source order, not entering a `skip` kind.
    fn counted_nodes<'a>(&self, node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
        for child in &node.children {
            if self.counted.contains(child.kind.as_str()) {
                found.push(child);
            }
            if !self.skip.contains(child.kind.as_str()) {
                self.counted_nodes(child, found);
            }
        }
    }

    fn reported_at<'a>(&self, node: &'a SyntaxNode, counted: &[&'a SyntaxNode]) -> &'a SyntaxNode {
        match self.place {
            CountPlace::Node => node,
            CountPlace::FirstExcess => counted[self.max],
        }
    }
}

impl RuleCheck for CountCheck {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.scope.plain_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.scope
            .select(root, unit.path())
            .into_iter()
            .filter_map(|visit| {
                let mut counted = Vec::new();
                self.counted_nodes(visit.node, &mut counted);
                (counted.len() > self.max).then(|| {
                    report(self.reported_at(visit.node, &counted), &self.message, counted.len(), self.max)
                })
            })
            .collect()
    }
}

/// Reports each selected node nested deeper than `max` inside nodes of the same kinds.
#[derive(Debug, Clone)]
pub struct DepthCheck {
    filter: NodeFilter,
    reset: BTreeSet<String>,
    max: usize,
    unlimited_at_zero: bool,
    message: String,
}

impl DepthCheck {
    /// A check over the nodes of `filter`; an ancestor of a `reset` kind ends the count.
    #[must_use]
    pub const fn new(
        filter: NodeFilter,
        reset: BTreeSet<String>,
        max: usize,
        message: String,
    ) -> Self {
        Self {
            filter,
            reset,
            max,
            unlimited_at_zero: false,
            message,
        }
    }

    /// A limit of zero then means no limit, as a lint whose threshold is off until it is set.
    #[must_use]
    pub const fn unlimited_at_zero(mut self, unlimited: bool) -> Self {
        self.unlimited_at_zero = unlimited;
        self
    }

    fn depth(&self, visit: &Visit<'_>) -> usize {
        let mut depth = 0;
        for index in (0..visit.ancestors.len()).rev() {
            let outer = visit.ancestors[index];
            if self.reset.contains(outer.kind.as_str()) {
                break;
            }
            let inner = visit
                .ancestors
                .get(index + 1)
                .copied()
                .unwrap_or(visit.node);
            depth +=
                usize::from(self.filter.is_kind_node(outer) && !self.continues_chain(outer, inner));
        }
        depth
    }

    /// An `elif` chain is not a deeper level: the inner node follows an `else` of the outer one.
    fn continues_chain(&self, outer: &SyntaxNode, inner: &SyntaxNode) -> bool {
        let Some(position) = outer
            .children
            .iter()
            .position(|part| std::ptr::eq(part, inner))
        else {
            return false;
        };
        position > 0
            && self.filter.is_kind_node(inner)
            && text(&outer.children[position - 1]) == "else"
    }
}

impl RuleCheck for DepthCheck {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.filter
            .select(root, unit.path())
            .into_iter()
            .filter_map(|visit| {
                let depth = self.depth(&visit);
                (depth > self.max && !(self.unlimited_at_zero && self.max == 0)).then(|| report(visit.node, &self.message, depth, self.max))
            })
            .collect()
    }
}
