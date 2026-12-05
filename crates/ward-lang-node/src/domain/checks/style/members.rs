//! The check of property names that the code reads as members, for Biome's member rules.

use super::tree::{has_child, up};
use std::collections::BTreeSet;
use std::ptr;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

const SEQUENCE_LEVEL: usize = 2;
const INDEX_LEVEL: usize = 3;
const ARRAY_ELEMENT_LEVEL: usize = 2;
const ELEMENT_LIST_LEVEL: usize = 3;
const ARRAY_LEVEL: usize = 4;
const WRAPPER_LEVEL: usize = 5;
const NAME_LEVEL: usize = 6;
const MIN_ARRAY_DEPTH: usize = 7;
const MIN_INDEX_DEPTH: usize = 4;
const MIN_PATTERN_DEPTH: usize = 4;
const OBJECT_LEVEL: usize = 2;
const PATTERN_LEVEL: usize = 3;
const WRAPPER_PATTERN_LEVEL: usize = 4;
const MIN_WRAPPED_DEPTH: usize = 5;

/// Reports a property name that the code reads as a member: the name of a dotted access, a
/// computed string key or a destructured property; `{value}` in the message is its text.
#[derive(Debug, Clone)]
pub struct MemberPropertyCheck {
    kinds: BTreeSet<String>,
    text: JavaRegex,
    message: String,
}

fn is_kind(node: &SyntaxNode, kind: &str) -> bool {
    node.kind == kind
}

fn is_member_read(node: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    if is_kind(node, "StringLiteral") {
        return indexed_array(ancestors) || indexed_member(ancestors);
    }
    dotted_name(ancestors) || destructured_name(ancestors)
}

/// The JavaScript grammar reads `name['key']` as an index whose sequence holds the string.
fn indexed_member(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.len() >= MIN_INDEX_DEPTH
        && is_kind(up(ancestors, SEQUENCE_LEVEL), "expressionSequence")
        && has_child(up(ancestors, INDEX_LEVEL), "'['")
}

/// The string is the only element of an array literal that indexes a bare name.
fn indexed_array(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.len() >= MIN_ARRAY_DEPTH
        && is_kind(up(ancestors, ARRAY_ELEMENT_LEVEL), "arrayElement")
        && is_kind(up(ancestors, ELEMENT_LIST_LEVEL), "elementList")
        && is_kind(up(ancestors, ARRAY_LEVEL), "arrayLiteral")
        && indexes_name(up(ancestors, WRAPPER_LEVEL), up(ancestors, NAME_LEVEL))
}

/// The wrapper holds the array literal, and its parent is the name followed by the wrapper.
fn indexes_name(wrapper: &SyntaxNode, name: &SyntaxNode) -> bool {
    let parts = &name.children;
    is_kind(wrapper, "singleExpression")
        && has_child(wrapper, "arrayLiteral")
        && parts.len() == 2
        && is_kind(&parts[0], "identifierName")
        && ptr::eq(&parts[1], wrapper)
}

/// The name sits in a member access: identifier name, then the expression with a dot.
fn dotted_name(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.len() >= 2
        && is_kind(up(ancestors, 0), "identifierName")
        && up(ancestors, 1)
            .children
            .iter()
            .any(|child| child.kind == "'.'" || child.kind == "'?.'")
}

/// The name is a shorthand property of the object pattern that declares a variable.
fn destructured_name(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.len() >= MIN_PATTERN_DEPTH
        && is_kind(up(ancestors, 1), "propertyAssignment")
        && is_kind(up(ancestors, OBJECT_LEVEL), "objectLiteral")
        && declares_variable(ancestors)
}

/// The pattern is the binding of a declaration, directly or through the JavaScript wrapper.
fn declares_variable(ancestors: &[&SyntaxNode]) -> bool {
    let parent = up(ancestors, PATTERN_LEVEL).kind.as_str();
    parent == "variableDeclaration"
        || parent == "assignable"
            && ancestors.len() >= MIN_WRAPPED_DEPTH
            && is_kind(up(ancestors, WRAPPER_PATTERN_LEVEL), "variableDeclaration")
}

impl MemberPropertyCheck {
    /// The check of the candidates of `kinds` whose text `text` finds.
    #[must_use]
    pub const fn new(kinds: BTreeSet<String>, text: JavaRegex, message: String) -> Self {
        Self {
            kinds,
            text,
            message,
        }
    }
}

impl RuleCheck for MemberPropertyCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter_map(|visit| {
                let value = text(visit.node);
                let read =
                    self.text.is_match(&value) && is_member_read(visit.node, &visit.ancestors);
                read.then(|| {
                    let message = self.message.replace("{value}", &value).replace("{max}", "");
                    RuleMatch::at(visit.node.span, message)
                })
            })
            .collect()
    }
}
