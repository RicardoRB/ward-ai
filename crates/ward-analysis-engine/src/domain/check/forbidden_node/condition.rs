//! [`Condition`]: what else a node must have to be reported, and the dispatch over its families.
use super::super::shape::Shape;
use super::super::walk::Visit;
use super::position::{AncestorAnswers, Position};
use super::scope::ScopeNodes;
use crate::domain::regex::JavaRegex;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The conditions on the nearest enclosing function of the node, or on the file.
#[derive(Debug, Clone, Default)]
pub struct ScopeFilter {
    /// Shapes of which the nearest enclosing function, or the file, must have one (`scope-shape`).
    pub shapes: Vec<Shape>,
    /// Shapes of which that scope must have none (`not-scope-shape`).
    pub not_shapes: Vec<Shape>,
    /// Shapes of which the nearest ancestor that has one adds its `$name` captures to the ones the
    /// scope shapes repeat (`scope-binding-shape`); with no such ancestor, `not-scope-shape` does
    /// not apply.
    pub binding_shapes: Vec<Shape>,
    /// Shapes that say where a name is declared (`scope-declaration-shape`). The scope of the scope
    /// shapes is then the nearest ancestor of `kinds` that has one, and with no such ancestor
    /// `not-scope-shape` does not apply.
    pub declaring_shapes: Vec<Shape>,
    /// The kinds of node the scope shapes apply to; empty means every node (`scope-shape-for`).
    pub shape_for: BTreeSet<String>,
    /// The kinds of node that form the scope of the scope shapes and scope texts; empty means the
    /// function kinds of the other languages (`scope-kinds`).
    pub kinds: BTreeSet<String>,
    /// A pattern that the text of the nearest enclosing function, or of the file, must not match;
    /// `%name%` stands for the dotted name that starts the node's text.
    pub not_text: String,
    /// A pattern that text must match, with the same placeholder.
    pub text: String,
}

/// The conditions on the nearest ancestor of one of some kinds.
#[derive(Debug, Clone, Default)]
pub struct AncestorFilter {
    /// The kinds of which the nearest ancestor is the one the other conditions read.
    pub kinds: BTreeSet<String>,
    /// A pattern that the text of the nearest ancestor of one of `kinds` must not match.
    pub not_text: Option<JavaRegex>,
    /// Shapes of which the nearest ancestor of `kinds` must have one (`ancestor-shape`).
    pub shapes: Vec<Shape>,
    /// Shapes of which that ancestor must have none (`not-ancestor-shape`).
    pub not_shapes: Vec<Shape>,
}

/// What else a node must have to be reported; an empty part does not limit.
#[derive(Debug, Clone, Default)]
pub struct Condition {
    /// Shapes of the syntax tree of which the node must have one (`shape`).
    pub shapes: Vec<Shape>,
    /// Shapes that report a node they match with high certainty although the check is low (`high-shape`).
    pub high_shapes: Vec<Shape>,
    /// Shapes of which the node must have none (`not-shape`).
    pub not_shapes: Vec<Shape>,
    /// Shapes of which the parent must have none (`not-parent-shape`).
    pub not_parent_shapes: Vec<Shape>,
    /// Shapes of which no node below this one may have one (`not-descendant-shape`).
    pub not_descendant_shapes: Vec<Shape>,
    /// A pattern found in the node's text.
    pub text: Option<JavaRegex>,
    /// A pattern that no token of the node may match when it starts a line (`not-line-start-token`).
    pub not_line_start_token: Option<JavaRegex>,
    /// A pattern that no token of the node may match when it ends a line (`not-line-end-token`).
    pub not_line_end_token: Option<JavaRegex>,
    /// Kinds of which a direct child must exist.
    pub with_child: BTreeSet<String>,
    /// Kinds of which no direct child may exist (`comment` keeps a commented block out).
    pub without_child: BTreeSet<String>,
    /// Kinds of which the parent must be.
    pub parent: BTreeSet<String>,
    /// The kinds of the ancestors, nearest first, as `parent>grandparent`; `a|b` lists alternatives.
    pub path: String,
    /// A pattern found in the parent's text.
    pub parent_text: Option<JavaRegex>,
    /// An ancestor path, in the syntax of `path`, that the node must not follow.
    pub not_path: String,
    /// A pattern that the text of the whole file must not match.
    pub not_root_text: Option<JavaRegex>,
    /// A pattern that the text of the parent must not match.
    pub not_parent_text: Option<JavaRegex>,
    /// The conditions on the nearest enclosing function, or the file.
    pub scope: ScopeFilter,
    /// The conditions on the nearest ancestor of chosen kinds.
    pub ancestor: AncestorFilter,
    /// The conditions on the node's place among its siblings and ancestors.
    pub position: Position,
    /// Shapes of which the parent must have one (`parent-shape`).
    pub parent_shapes: Vec<Shape>,
    /// Shapes of which the whole file must have none (`not-root-shape`).
    pub not_root_shapes: Vec<Shape>,
    /// Shapes that place the finding: it is reported at the first node below the matched one that
    /// has one of them, and at the matched node when none does (`report-shape`).
    pub report_shapes: Vec<Shape>,
    /// Whether `report-shape` searches the parent of the matched node, so that a finding can stand
    /// at a sibling of the node it is decided on (`report-from = "parent"`).
    pub report_from_parent: bool,
    /// Whether the node, as written, must hold no directive line (`without-directive-lines`): a
    /// `#if` line is hidden from the tree, so the node looks complete without it.
    pub without_directive_lines: bool,
}

impl Condition {
    pub(super) fn source_ok(&self, node: &SyntaxNode, source: &str) -> bool {
        !self.without_directive_lines || {
            let span = node.span;
            let written: String = source
                .chars()
                .skip(span.start_offset())
                .take(span.end_offset() - span.start_offset())
                .collect();
            !written.lines().any(|line| line.trim_start().starts_with('#'))
        }
    }

    pub(super) fn holds<'a>(&self, visit: &Visit<'a>, root_clear: Option<bool>, nodes: &ScopeNodes<'a>, answers: &AncestorAnswers) -> bool {
        // The text of a node is costly to build, so the conditions on its kind come first, then
        // the node's own text, which is never longer than the text of a parent, scope or root.
        self.structure_ok(visit, root_clear)
            && self.own_text_ok(visit)
            && self.surrounding_text_ok(visit, nodes)
            && self.position.holds(visit, &self.bound_by_shape(visit), answers)
    }

    /// The `$name` captures of the shape that matched the node, which the ancestor shapes repeat (#1031).
    pub(super) fn bound_by_shape(&self, visit: &Visit<'_>) -> Vec<(String, String)> {
        if self.position.every_ancestor_shapes.is_empty() && self.position.every_ancestor_not_shapes.is_empty() {
            return Vec::new();
        }
        self.shapes.iter().find_map(|shape| shape.bindings(visit.node)).unwrap_or_default()
    }
}
