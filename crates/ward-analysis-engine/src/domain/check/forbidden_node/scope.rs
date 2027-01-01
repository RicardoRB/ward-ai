//! The conditions of a [`Condition`] on the nearest enclosing function of the node, or the file.
use super::super::walk::{COMMENT_KIND, Visit, text};
use super::condition::Condition;
use crate::domain::check::shape::Shape;
use crate::domain::regex::JavaRegex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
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

/// The nodes of a scope that a `(^ (kinds …))` scope shape can fit, gathered once for a file and not once for each match in
/// it, which would take time quadratic in the size of the file.
#[derive(Default)]
pub(super) struct ScopeNodes<'a> {
    found: RefCell<HashMap<Asked, Rc<[&'a SyntaxNode]>>>,
    /// What a scope said of a shape for the values of its captures, so that the matches that bind the
    /// same values search it once.
    answers: RefCell<HashMap<Answered, bool>>,
}

/// The addresses of a scope and of a shape asked of it.
type Asked = (*const SyntaxNode, *const Shape);

/// A scope, a shape and the values the shape reads.
type Answered = (Asked, Vec<Option<String>>);

impl<'a> ScopeNodes<'a> {
    /// Whether `scope` has `shape`, as [`Shape::matches_with`] answers it.
    fn matches(&self, shape: &Shape, scope: &'a SyntaxNode, bound: &[(String, String)]) -> bool {
        let asked: Answered = ((scope, shape), shape.read_of(bound));
        if let Some(&kept) = self.answers.borrow().get(&asked) {
            return kept;
        }
        let answer = self.search(shape, scope, bound);
        self.answers.borrow_mut().insert(asked, answer);
        answer
    }

    fn search(&self, shape: &Shape, scope: &'a SyntaxNode, bound: &[(String, String)]) -> bool {
        let Some(kinds) = shape.sought_kinds() else { return shape.matches_with(scope, bound) };
        let nodes = Rc::clone(self.found.borrow_mut().entry((scope, shape)).or_insert_with(|| {
            let mut found = Vec::new();
            of_kinds(scope, kinds, &mut found);
            found.into()
        }));
        nodes.iter().any(|node| shape.matches_sought(node, bound))
    }
}

/// `node` and the nodes below it that are of one of `kinds`, comments and what they hold left out.
fn of_kinds<'a>(node: &'a SyntaxNode, kinds: &[String], found: &mut Vec<&'a SyntaxNode>) {
    if kinds.iter().any(|kind| node.kind == *kind) {
        found.push(node);
    }
    for child in node.children.iter().filter(|child| child.kind != COMMENT_KIND) {
        of_kinds(child, kinds, found);
    }
}

impl Condition {
    pub(super) fn scope_text_ok<'a>(&self, visit: &Visit<'a>, nodes: &ScopeNodes<'a>) -> bool {
        (self.scope.not_text.is_empty() || !scope_matches(self, visit, &self.scope.not_text))
            && (self.scope.text.is_empty() || scope_matches(self, visit, &self.scope.text))
            && self.scope_shape_ok(visit, nodes)
    }

    pub(super) fn scope_shape_ok<'a>(&self, visit: &Visit<'a>, nodes: &ScopeNodes<'a>) -> bool {
        if self.scope.shapes.is_empty() && self.scope.not_shapes.is_empty() {
            return true;
        }
        if !self.scope.shape_for.is_empty() && !self.scope.shape_for.contains(visit.node.kind.as_str()) {
            return true;
        }
        // A `$name` of the shape that matched the node keeps its value in the scope shapes.
        let mut bound = self
            .shapes
            .iter()
            .find_map(|shape| shape.bindings(visit.node))
            .unwrap_or_default();
        let ancestor_bound = self.ancestor_bindings(visit);
        let named = self.scope.binding_shapes.is_empty() || ancestor_bound.is_some();
        bound.extend(ancestor_bound.unwrap_or_default());
        let declaring = self.declaring_scope(visit, nodes, &bound);
        let applies = named && (self.scope.declaring_shapes.is_empty() || declaring.is_some());
        let Some(scope) = declaring.or_else(|| scope_of(self, visit)) else { return false };
        (self.scope.shapes.is_empty()
            || self.scope.shapes.iter().any(|shape| nodes.matches(shape, scope, &bound)))
            && !(applies && self.scope.not_shapes.iter().any(|shape| nodes.matches(shape, scope, &bound)))
    }

    /// The nearest ancestor of the scope kinds that has a `scope-declaration-shape`.
    fn declaring_scope<'a>(
        &self,
        visit: &Visit<'a>,
        nodes: &ScopeNodes<'a>,
        bound: &[(String, String)],
    ) -> Option<&'a SyntaxNode> {
        visit
            .ancestors
            .iter()
            .rev()
            .filter(|ancestor| self.scope.kinds.contains(ancestor.kind.as_str()))
            .find(|ancestor| {
                self.scope
                    .declaring_shapes
                    .iter()
                    .any(|shape| nodes.matches(shape, ancestor, bound))
            })
            .copied()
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

#[cfg(test)]
mod tests {
    use super::super::test_nodes::node;
    use super::*;

    #[test]
    fn the_kept_nodes_of_a_scope_answer_as_a_search_of_the_scope_does() {
        let constant = |name: &str| node("constantItem", "", vec![node("'const'", "const", Vec::new()), node("identifier", name, Vec::new())]);
        let wrapped = node("item", "", vec![constant("B")]);
        let commented = node("comment", "", vec![constant("C")]);
        let file = node("sourceFile", "", vec![constant("A"), wrapped, commented]);
        let shape = Shape::parse("(^ (constantItem 'const' $c))").expect("shape");
        let nodes = ScopeNodes::default();
        for (name, found) in [("A", true), ("B", true), ("C", false), ("D", false)] {
            let bound = [("c".to_owned(), name.to_owned())];
            assert_eq!(shape.matches_with(&file, &bound), found, "{name}");
            assert_eq!(nodes.matches(&shape, &file, &bound), found, "{name}");
        }
        // one answer for each value the shape reads, whatever else is bound
        let bound = [("other".to_owned(), "x".to_owned()), ("c".to_owned(), "A".to_owned())];
        assert!(nodes.matches(&shape, &file, &bound));
        assert_eq!(nodes.answers.borrow().len(), 4);
        assert!(nodes.matches(&shape, &file, &[]));
        assert_eq!(nodes.answers.borrow().len(), 5);
    }
}
