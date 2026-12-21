//! The conditions of a [`Condition`] on the nearest enclosing function of the node, or the file.
use super::super::walk::{Visit, text};
use super::condition::Condition;
use crate::domain::regex::JavaRegex;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The node kinds that are functions, the scope of `scope-text`.
const FUNCTIONS: [&str; 6] = [
    "funcdef",
    "methodDeclaration",
    "constructorDeclaration",
    "functionBody",
    "method_declaration",
    "constructor_declaration",
];
const NAME_PLACEHOLDER: &str = "%name%";

impl Condition {
    pub(super) fn scope_text_ok(&self, visit: &Visit<'_>) -> bool {
        (self.not_scope_text.is_empty() || !scope_matches(self, visit, &self.not_scope_text))
            && (self.scope_text.is_empty() || scope_matches(self, visit, &self.scope_text))
            && self.scope_shape_ok(visit)
    }

    pub(super) fn scope_shape_ok(&self, visit: &Visit<'_>) -> bool {
        if self.scope_shapes.is_empty() && self.not_scope_shapes.is_empty() {
            return true;
        }
        if !self.scope_shape_for.is_empty() && !self.scope_shape_for.contains(visit.node.kind.as_str()) {
            return true;
        }
        let Some(scope) = scope_of(self, visit) else { return false };
        // A `$name` of the shape that matched the node keeps its value in the scope shapes.
        let bound = self
            .shapes
            .iter()
            .find_map(|shape| shape.bindings(visit.node))
            .unwrap_or_default();
        (self.scope_shapes.is_empty()
            || self.scope_shapes.iter().any(|shape| shape.matches_with(scope, &bound)))
            && !self.not_scope_shapes.iter().any(|shape| shape.matches_with(scope, &bound))
    }
}

/// The scope of the node: its nearest enclosing function, or the file.
fn scope_of<'a>(condition: &Condition, visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    let outermost = visit.ancestors.first()?;
    let is_scope = |kind: &str| {
        if condition.scope_kinds.is_empty() { FUNCTIONS.contains(&kind) } else { condition.scope_kinds.contains(kind) }
    };
    Some(visit.ancestors.iter().rev().find(|a| is_scope(a.kind.as_str())).unwrap_or(outermost))
}

/// Whether the scope of the node, a function or the file, has text that fits `regex`.
fn scope_matches(condition: &Condition, visit: &Visit<'_>, regex: &str) -> bool {
    let Some(name) = first_name(&text(visit.node)) else {
        return false;
    };
    let Some(scope) = scope_of(condition, visit) else {
        return false;
    };
    let pattern = regex.replace(NAME_PLACEHOLDER, &format!("\\Q{name}\\E"));
    JavaRegex::new(&pattern).is_ok_and(|compiled| compiled.is_match(&text(scope)))
}

/// The dotted name that starts `text`: `^[\w.]+`.
fn first_name(text: &str) -> Option<String> {
    let name: String = text
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
        .collect();
    (!name.is_empty()).then_some(name)
}
