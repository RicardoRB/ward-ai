//! The conditions of a [`Condition`] on the node's shape, children, parent, ancestors and path.
use super::super::shape::Shape;
use super::super::walk::Visit;
use super::condition::Condition;
use ward_analysis_api::domain::ir::SyntaxNode;

impl Condition {
    pub(super) fn structure_ok(&self, visit: &Visit<'_>, root_clear: Option<bool>) -> bool {
        self.shape_ok(visit)
            && self.child_ok(visit.node)
            && self.parent_ok(visit)
            && (self.path.is_empty() || follows(&self.path, visit))
            && (self.not_path.is_empty() || !follows(&self.not_path, visit))
            && self.surrounding_shape_ok(visit, root_clear)
    }

    pub(super) fn surrounding_shape_ok(&self, visit: &Visit<'_>, root_clear: Option<bool>) -> bool {
        let any = |shapes: &[Shape], node: &SyntaxNode| shapes.iter().any(|s| s.matches(node));
        let ancestor = visit
            .ancestors
            .iter()
            .rev()
            .find(|a| self.ancestor.kinds.contains(a.kind.as_str()));
        (self.parent_shapes.is_empty()
            || visit.parent().is_some_and(|p| any(&self.parent_shapes, p)))
            && (self.ancestor.shapes.is_empty()
                || ancestor.is_some_and(|a| any(&self.ancestor.shapes, a)))
            && ancestor.is_none_or(|a| !any(&self.ancestor.not_shapes, a))
            && (visit.ancestors.is_empty() || root_clear.unwrap_or_else(|| self.root_shape_ok(visit)))
    }

    /// Whether no `not-root-shape` fits the file, worked out once for the whole file when the
    /// shapes hold no `$name` capture, because then the answer does not depend on the visited node.
    /// A scan of the whole tree for each visited node made a rule with such a shape take time in
    /// proportion to the nodes it visits times the size of the file (#1325).
    pub(super) fn root_clear_for_file(&self, root: &SyntaxNode) -> Option<bool> {
        (!self.not_root_shapes.is_empty() && !self.not_root_shapes.iter().any(Shape::has_captures))
            .then(|| !self.not_root_shapes.iter().any(|shape| shape.matches(root)))
    }

    /// No `not-root-shape` fits the file; a `$name` of the shape that matched the node keeps its value.
    pub(super) fn root_shape_ok(&self, visit: &Visit<'_>) -> bool {
        let Some(root) = visit.ancestors.first().filter(|_| !self.not_root_shapes.is_empty()) else {
            return true;
        };
        let bound = self
            .shapes
            .iter()
            .find_map(|shape| shape.bindings(visit.node))
            .unwrap_or_default();
        !self.not_root_shapes.iter().any(|shape| shape.matches_with(root, &bound))
    }

    pub(super) fn shape_ok(&self, visit: &Visit<'_>) -> bool {
        (self.shapes.is_empty() || self.shapes.iter().any(|shape| shape.matches(visit.node)))
            && !self.not_shapes.iter().any(|shape| shape.matches(visit.node))
            && visit.parent().is_none_or(|parent| {
                !self.not_parent_shapes.iter().any(|shape| shape.matches(parent))
            })
            && !self.has_forbidden_descendant(visit.node)
    }

    pub(super) fn has_forbidden_descendant(&self, node: &SyntaxNode) -> bool {
        !self.not_descendant_shapes.is_empty()
            && node.children.iter().any(|child| {
                self.not_descendant_shapes.iter().any(|shape| shape.matches(child))
                    || self.has_forbidden_descendant(child)
            })
    }

    pub(super) fn child_ok(&self, node: &SyntaxNode) -> bool {
        (self.with_child.is_empty()
            || node
            .children
            .iter()
            .any(|child| self.with_child.contains(child.kind.as_str())))
            && !node
                .children
                .iter()
                .any(|child| self.without_child.contains(child.kind.as_str()))
    }

    pub(super) fn parent_ok(&self, visit: &Visit<'_>) -> bool {
        self.parent.is_empty()
            || visit
                .parent()
                .is_some_and(|p| self.parent.contains(p.kind.as_str()))
    }
}

/// Whether `ancestors` of the visit follow the steps of `path`, nearest first; `a|b` alternatives.
pub(super) fn follows(path: &str, visit: &Visit<'_>) -> bool {
    let steps: Vec<&str> = path.split('>').collect();
    steps.len() <= visit.ancestors.len()
        && steps.iter().enumerate().all(|(step, kinds)| {
            let kind = &visit.ancestors[visit.ancestors.len() - 1 - step].kind;
            kinds.split('|').any(|k| k == kind)
        })
}

impl Condition {
    /// The node the finding stands at: the nearest node below the matched one (below its parent
    /// with `report-from = "parent"`), level by level and in document order within a level, that has a `report-shape`, or the matched
    /// node itself.
    pub(super) fn reported<'a>(&self, visit: &Visit<'a>) -> &'a SyntaxNode {
        if self.report_shapes.is_empty() {
            return visit.node;
        }
        let from = if self.report_from_parent { visit.parent().unwrap_or(visit.node) } else { visit.node };
        self.first_reported(from).unwrap_or(visit.node)
    }

    /// The nearest node below `node` with a report shape: level by level, in document order inside
    /// a level, so a match that belongs to the node itself wins over one deeper in its receiver or
    /// arguments.
    fn first_reported<'a>(&self, node: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
        let mut level: Vec<&'a SyntaxNode> = node.children.iter().collect();
        while !level.is_empty() {
            if let Some(found) = level.iter().find(|child| self.report_shapes.iter().any(|shape| shape.matches(child))) {
                return Some(found);
            }
            level = level.iter().flat_map(|child| child.children.iter()).collect();
        }
        None
    }
}
