//! Switches over an enum declared in the same file: defaults that are not needed, and missing
//! constants.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use crate::domain::checks::{switches::switch_assignment, switches::switch_completion};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const SWITCH: &str = "'switch'";
const DEFAULT: &str = "'default'";
const GROUP: &str = "switchBlockStatementGroup";
const LABEL: &str = "switchLabel";
const EXPRESSION: &str = "expression";
const IDENTIFIER: &str = "identifier";

/// What both checks read.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Shape])
}

struct EnumSwitch<'a> {
    node: &'a SyntaxNode,
    /// The nodes from the root to the switch statement.
    chain: Vec<&'a SyntaxNode>,
    labels: Vec<&'a SyntaxNode>,
    constants: &'a BTreeSet<String>,
}

impl EnumSwitch<'_> {
    fn default_label(&self) -> Option<&SyntaxNode> {
        self.labels
            .iter()
            .copied()
            .find(|label| label.children.iter().any(|c| c.kind == DEFAULT))
    }

    /// Whether the code stops compiling without `default`. A `null` label makes the switch one
    /// that must be exhaustive, which every constant then makes it without `default`.
    fn needs_default(&self) -> bool {
        !self.takes_null() && (switch_assignment::needed(&self.chain) || switch_completion::needed(&self.chain))
    }

    fn takes_null(&self) -> bool {
        self.labels
            .iter()
            .flat_map(|label| label.children.iter())
            .any(|c| c.kind == EXPRESSION && text(c) == "null")
    }

    fn is_exhaustive(&self) -> bool {
        let covered: BTreeSet<String> = self
            .labels
            .iter()
            .flat_map(|label| label.children.iter())
            .filter(|c| c.kind == EXPRESSION)
            .map(text)
            .collect();
        self.constants
            .iter()
            .all(|constant| covered.contains(constant))
    }
}

fn first_identifier(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().find(|c| c.kind == IDENTIFIER)
}

fn declared_constants(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut declared = BTreeMap::new();
    for declaration in all_descendants(root)
        .into_iter()
        .filter(|node| node.kind == "enumDeclaration")
    {
        let name = first_identifier(declaration).map(text).unwrap_or_default();
        let constants = all_descendants(declaration)
            .into_iter()
            .filter(|node| node.kind == "enumConstant")
            .filter_map(first_identifier)
            .map(text)
            .collect();
        declared.entry(name).or_insert(constants);
    }
    declared
}

fn labels(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == GROUP {
            found.extend(child.children.iter().filter(|c| c.kind == LABEL));
        } else if child.kind == LABEL {
            found.push(child);
        }
    }
    found
}

fn enum_switch<'a>(
    visit: &Visit<'a>,
    declared: &'a BTreeMap<String, BTreeSet<String>>,
    types: &UnitTypeFacts,
) -> Option<EnumSwitch<'a>> {
    let node = visit.node;
    if !node.children.iter().any(|c| c.kind == SWITCH) {
        return None;
    }
    let selector = node.children.iter().find(|c| c.kind == EXPRESSION)?;
    let selected = types.type_of(&selector.span)?;
    let simple = selected.name.rsplit('.').next().unwrap_or_default();
    Some(EnumSwitch {
        node,
        chain: visit.chain(),
        labels: labels(node),
        constants: declared.get(simple)?,
    })
}

fn find(report: fn(&EnumSwitch) -> Option<Span>) -> TypedFind {
    Box::new(move |root, types| {
        let declared = declared_constants(root);
        visits(root, &|kind| kind == "statement")
            .into_iter()
            .filter_map(|visit| enum_switch(&visit, &declared, types))
            .filter_map(|switch| report(&switch))
            .collect()
    })
}

/// Reports the `default` label of a switch that already covers every constant, unless a variable
/// is definitely assigned only because of it.
pub fn exhaustive_has_default() -> TypedFind {
    find(|switch| {
        (switch.is_exhaustive() && (switch.takes_null() || !switch_assignment::needed(&switch.chain)))
            .then(|| switch.default_label().map(|label| label.span))
            .flatten()
    })
}

/// Reports the `default` label of a switch that covers every constant and compiles without it.
pub fn removable_default() -> TypedFind {
    find(|switch| {
        (switch.is_exhaustive() && !switch.needs_default())
            .then(|| switch.default_label().map(|label| label.span))
            .flatten()
    })
}

/// Reports a switch with no `default` that misses a constant.
pub fn non_exhaustive() -> TypedFind {
    find(|switch| {
        (switch.default_label().is_none() && !switch.is_exhaustive()).then_some(switch.node.span)
    })
}
