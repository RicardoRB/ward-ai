//! Reports literals, every one or each text repeated more than a limit, as `LiteralCheck` does.
use super::{NodeFilter, RuleCheck, Shape, Visit, text};
use crate::domain::rule::RuleMatch;
use std::collections::{BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// The check: `{value}` is the literal's text and `{count}` how often it occurs.
pub struct LiteralCheck {
    /// Which nodes are literals.
    pub filter: NodeFilter,
    /// Literal texts that are allowed.
    pub ignore: BTreeSet<String>,
    /// Ancestor kinds whose literals are allowed.
    pub ignore_contexts: BTreeSet<String>,
    /// Shapes of which the node that encloses a literal must match none: such a literal is allowed. The node
    /// that encloses it is its nearest ancestor with more than one child, the wrappers around the literal skipped.
    pub not_enclosing_shapes: Vec<Shape>,
    /// Shapes that no ancestor of a literal may have: such a literal is allowed.
    pub not_ancestor_shapes: Vec<Shape>,
    /// Report a text only when it occurs more often than this; none reports every literal.
    pub max_repeats: Option<usize>,
    /// Shorter literals, quotes left out, are allowed.
    pub min_length: usize,
    /// The message.
    pub message: String,
}

impl LiteralCheck {
    fn allowed(&self, visit: &Visit) -> bool {
        let value = text(visit.node);
        self.ignore.contains(&value)
            || content_length(&value) < self.min_length
            || visit.ancestors.iter().any(|a| self.ignore_contexts.contains(a.kind.as_str()))
            || visit.ancestors.iter().any(|a| self.not_ancestor_shapes.iter().any(|shape| shape.matches(a)))
            || enclosing(visit).is_some_and(|node| self.not_enclosing_shapes.iter().any(|shape| shape.matches(node)))
    }

    fn report(&self, node: &SyntaxNode, count: usize) -> RuleMatch {
        let message = self.message.replace("{value}", &text(node)).replace("{max}", "").replace("{count}", &count.to_string());
        RuleMatch::at(node.span, message)
    }
}

/// The nearest ancestor that holds more than the literal and the wrappers around it.
fn enclosing<'a>(visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    visit.ancestors.iter().rev().copied().find(|ancestor| ancestor.children.len() > 1)
}

/// The length in UTF-16 units, a pair of matching quotes left out.
fn content_length(value: &str) -> usize {
    let length = value.encode_utf16().count();
    let first = value.chars().next();
    let quoted = length >= 2 && first.is_some_and(|c| "\"'`".contains(c)) && value.chars().last() == first;
    if quoted { length - 2 } else { length }
}

impl RuleCheck for LiteralCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let visits: Vec<Visit> = self.filter.select(root, unit.path()).into_iter().filter(|v| !self.allowed(v)).collect();
        let Some(max) = self.max_repeats else {
            return visits.iter().map(|visit| self.report(visit.node, 1)).collect();
        };
        let mut counts: HashMap<String, usize> = HashMap::new();
        visits.iter().for_each(|visit| *counts.entry(text(visit.node)).or_default() += 1);
        let mut reported = HashSet::new();
        visits
            .iter()
            .filter_map(|visit| {
                let value = text(visit.node);
                let count = counts[&value];
                (count > max && reported.insert(value)).then(|| self.report(visit.node, count))
            })
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }
}

#[cfg(test)]
mod tests {
    use super::content_length;

    #[test]
    fn matching_quotes_do_not_count_toward_the_length() {
        assert_eq!(content_length("\"ab\""), 2);
        assert_eq!(content_length("'a\""), 3);
        assert_eq!(content_length("42"), 2);
        assert_eq!(content_length("\""), 1);
    }
}
