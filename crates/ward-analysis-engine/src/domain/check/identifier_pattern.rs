//! `identifier-pattern`: the name inside a declaration must match a pattern.
use super::forbidden_node::{AncestorAnswers, Position};
use super::node_filter::NodeFilter;
use super::rule_check::RuleCheck;
use super::shape::Shape;
use super::walk::{Visit, text};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

const ATTRIBUTE: &str = "Attribute";
/// The C# tree's kind for one bracketed attribute section.
const ATTRIBUTE_SECTION: &str = "attributes";

/// Where the name is: the kind of its node, the kinds not searched, and a position condition.
#[derive(Debug, Clone, Default)]
pub struct NameSite {
    /// The kind of the node whose text is the name.
    pub kind: String,
    /// The kinds whose subtrees are not searched for the name.
    pub skip: BTreeSet<String>,
    /// Where the declaration stands.
    pub position: Position,
    /// The character that may wrap a name without being part of it, such as a Swift backtick.
    pub escape: Option<char>,
}

impl NameSite {
    /// `written` without the escape character that wraps it, or `written` itself.
    fn unescaped<'a>(&self, written: &'a str) -> &'a str {
        self.escape
            .and_then(|escape| written.strip_prefix(escape)?.strip_suffix(escape))
            .filter(|inner| !inner.is_empty())
            .unwrap_or(written)
    }
}

/// Checks the name of each selected declaration against a pattern the whole name must match.
#[derive(Debug, Clone)]
pub struct IdentifierPatternCheck {
    filter: NodeFilter,
    name: NameSite,
    pattern: JavaRegex,
    message: String,
    exempt: Option<JavaRegex>,
    not_shapes: Vec<Shape>,
}

impl IdentifierPatternCheck {
    /// A check over `filter`; `{value}` in `message` is the name. A declaration with an attribute
    /// child whose text contains `exempt` is not checked.
    #[must_use]
    pub const fn new(
        filter: NodeFilter,
        name: NameSite,
        pattern: JavaRegex,
        message: String,
        exempt: Option<JavaRegex>,
    ) -> Self {
        Self {
            filter,
            name,
            pattern,
            message,
            exempt,
            not_shapes: Vec::new(),
        }
    }

    /// The same check, leaving out each declaration that has one of `not_shapes` (`not-shape`).
    #[must_use]
    pub fn without_shapes(self, not_shapes: Vec<Shape>) -> Self {
        Self { not_shapes, ..self }
    }

    fn exempted(&self, chain: &[&SyntaxNode]) -> bool {
        self.exempt.as_ref().is_some_and(|exempt| {
            chain
                .iter()
                .flat_map(|node| node.children.iter())
                .filter(|child| child.kind.ends_with(ATTRIBUTE) || child.kind == ATTRIBUTE_SECTION)
                .any(|child| exempt.is_match(&text(child)))
        })
    }

    /// The match for the name of `node`, when it has one that breaks the pattern.
    fn broken_name(&self, node: &SyntaxNode) -> Option<RuleMatch> {
        let name = first_descendant(node, &self.name.kind, &self.name.skip)?;
        let written = text(name);
        let own = self.name.unescaped(&written);
        (!self.pattern.is_whole_match(own)).then(|| {
            RuleMatch::at(
                name.span,
                self.message.replace("{value}", own).replace("{max}", ""),
            )
        })
    }

    /// Whether the rule applies to the declaration at `visit`.
    fn applies(&self, visit: &Visit<'_>, answers: &AncestorAnswers) -> bool {
        !self.exempted(&visit.chain())
            && self.name.position.holds(visit, &[], answers)
            && !self.not_shapes.iter().any(|shape| shape.matches(visit.node))
    }
}

/// The first node below `node` whose kind is `kind`, or one of the kinds `kind` lists separated by
/// `|`, not entering the `skip` kinds.
#[must_use]
pub fn first_descendant<'a>(
    node: &'a SyntaxNode,
    kind: &str,
    skip: &BTreeSet<String>,
) -> Option<&'a SyntaxNode> {
    for child in &node.children {
        if kind.split('|').any(|one| one == child.kind) {
            return Some(child);
        }
        if !skip.contains(child.kind.as_str())
            && let Some(found) = first_descendant(child, kind, skip)
        {
            return Some(found);
        }
    }
    None
}

impl RuleCheck for IdentifierPatternCheck {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let answers = AncestorAnswers::default();
        // The name is tested first: only a declaration whose name breaks the pattern pays for the rest.
        self.filter
            .select(root, unit.path())
            .into_iter()
            .filter_map(|visit| {
                self.broken_name(visit.node)
                    .filter(|_| self.applies(&visit, &answers))
            })
            .collect()
    }
}
