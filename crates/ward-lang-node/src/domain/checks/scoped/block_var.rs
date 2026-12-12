//! The check of `var` names that are used outside the block that declares them.

use super::support::{ViewedCheck, covers, fill, sort_by_start};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind};
use ward_analysis_engine::domain::check::{ScopeView, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The statements that open a region of their own for a block scoped reading of `var`.
const REGIONS: [&str; 3] = ["block", "iterationStatement", "caseBlock"];

/// Reports each use of a `var` that stands outside the innermost block, loop or `switch` that
/// declares it, where a block scoped declaration would not be visible.
#[derive(Debug, Clone)]
pub struct BlockScopedVarCheck {
    message: String,
}

impl BlockScopedVarCheck {
    /// The check; `{value}` in the message is the name.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The smallest region that holds the declaration.
fn region_of(root: &SyntaxNode, declaration: &Span) -> Option<Span> {
    visits(root, &|kind| REGIONS.contains(&kind))
        .into_iter()
        .map(|visit| visit.node.span)
        .filter(|span| covers(span, declaration))
        .min_by_key(|span| span.end_offset() - span.start_offset())
}

impl ViewedCheck for BlockScopedVarCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = scopes
            .bindings()
            .into_iter()
            .filter(|binding| binding.kind == BindingKind::Variable && !binding.has(BindingFlag::Lexical))
            .filter_map(|binding| Some((binding, region_of(root, &binding.declaration)?)))
            .flat_map(|(binding, region)| {
                scopes
                    .uses_of(binding)
                    .into_iter()
                    .filter(|used| !covers(&region, &used.span))
                    .map(|used| RuleMatch::at(used.span, fill(&self.message, &binding.name)))
                    .collect::<Vec<_>>()
            })
            .collect();
        sort_by_start(&mut found);
        found
    }
}
