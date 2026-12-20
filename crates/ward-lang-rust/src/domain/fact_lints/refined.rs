//! A syntax shape that the type facts confirm. The shape of the rule says where the code looks like
//! the lint; a refinement then reads the type or the call target of the parts of the match and
//! keeps it only where they are the ones the advice holds for. Where a type is unknown it keeps
//! nothing, so the rule reports nothing without facts. A match that the facts confirm is `high`.
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

use super::EXPRESSIONS;

/// What a refinement decides about a node that the shape matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The facts do not bear the advice out, or are unknown.
    Reject,
    /// The facts bear the advice out.
    Accept,
    /// The facts bear the advice out for this method, which replaces `{method}` of the message.
    Name(&'static str),
}

impl Verdict {
    pub fn when(holds: bool) -> Self {
        if holds { Self::Accept } else { Self::Reject }
    }
}

/// Reads one node of the match: none when the node is not the part of the shape it reads.
pub type Refine = fn(&SyntaxNode, &UnitTypeFacts) -> Option<Verdict>;

/// The check of a shape rule whose matches a refinement confirms.
struct Refined {
    inner: Box<dyn RuleCheck>,
    refine: Refine,
    typed: bool,
}

/// The shape check `inner`, with each match kept or dropped by `refine`. A refinement that reads
/// facts (`typed`) gets them from the engine; the others run with the file alone.
#[must_use]
pub fn refined(inner: Box<dyn RuleCheck>, refine: Refine, typed: bool) -> Box<dyn RuleCheck> {
    Box::new(Refined { inner, refine, typed })
}

fn nodes_at<'a>(node: &'a SyntaxNode, span: &Span, found: &mut Vec<&'a SyntaxNode>) {
    if node.span == *span {
        found.push(node);
    }
    node.children.iter().for_each(|child| nodes_at(child, span, found));
}

impl Refined {
    fn confirm(&self, found: RuleMatch, root: &SyntaxNode, types: &UnitTypeFacts) -> Option<RuleMatch> {
        let mut nodes = Vec::new();
        nodes_at(root, found.span.as_ref()?, &mut nodes);
        let verdict = nodes.into_iter().find_map(|node| (self.refine)(node, types))?;
        log::debug!("rule=refined-shape verdict={verdict:?}");
        let message = match verdict {
            Verdict::Reject => return None,
            Verdict::Accept => found.message,
            Verdict::Name(method) => found.message.replace("{method}", method),
        };
        Some(RuleMatch { message, certainty: Certainty::High, ..found })
    }

    fn refine_all(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.inner.matches(root, unit).into_iter().filter_map(|found| self.confirm(found, root, types)).collect()
    }
}

impl RuleCheck for Refined {
    fn node_kinds(&self) -> std::collections::BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        if self.typed { FactNeed::of(&EXPRESSIONS, &[FactKind::Type, FactKind::Call]) } else { FactNeed::none() }
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.refine_all(root, unit, &UnitTypeFacts::default())
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.refine_all(root, unit, types)
    }
}
