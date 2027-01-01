//! [`Position`]: the conditions on where a node stands among its siblings and ancestors.
use super::super::shape::Shape;
use super::super::walk::{COMMENT_KIND, Visit, first_leaf, leaf_text, spaced_text, text};
use super::text::found;
use crate::domain::regex::JavaRegex;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// An ancestor that stands directly in the body of a declaration of kind `in_kind` passes when its
/// text matches `text`, as an interface member without an access modifier does.
#[derive(Debug, Clone)]
pub struct Implicit {
    /// The kind of the declaration whose body holds the ancestor.
    pub in_kind: String,
    /// A pattern that the text of such an ancestor may match instead.
    pub text: JavaRegex,
}

/// Conditions on where a node stands; an empty part does not limit.
#[derive(Debug, Clone, Default)]
pub struct Position {
    /// A pattern found in the node's text when its tokens are joined by one space.
    pub spaced_text: Option<JavaRegex>,
    /// The kind of the nearest ancestor-or-self that must be the last child of its parent.
    pub last_in: String,
    /// A pattern that the text of the sibling before the `previous_of` node must not match.
    pub not_previous_text: Option<JavaRegex>,
    /// Shapes of which the sibling before the `previous_of` node must have one (`previous-shape`);
    /// a node with no sibling before it fails.
    pub previous_shapes: Vec<Shape>,
    /// Shapes of siblings that `previous-shape` and `not-previous-shape` look past (`previous-skip-shape`),
    /// such as a braced macro call that expands to items.
    pub previous_skip_shapes: Vec<Shape>,
    /// The kind whose previous sibling `not_previous_text` is tested on.
    pub previous_of: String,
    /// Shapes of which the sibling before the `previous_of` node must have none.
    pub not_previous_shapes: Vec<Shape>,
    /// The kind whose next sibling `not_next_tokens` is tested on; a lone child is looked at through
    /// its single-child wrappers, so the next statement of a top-level statement is found.
    pub next_of: String,
    /// The spellings of the first token that the sibling after the `next_of` node must not start with.
    pub not_next_tokens: BTreeSet<String>,
    /// Shapes of which the sibling after the `next_of` node must have none (`not-next-shape`).
    pub not_next_shapes: Vec<Shape>,
    /// The kinds of the ancestors that `every_ancestor_text` reads.
    pub every_ancestor_kinds: BTreeSet<String>,
    /// A pattern that the text of every ancestor of those kinds must match.
    pub every_ancestor_text: Option<JavaRegex>,
    /// Shapes of which every ancestor of those kinds must have one (`every-ancestor-shape`).
    pub every_ancestor_shapes: Vec<Shape>,
    /// Shapes of which no ancestor of those kinds may have one (`every-ancestor-not-shape`).
    pub every_ancestor_not_shapes: Vec<Shape>,
    /// The ancestors whose members have a default effective visibility.
    pub implicit: Option<Implicit>,
}

/// What `every_ancestor_text` and the ancestor shapes said of each ancestor of one tree, so that the
/// text of a class is built, and its members are searched, once and not once for each of them, which
/// would take time quadratic in the size of the file. A shape with a `$name` capture depends on the
/// visited node too, so only its answer with every capture free is kept.
/// One lives for one check of one tree and serves one [`Position`].
#[derive(Default)]
pub(in super::super) struct AncestorAnswers {
    texts: RefCell<HashMap<*const SyntaxNode, bool>>,
    shapes: RefCell<HashMap<(*const SyntaxNode, *const Shape), bool>>,
}

impl AncestorAnswers {
    /// Whether `ancestor` has `shape`, as [`Shape::matches_with`] answers it. An ancestor that does
    /// not fit with the captures free is not searched for the values of each match.
    fn matches(&self, shape: &Shape, ancestor: &SyntaxNode, bound: &[(String, String)]) -> bool {
        if bound.is_empty() || !shape.has_captures() {
            return self.free(shape, ancestor);
        }
        (!shape.fits_free_when_bound() || self.free(shape, ancestor)) && shape.matches_with(ancestor, bound)
    }

    /// Whether `ancestor` has `shape` with every capture free, asked once.
    fn free(&self, shape: &Shape, ancestor: &SyntaxNode) -> bool {
        let asked = (std::ptr::from_ref(ancestor), std::ptr::from_ref(shape));
        if let Some(&kept) = self.shapes.borrow().get(&asked) {
            return kept;
        }
        let answer = shape.matches_with(ancestor, &[]);
        self.shapes.borrow_mut().insert(asked, answer);
        answer
    }
}

impl Position {
    pub(in super::super) fn holds(&self, visit: &Visit<'_>, bound: &[(String, String)], answers: &AncestorAnswers) -> bool {
        self.spaced_ok(visit.node)
            && self.ancestors_ok(visit, bound, answers)
            && (self.last_in.is_empty() || self.is_last(visit))
            && (self.previous_of.is_empty() || self.previous_ok(visit))
            && (self.next_of.is_empty() || self.next_ok(visit))
    }

    fn spaced_ok(&self, node: &SyntaxNode) -> bool {
        self.spaced_text
            .as_ref()
            .is_none_or(|p| p.is_match(&spaced_text(node)))
    }

    fn ancestors_ok(&self, visit: &Visit<'_>, bound: &[(String, String)], answers: &AncestorAnswers) -> bool {
        (0..visit.ancestors.len())
            .filter(|at| {
                self.every_ancestor_kinds
                    .contains(visit.ancestors[*at].kind.as_str())
            })
            .all(|at| {
                self.ancestor_text_ok(&visit.ancestors, at, answers)
                    && self.ancestor_shape_ok(visit.ancestors[at], bound, answers)
            })
    }

    /// The answer depends on the ancestor and its grandparent only, which one tree fixes for a node.
    fn ancestor_text_ok(&self, ancestors: &[&SyntaxNode], at: usize, answers: &AncestorAnswers) -> bool {
        self.every_ancestor_text.is_none()
            || *answers
                .texts
                .borrow_mut()
                .entry(std::ptr::from_ref(ancestors[at]))
                .or_insert_with(|| self.text_of_ancestor_ok(ancestors, at))
    }

    fn text_of_ancestor_ok(&self, ancestors: &[&SyntaxNode], at: usize) -> bool {
        let own = text(ancestors[at]);
        found(self.every_ancestor_text.as_ref(), &own)
            || self.implicit.as_ref().is_some_and(|rule| {
                at >= 2 && ancestors[at - 2].kind == rule.in_kind && rule.text.is_match(&own)
            })
    }

    fn ancestor_shape_ok(&self, ancestor: &SyntaxNode, bound: &[(String, String)], answers: &AncestorAnswers) -> bool {
        let matches = |shape: &Shape| answers.matches(shape, ancestor, bound);
        (self.every_ancestor_shapes.is_empty() || self.every_ancestor_shapes.iter().any(matches))
            && !self.every_ancestor_not_shapes.iter().any(matches)
    }

    fn is_last(&self, visit: &Visit<'_>) -> bool {
        let chain = visit.chain();
        index_of(&chain, &self.last_in)
            .filter(|at| *at > 0)
            .is_some_and(|at| {
                chain[at - 1]
                    .children
                    .last()
                    .is_some_and(|last| std::ptr::eq(last, chain[at]))
            })
    }

    /// The count of siblings before the node once the skipped ones directly before it are left out.
    fn before_skipped(&self, siblings: &[SyntaxNode], mut n: usize) -> usize {
        while n > 0
            && self
                .previous_skip_shapes
                .iter()
                .any(|shape| shape.matches_through_wrappers(&siblings[n - 1]))
        {
            n -= 1;
        }
        n
    }

    fn previous_ok(&self, visit: &Visit<'_>) -> bool {
        let chain = visit.chain();
        let Some(at) = index_of(&chain, &self.previous_of).filter(|at| *at > 0) else {
            return self.previous_shapes.is_empty();
        };
        let siblings = &chain[at - 1].children;
        let own = siblings
            .iter()
            .position(|s| std::ptr::eq(s, chain[at]))
            .map(|n| self.before_skipped(siblings, n))
            .filter(|n| *n > 0);
        if !self.previous_shapes.is_empty() {
            let has_shape = own.is_some_and(|n| {
                self.previous_shapes
                    .iter()
                    .any(|shape| shape.matches_through_wrappers(&siblings[n - 1]))
            });
            if !has_shape {
                return false;
            }
        }
        own.is_none_or(|n| {
            let before = &siblings[n - 1];
            !found(self.not_previous_text.as_ref(), &text(before))
                && !self
                    .not_previous_shapes
                    .iter()
                    .any(|shape| shape.matches_through_wrappers(before))
        })
    }
}

impl Position {
    fn next_ok(&self, visit: &Visit<'_>) -> bool {
        let chain = visit.chain();
        let Some(mut at) = index_of(&chain, &self.next_of).filter(|at| *at > 0) else {
            return true;
        };
        while at > 1 && chain[at - 1].children.len() == 1 {
            at -= 1;
        }
        let siblings = &chain[at - 1].children;
        let own = siblings.iter().position(|s| std::ptr::eq(s, chain[at]));
        // A comment between two items belongs to neither: the sibling that counts is the next node that is not one.
        let next = own.and_then(|n| siblings[n + 1..].iter().find(|s| s.kind != COMMENT_KIND));
        next.and_then(first_leaf)
            .is_none_or(|first| !self.not_next_tokens.contains(leaf_text(first)))
            && next.is_none_or(|after| {
                !self
                    .not_next_shapes
                    .iter()
                    .any(|shape| shape.matches_through_wrappers(after))
            })
    }
}

/// The index of the nearest node of `kind` in the chain.
fn index_of(chain: &[&SyntaxNode], kind: &str) -> Option<usize> {
    chain.iter().rposition(|node| node.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::super::test_nodes::node;
    use super::*;

    fn class_of(member: &str) -> SyntaxNode {
        node("class", "", vec![node("identifier", member, Vec::new())])
    }

    fn shapes(text: &str) -> Vec<Shape> {
        vec![Shape::parse(text).expect("shape")]
    }

    #[test]
    fn an_ancestor_shape_with_a_capture_answers_for_the_captures_of_each_node() {
        let class = class_of("a");
        let has = Position { every_ancestor_shapes: shapes("(class $n)"), ..Position::default() };
        let has_not = Position { every_ancestor_not_shapes: shapes("(class $n)"), ..Position::default() };
        for (position, answers_for) in [(has, [true, false]), (has_not, [false, true])] {
            let answers = AncestorAnswers::default();
            for (name, expected) in ["a", "b"].into_iter().zip(answers_for) {
                let bound = [("n".to_owned(), name.to_owned())];
                assert_eq!(position.ancestor_shape_ok(&class, &bound, &answers), expected, "{name}");
            }
        }
    }

    #[test]
    fn an_ancestor_that_fits_no_value_is_searched_once() {
        let mut class = class_of("a");
        let position = Position { every_ancestor_shapes: shapes("(class #b $n)"), ..Position::default() };
        let answers = AncestorAnswers::default();
        let bound = [("n".to_owned(), "x".to_owned())];
        assert!(!position.ancestor_shape_ok(&class, &bound, &answers));
        class.children = vec![node("identifier", "b", Vec::new()), node("identifier", "x", Vec::new())].into();
        assert!(!position.ancestor_shape_ok(&class, &bound, &answers));
    }

    #[test]
    fn an_ancestor_shape_that_fits_only_bound_values_is_not_skipped() {
        let class = class_of("a");
        // with the capture free the negation fails, and with another name bound it holds
        let position = Position { every_ancestor_shapes: shapes("(class (! $n:identifier))"), ..Position::default() };
        let answers = AncestorAnswers::default();
        for (name, expected) in [("a", false), ("b", true)] {
            let bound = [("n".to_owned(), name.to_owned())];
            assert_eq!(position.ancestor_shape_ok(&class, &bound, &answers), expected, "{name}");
        }
    }

    #[test]
    fn an_ancestor_shape_without_a_capture_is_matched_once_for_an_ancestor() {
        let mut class = class_of("a");
        let position = Position { every_ancestor_shapes: shapes("(class #a)"), ..Position::default() };
        let answers = AncestorAnswers::default();
        assert!(position.ancestor_shape_ok(&class, &[], &answers));
        // A second match of the same ancestor would not find the name any more.
        class.children = Vec::new().into();
        assert!(position.ancestor_shape_ok(&class, &[], &answers));
    }
}
