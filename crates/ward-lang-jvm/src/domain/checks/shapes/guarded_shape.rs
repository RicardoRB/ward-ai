//! The `guarded-shape` check: the nodes that have one of the shapes, except where a guard proves
//! that what the rule says cannot happen there.
use crate::domain::checks::classes::clone_refusal::refuses_to_clone;
use crate::domain::checks::classes::closed_type::cannot_be_subclassed;
use crate::domain::checks::security::privileged_block::privileged;
use crate::domain::checks::numbers::corrected_remainder::corrected;
use crate::domain::checks::numbers::non_negative::{Declarations, non_negative_operand};
use crate::domain::checks::concurrency::one_time_guard::filled_once;
use crate::domain::checks::jnodes::modifiers;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use crate::domain::checks::concurrency::synchronized_elsewhere::synchronized_elsewhere;
use crate::domain::checks::classes::framework_built::framework_built;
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
    /// The method fills the object only once.
    FilledOnce,
    /// Another member of the class takes the object's monitor.
    SynchronizedElsewhere,
    /// The class is nested, or a framework or a generator builds it by an annotation.
    FrameworkBuilt,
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
            "filled-once" => Some(Self::FilledOnce),
            "synchronized-elsewhere" => Some(Self::SynchronizedElsewhere),
            "framework-built" => Some(Self::FrameworkBuilt),
            _ => None,
        }
    }

    fn holds(self, root: &SyntaxNode, visit: &Visit<'_>, declarations: &Declarations) -> bool {
        match self {
            Self::ClosedType => cannot_be_subclassed(&visit.ancestors),
            Self::RefusedClone => refuses_to_clone(visit.node),
            Self::Privileged => privileged(root, visit),
            Self::CorrectedRemainder => corrected(visit),
            Self::NonNegativeOperand => non_negative_operand(visit, declarations),
            Self::FilledOnce => filled_once(visit),
            Self::SynchronizedElsewhere => synchronized_elsewhere(visit),
            Self::FrameworkBuilt => framework_built(root, visit),
        }
    }
}

/// Which nodes a rule forbids before its guard is asked.
pub struct Forbidden {
    /// Selectors of which one must pick the node.
    pub kinds: Vec<String>,
    /// Shapes of which one must match it.
    pub shapes: Vec<Shape>,
    /// Modifiers that the declaration must write, all of them.
    pub modifiers: Vec<String>,
}

impl Forbidden {
    fn picks(&self, visit: &Visit<'_>) -> bool {
        self.kinds.iter().any(|selector| selects(selector, visit.node))
            && self.shapes.iter().any(|shape| shape.matches(visit.node))
            && (self.modifiers.is_empty() || {
                let written = modifiers(visit);
                self.modifiers.iter().all(|wanted| written.iter().any(|word| word == wanted))
            })
    }
}

/// The nodes that `forbidden` picks, unless `guard` holds.
pub fn guarded_shape(forbidden: Forbidden, guard: Guard) -> FindBoxed {
    Box::new(move |root, _| {
        let declarations = Declarations::default();
        visits(root, &|_| true)
            .into_iter()
            .filter(|visit| forbidden.picks(visit))
            .filter(|visit| !guard.holds(root, visit, &declarations))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
