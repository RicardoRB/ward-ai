//! Reports a sink whose value is not proven safe, over the value flow of the unit's graphs.

use super::support::graphs_of;
use crate::domain::flow::{NodeSafeValues, SafeMode, loopback_names, sink_value};
use std::collections::HashSet;
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports each `singleExpression` whose text the pattern finds and whose sink value, the right
/// side of an assignment or the first or last argument of a call, is not safe in the mode. It
/// needs the graphs: without a flow view it reports nothing.
pub struct NodeUnsafeValueCheck {
    text: JavaRegex,
    first: bool,
    mode: SafeMode,
    message: String,
}

impl NodeUnsafeValueCheck {
    /// The check of the sinks `text` finds, reading the `first` or last argument as `mode` says.
    #[must_use]
    pub(crate) const fn new(text: JavaRegex, first: bool, mode: SafeMode, message: String) -> Self {
        Self {
            text,
            first,
            mode,
            message,
        }
    }

    fn found(&self, root: &SyntaxNode, safe: &NodeSafeValues<'_>) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let loopbacks = loopback_names(root);
        self.collect(root, safe, &loopbacks, &mut found);
        found
    }

    fn collect(&self, node: &SyntaxNode, safe: &NodeSafeValues<'_>, loopbacks: &HashSet<String>, found: &mut Vec<RuleMatch>) {
        if node.kind == "singleExpression" {
            let source = text(node);
            if self.text.is_match(&source) && !self.holds(node, safe, loopbacks) {
                let message = self
                    .message
                    .replace("{value}", &source)
                    .replace("{max}", "");
                found.push(RuleMatch::at(node.span, message));
            }
        }
        for child in &node.children {
            self.collect(child, safe, loopbacks, found);
        }
    }

    fn holds(&self, node: &SyntaxNode, safe: &NodeSafeValues<'_>, loopbacks: &HashSet<String>) -> bool {
        sink_value(node, self.first).is_some_and(|value| match self.mode {
            SafeMode::LocalHost => safe.is_local_url(value, loopbacks),
            SafeMode::Markup => safe.is_safe(value) || safe.restores_own_markup(node, value),
        })
    }
}

impl RuleCheck for NodeUnsafeValueCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let graphs = graphs_of(views);
        // The cache relies on this (#1399): whether a unit reads a first related tree follows from
        // what its key holds. The sinks and their values are the unit's own tree and graphs, and
        // until it follows an import into another file the analysis of program data reads of the
        // files around the unit only their paths, which the key holds, and which of them parsed,
        // which the digest of their declarations, else of their text, holds.
        let safe = match (self.mode, views.flow.as_ref()) {
            (SafeMode::Markup, Some(flow)) => NodeSafeValues::with_program(graphs, unit, root, &flow.files),
            _ => NodeSafeValues::new(graphs, self.mode),
        };
        self.found(root, &safe)
    }
}
