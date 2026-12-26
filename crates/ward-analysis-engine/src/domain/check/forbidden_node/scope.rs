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
        (self.scope.not_text.is_empty() || !scope_matches(self, visit, &self.scope.not_text))
            && (self.scope.text.is_empty() || scope_matches(self, visit, &self.scope.text))
            && self.scope_shape_ok(visit)
    }

    pub(super) fn scope_shape_ok(&self, visit: &Visit<'_>) -> bool {
        if self.scope.shapes.is_empty() && self.scope.not_shapes.is_empty() {
            return true;
        }
        if !self.scope.shape_for.is_empty() && !self.scope.shape_for.contains(visit.node.kind.as_str()) {
            return true;
        }
        let Some(scope) = scope_of(self, visit) else { return false };
        // A `$name` of the shape that matched the node keeps its value in the scope shapes.
        let mut bound = self
            .shapes
            .iter()
            .find_map(|shape| shape.bindings(visit.node))
            .unwrap_or_default();
        let ancestor_bound = self.ancestor_bindings(visit);
        let named = self.scope.binding_shapes.is_empty() || ancestor_bound.is_some();
        bound.extend(ancestor_bound.unwrap_or_default());
        (self.scope.shapes.is_empty()
            || self.scope.shapes.iter().any(|shape| shape.matches_with(scope, &bound)))
            && !(named && self.scope.not_shapes.iter().any(|shape| shape.matches_with(scope, &bound)))
    }

    /// The captures of the nearest ancestor that has a `scope-binding-shape`.
    fn ancestor_bindings(&self, visit: &Visit<'_>) -> Option<Vec<(String, String)>> {
        visit.ancestors.iter().rev().find_map(|ancestor| {
            self.scope.binding_shapes.iter().find_map(|shape| shape.bindings(ancestor))
        })
    }
}

/// The scope of the node: its nearest enclosing function, or the file.
fn scope_of<'a>(condition: &Condition, visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    let outermost = visit.ancestors.first()?;
    let is_scope = |kind: &str| {
        if condition.scope.kinds.is_empty() { FUNCTIONS.contains(&kind) } else { condition.scope.kinds.contains(kind) }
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
