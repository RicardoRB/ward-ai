//! A repeated operand of `||` and `&&`, and an `else` that an exhaustive `when` makes unreachable.
use super::{child, nodes};
use crate::domain::checks::finder_checks::Hit;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

const IDENTIFIER: &str = "simpleIdentifier";

/// A repeated operand of one `||` or `&&` chain, when the operand is a plain name, a member chain
/// or a literal with an optional `!`, so that repeating it cannot have a side effect.
pub fn repeated_operand(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for chain in nodes(root, "disjunction").into_iter().chain(nodes(root, "conjunction")) {
        let mut seen = BTreeSet::new();
        for operand in chain.children.iter().filter(|part| !part.kind.starts_with('\'')) {
            let written = text(operand);
            let plain = written.trim_start_matches('!');
            let simple = !plain.is_empty() && plain.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
            if simple && !seen.insert(written) {
                found.push(Hit::at(operand.span));
            }
        }
    }
    found
}

/// The entries of each enum class declared in the file, by class name.
fn enums(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    nodes(root, "classDeclaration")
        .into_iter()
        .filter(|class| nodes(class, "classModifier").iter().any(|modifier| text(modifier) == "enum"))
        .filter_map(|class| {
            let name = text(child(class, IDENTIFIER)?);
            let entries = nodes(class, "enumEntry").into_iter().filter_map(|entry| child(entry, IDENTIFIER)).map(text).collect();
            Some((name, entries))
        })
        .collect()
}

/// A `when` with an `else` whose other conditions are `Enum.ENTRY` for every entry of an enum
/// declared in the file, or both `true` and `false`: the `else` can never run, and it hides the
/// entry a later change adds.
pub fn redundant_else_in_when(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let declared = enums(root);
    nodes(root, "whenExpression")
        .into_iter()
        .filter(|when| when.children.get(1).is_some_and(|open| open.kind == "'('"))
        .filter_map(|when| {
            let entries = nodes(when, "whenEntry");
            let otherwise = entries.iter().find(|entry| entry.children.first().is_some_and(|first| first.kind == "'else'"))?;
            let conditions: Vec<String> = entries.iter().flat_map(|entry| entry.children.iter()).filter(|part| part.kind == "whenCondition").map(text).collect();
            covers_subject(&conditions, &declared).then(|| Hit::at(otherwise.span))
        })
        .collect()
}

fn covers_subject(conditions: &[String], declared: &BTreeMap<String, BTreeSet<String>>) -> bool {
    let set: BTreeSet<&str> = conditions.iter().map(String::as_str).collect();
    if set == BTreeSet::from(["true", "false"]) {
        return true;
    }
    let qualified: Vec<(&str, &str)> = conditions.iter().filter_map(|condition| condition.split_once('.')).collect();
    let Some((owner, _)) = qualified.first() else { return false };
    let Some(entries) = declared.get(*owner) else { return false };
    let named: BTreeSet<&str> = qualified.iter().filter(|(own, _)| own == owner).map(|(_, entry)| *entry).collect();
    qualified.len() == conditions.len() && named.len() == entries.len() && entries.iter().all(|entry| named.contains(entry.as_str()))
}
