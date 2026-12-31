//! The matches of a shape rule that another part of the file excuses, which the shape of the matched node cannot
//! say. Each rule keeps its shape, and a scan of the file names the matched places to leave out.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The places of a file at which a match of the shape is not reported.
pub type Exempt = fn(&SyntaxNode) -> Vec<Span>;

struct Exempting {
    inner: Box<dyn RuleCheck>,
    exempt: Exempt,
}

/// The shape check `inner` without its matches at the places that `exempt` names. The file is scanned for them only
/// when the shape matches.
pub fn exempting(inner: Box<dyn RuleCheck>, exempt: Exempt) -> Box<dyn RuleCheck> {
    Box::new(Exempting { inner, exempt })
}

impl RuleCheck for Exempting {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let found = self.inner.matches(root, unit);
        if found.is_empty() {
            return found;
        }
        let exempt = (self.exempt)(root);
        found
            .into_iter()
            .filter(|one| !one.span.is_some_and(|span| exempt.contains(&span)))
            .collect()
    }
}
