//! `switch-missing-enum-cases`: a `switch` statement or expression on a value of an enum that
//! names some of the members of the enum and has no `default` or catch-all arm for the others.
//! The enum must be one the project declares, seen through the facts of a place that names it, and
//! every label must be a plain constant of that enum, so a guard or a pattern that cannot be
//! counted leaves the switch alone.

use crate::domain::syntax::{child, children, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("switch-missing-enum-cases", (KINDS, &[FactKind::Type, FactKind::Shape, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["expression", "shift_expression", "type_", "enum_declaration"];

/// The members of each enum of the file that the facts describe, by the name the facts give its type.
type Enums = BTreeMap<String, BTreeSet<String>>;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut enums = Enums::new();
    collect_enums(root, types, &mut enums);
    let mut found = Vec::new();
    switches(root, types, &enums, &mut found);
    found
}

fn collect_enums(node: &SyntaxNode, types: &UnitTypeFacts, enums: &mut Enums) {
    if matches!(node.kind.as_str(), "type_" | "enum_declaration") && types.shape_of(&node.span).is_some_and(|shape| shape.kind == TypeKind::Enum) && let Some(members) = types.members_of(&node.span) {
        let name = types.type_of(&node.span).map(|t| t.name.clone()).or_else(|| members.fields.first().and_then(|f| f.ty.as_ref()).map(|t| t.name.clone()));
        let flags = members.annotations.iter().any(|a| a.contains("Flags"));
        if let Some(name) = name.filter(|_| !flags && !members.fields.is_empty() && members.fields.iter().all(|f| f.is_static)) {
            enums.insert(name, members.fields.iter().map(|f| f.name.clone()).collect());
        }
    }
    node.children.iter().for_each(|c| collect_enums(c, types, enums));
}

fn switches(node: &SyntaxNode, types: &UnitTypeFacts, enums: &Enums, found: &mut Vec<Span>) {
    let covered = match node.kind.as_str() {
        "switch_statement" => child(node, "selector_expression").and_then(|s| child(s, "expression")).map(|selector| (selector, statement_labels(node))),
        "shift_expression" if node.children.iter().any(|c| text(c) == "switch" && c.children.is_empty()) => node.children.first().map(|selector| (selector, expression_labels(node))),
        _ => None,
    };
    if let Some((selector, labels)) = covered && missing(selector, labels, types, enums) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| switches(c, types, enums, found));
}

/// Whether the labels leave out a member of the enum the selector has, with no catch-all.
fn missing(selector: &SyntaxNode, labels: Option<Vec<String>>, types: &UnitTypeFacts, enums: &Enums) -> bool {
    let Some(labels) = labels else { return false };
    let Some(ty) = types.type_of(&selector.span).filter(|t| t.array_depth == 0) else { return false };
    let Some(members) = enums.get(&ty.name) else { return false };
    if labels.iter().any(|l| l == CATCH_ALL) {
        return false;
    }
    let short = ty.name.rsplit('.').next().unwrap_or_default();
    let mut named = BTreeSet::new();
    for label in &labels {
        match label.rsplit_once('.') {
            Some((qualifier, name)) if qualifier.rsplit('.').next() == Some(short) && members.contains(name) => {
                named.insert(name);
            }
            _ if label == "null" => {}
            _ => return false,
        }
    }
    !named.is_empty() && members.iter().any(|m| !named.contains(m.as_str()))
}

const CATCH_ALL: &str = "*";

/// The constants the labels of a statement name, `*` for a `default` or a catch-all; none when a label cannot be counted.
fn statement_labels(node: &SyntaxNode) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for label in child(node, "switch_block")?.children.iter().filter(|c| c.kind == "switch_section").flat_map(|s| children(s, "switch_label")) {
        if label.children.first().is_some_and(|t| text(t) == "default") {
            found.push(CATCH_ALL.to_owned());
        } else if child(label, "case_guard").is_none() {
            found.extend(constants(child(label, "pattern")?)?);
        } else {
            constants(child(label, "pattern")?)?;
        }
    }
    Some(found)
}

fn expression_labels(node: &SyntaxNode) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for arm in child(node, "switch_expression_arms")?.children.iter().filter(|c| c.kind == "switch_expression_arm") {
        let constants = constants(child(arm, "pattern")?)?;
        if !arm.children.iter().any(|c| c.kind == "case_guard" || text(c) == "when") {
            found.extend(constants);
        }
    }
    Some(found)
}

/// The constants a pattern of `or`ed constants names, `*` for a discard or a `var`; none for any other pattern.
fn constants(pattern: &SyntaxNode) -> Option<Vec<String>> {
    match pattern.kind.as_str() {
        "constant_pattern" => Some(vec![text(pattern)]),
        "discard_pattern" | "var_pattern" => Some(vec![CATCH_ALL.to_owned()]),
        "pattern" | "disjunctive_pattern" | "conjunctive_pattern" | "negated_pattern" | "primary_pattern" => {
            if pattern.children.iter().any(|c| c.children.is_empty() && matches!(text(c).as_str(), "and" | "not")) {
                return None;
            }
            let mut found = Vec::new();
            for part in pattern.children.iter().filter(|c| !c.children.is_empty() || text(c) != "or") {
                found.extend(constants(part)?);
            }
            Some(found)
        }
        _ => None,
    }
}
