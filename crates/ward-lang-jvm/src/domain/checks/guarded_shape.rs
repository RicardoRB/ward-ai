//! The `guarded-shape` check: the nodes that have one of the shapes, except where a guard proves
//! that what the rule says cannot happen there.
use super::clone_refusal::refuses_to_clone;
use super::closed_type::cannot_be_subclassed;
use super::privileged_block::privileged;
use super::corrected_remainder::corrected;
use super::non_negative::non_negative_operand;
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Shape, Visit, selects, visits};

/// What makes a matched node harmless.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    /// The type around it can have no subclass.
    ClosedType,
    /// The class declares a `clone()` that only throws.
    RefusedClone,
    /// The node runs inside a `doPrivileged` call.
    Privileged,
    /// The sign of the remainder is corrected.
    CorrectedRemainder,
    /// The tested operand cannot be negative.
    NonNegativeOperand,
}

impl Guard {
    /// The guard a rule names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "closed-type" => Some(Self::ClosedType),
            "refused-clone" => Some(Self::RefusedClone),
            "privileged" => Some(Self::Privileged),
            "corrected-remainder" => Some(Self::CorrectedRemainder),
            "non-negative-operand" => Some(Self::NonNegativeOperand),
            _ => None,
        }
    }

    fn holds(self, root: &SyntaxNode, visit: &Visit<'_>) -> bool {
        match self {
            Self::ClosedType => cannot_be_subclassed(&visit.ancestors),
            Self::RefusedClone => refuses_to_clone(visit.node),
            Self::Privileged => privileged(root, visit),
            Self::CorrectedRemainder => corrected(visit),
            Self::NonNegativeOperand => non_negative_operand(visit),
        }
    }
}

/// The nodes that a selector of `kinds` picks and one of `shapes` matches, unless `guard` holds.
pub fn guarded_shape(kinds: Vec<String>, shapes: Vec<Shape>, guard: Guard) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|_| true)
            .into_iter()
            .filter(|visit| kinds.iter().any(|selector| selects(selector, visit.node)))
            .filter(|visit| shapes.iter().any(|shape| shape.matches(visit.node)))
            .filter(|visit| !guard.holds(root, visit))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
