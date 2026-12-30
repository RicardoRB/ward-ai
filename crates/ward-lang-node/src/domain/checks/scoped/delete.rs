//! A `delete` that a shape exception would let through although its receiver shows otherwise: a
//! computed key of an array, which leaves a hole, and `process.env` where `process` is a name the
//! file declares, so it is not the environment of the program.

use super::support::{leaf_texts, nodes_of, sort_by_start};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";

/// The findings of `inner` with those deletes.
#[derive(Debug, Clone)]
pub struct DeleteCheck<C> {
    inner: C,
    message: String,
}

impl<C> DeleteCheck<C> {
    /// The check.
    #[must_use]
    pub const fn new(inner: C, message: String) -> Self {
        Self { inner, message }
    }
}

impl<C: RuleCheck> RuleCheck for DeleteCheck<C> {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = self.inner.matches(root, unit);
        let mut listed: BTreeSet<usize> = found.iter().filter_map(|matched| Some(matched.span?.start_offset())).collect();
        let declared = arrays_by_name(root);
        for node in nodes_of(root, EXPRESSION) {
            let Some(target) = deleted(node) else {
                continue;
            };
            let of_array = computed_receiver(target).is_some_and(|receiver| declared.get(&text(receiver)) == Some(&true));
            let of_local = declared.contains_key("process") && leaf_texts(target).starts_with(&["process".to_owned(), ".".to_owned()]);
            if (of_array || of_local) && listed.insert(node.span.start_offset()) {
                found.push(RuleMatch::at(node.span, self.message.clone()));
            }
        }
        sort_by_start(&mut found);
        found
    }
}

/// The operand of `delete`.
fn deleted(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [word, target] if word.kind == "'delete'" => Some(target),
        _ => None,
    }
}

/// The `a` of `a[key]`.
fn computed_receiver(target: &SyntaxNode) -> Option<&SyntaxNode> {
    match target.children.as_slice() {
        [receiver, open, ..] if open.kind == "'['" => Some(receiver),
        _ => None,
    }
}

/// The names that parameters and variables of the file declare, each with whether every one of its
/// declarations writes an array: a type ending in `[]` or of `Array`, or an array literal value.
fn arrays_by_name(root: &SyntaxNode) -> BTreeMap<String, bool> {
    let mut found = BTreeMap::new();
    let declarations = ["formalParameterArg", "requiredParameter", "optionalParameter", "arrowFunctionParameters", "variableDeclaration"]
        .iter()
        .flat_map(|kind| nodes_of(root, kind));
    for declaration in declarations {
        let Some(pattern) = declaration.children.first() else {
            continue;
        };
        *found.entry(leaf_texts(pattern).concat()).or_insert(true) &= writes_array(declaration);
    }
    found
}

fn writes_array(declaration: &SyntaxNode) -> bool {
    declaration.children.iter().any(|part| match part.kind.as_str() {
        "typeAnnotation" => {
            let written = leaf_texts(part).concat();
            let ty = written.trim_start_matches(':').trim_start_matches("readonly");
            ty.ends_with("[]") || ty.starts_with("Array<") || ty.starts_with("ReadonlyArray<")
        }
        "singleExpression" => part.children.first().is_some_and(|value| value.kind == "arrayLiteral"),
        _ => false,
    })
}
