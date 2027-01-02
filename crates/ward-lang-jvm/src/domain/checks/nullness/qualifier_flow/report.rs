//! Finds where the forward and the backward flow of one type qualifier conflict in a body: at every
//! point a value that promises one thing and is later required to be the other, a value that may
//! lack the qualifier reaching a place that needs it, and two values that are compared and cannot
//! both have it. Each is reported at the place that requires the qualifier.

use super::Pattern;
use super::backward::QualBackward;
use super::checks::{Found, QualChecks};
use super::forward::QualForward;
use super::sites::QualSites;
use super::state::Helds;
use super::when::Flow;
use crate::domain::checks::nullness::null_flow::events::{Arg, Kind, NullEvent};
use ward_analysis_api::domain::ir::{ControlFlowGraph, VariableAccess};

/// The report of one qualifier on one body.
pub(super) struct QualReport<'g, 'a, 's> {
    graph: &'g ControlFlowGraph,
    sites: &'g QualSites<'s>,
    forward: QualForward<'g, 'a, 's>,
    backward: QualBackward,
    checks: QualChecks<'g, 's>,
}

impl<'g, 'a, 's> QualReport<'g, 'a, 's> {
    /// A report over the solved flows of `graph`.
    pub(super) const fn new(
        graph: &'g ControlFlowGraph,
        sites: &'g QualSites<'s>,
        forward: QualForward<'g, 'a, 's>,
        backward: QualBackward,
    ) -> Self {
        Self {
            graph,
            sites,
            forward,
            backward,
            checks: QualChecks::new(sites),
        }
    }

    /// The findings of the body, given its parameters and the state they start with.
    pub(super) fn run(mut self, parameters: &[&VariableAccess], initial: &Helds) -> Vec<Found> {
        let start = self.backward.before(self.graph.entry(), 0).clone();
        self.checks.parameters(parameters, initial, &start);
        for (id, entry) in self.forward.entries(initial) {
            self.block(id, entry);
        }
        self.checks.found()
    }

    fn block(&mut self, id: usize, mut state: Helds) {
        let events = self.forward.events_of(id);
        for (index, event) in events.iter().enumerate() {
            self.checks
                .conflicts(&state, self.backward.before(id, index));
            self.direct(&state, event);
            self.forward.apply(&mut state, event);
            self.checks
                .written(event, self.backward.before(id, index + 1));
        }
        self.checks
            .conflicts(&state, self.backward.before(id, events.len()));
    }

    /// Looks at a call, return or store that takes a call or field value directly.
    fn direct(&mut self, state: &Helds, event: &NullEvent<'_>) {
        let Some(node) = event.node else {
            return;
        };
        match event.kind {
            Kind::Equality => self.compared(state, event),
            Kind::Call => self.arguments(event),
            Kind::Return => {
                let need = self.sites.return_need();
                self.checks
                    .sink(&event.operand, Some(node), node.span, need);
            }
            Kind::Store => {
                let need = self.sites.field_need(&event.name);
                let value = node.children.get(2);
                self.checks.sink(&event.operand, value, node.span, need);
            }
            Kind::Write | Kind::Kill | Kind::Deref | Kind::Compare => {}
        }
    }

    fn arguments(&mut self, call: &NullEvent<'_>) {
        for (index, arg) in call.args.iter().enumerate() {
            let need = self.sites.parameter_need(call, index);
            self.checks
                .sink(&arg.operand, Some(arg.node), arg.node.span, need);
        }
    }

    fn compared(&mut self, state: &Helds, event: &NullEvent<'_>) {
        let (Some(left), Some(right), Some(node)) =
            (event.args.first(), event.args.get(1), event.node)
        else {
            return;
        };
        if left.operand.non_null || right.operand.non_null {
            return;
        }
        let flow = |arg: &Arg<'_>| {
            self.forward
                .held(state, &arg.operand, Some(arg.node))
                .map(|held| held.flow)
        };
        if let (Some(first), Some(second)) = (flow(left), flow(right))
            && first != second
            && Flow::conflict(self.sites.qualifier.strict, first, second)
        {
            self.checks.add(
                Pattern::ComparingValuesWithIncompatibleTypeQualifiers,
                node.span,
            );
        }
    }
}
