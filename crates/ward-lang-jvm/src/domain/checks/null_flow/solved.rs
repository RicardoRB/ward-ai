//! The null data-flow of one body, solved: the events, the state without and with the edges that
//! statements take when they throw, and what every path dereferences.

use super::backward::{Backward, Use};
use super::events::{self, Kind, NullEvent, Test};
use super::scope::{Method, NullScope, key};
use super::states::{self, Nullity, State};
use super::syntax::{NON_NULL, after_dot};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AccessKind, ControlFlowGraph, Span, VariableAccess};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::text;

/// A control-flow graph with the nullness events of each block and the test that ends each
/// branching block.
pub(super) struct NullGraph<'a> {
    /// The graph.
    pub graph: &'a ControlFlowGraph,
    /// The events of each block, by block id.
    pub events: Vec<Vec<NullEvent<'a>>>,
    /// The branch test of each block that has one, by block id.
    pub tests: BTreeMap<usize, Test>,
    /// The blocks that call a method which never returns, so no normal edge leaves them.
    pub never: BTreeSet<usize>,
}

impl<'a> NullGraph<'a> {
    fn of(graph: &'a ControlFlowGraph, scope: &NullScope, type_name: &str) -> Self {
        let events: Vec<Vec<NullEvent<'a>>> = graph.blocks().iter().map(events::of).collect();
        Self {
            graph,
            never: graph
                .blocks()
                .iter()
                .filter(|block| events[block.id].iter().any(|event| never_returns(event, scope, type_name)))
                .map(|block| block.id)
                .collect(),
            events,
            tests: graph
                .blocks()
                .iter()
                .filter_map(|block| events::test(block).map(|test| (block.id, test)))
                .collect(),
        }
    }

    /// The events of block `id`.
    pub(super) fn events_of(&self, id: usize) -> &[NullEvent<'a>] {
        self.events.get(id).map_or(&[], Vec::as_slice)
    }
}

/// Whether the event is a call, on this type, of one of its methods that never returns.
fn never_returns(event: &NullEvent<'_>, scope: &NullScope, type_name: &str) -> bool {
    let (Kind::Call, Some(node)) = (event.kind, event.node) else {
        return false;
    };
    let own = match node.children.as_slice() {
        [receiver, _, _] => {
            let written = text(receiver);
            written == "this" || written == type_name
        }
        _ => true,
    };
    own && scope
        .methods
        .get(&key(type_name, &event.name, event.args.len()))
        .is_some_and(|method| method.never_returns)
}

/// One solved body.
pub(super) struct NullSolved<'a> {
    /// The body.
    pub graph: NullGraph<'a>,
    /// The simple name of the type that declares it, or empty.
    pub type_name: String,
    /// The method, if the file declares it unambiguously.
    pub method: Option<Method>,
    /// The state at the start of each block that normal control flow reaches.
    pub normal: BTreeMap<usize, State>,
    /// The state at the start of each block that any flow reaches.
    pub thrown: BTreeMap<usize, State>,
    /// What every path from each point dereferences.
    pub backward: Backward,
}

impl<'a> NullSolved<'a> {
    /// Solves `body`, whose name is `Type#name(count)` or a lambda.
    pub(super) fn of(body: &'a ControlFlowGraph, scope: &NullScope, types: &UnitTypeFacts) -> Self {
        let name = body.body();
        let hash = name.find('#');
        let owner = hash.map_or("", |hash| &name[..hash]);
        let type_name = owner
            .rsplit(['.', '$'])
            .next()
            .unwrap_or_default()
            .to_owned();
        // A graph names a type of a package `package:Type`.
        let simple = type_name.rsplit(':').next().unwrap_or_default();
        let graph = NullGraph::of(body, scope, simple);
        let method = hash.and_then(|hash| {
            scope
                .methods
                .get(&format!("{type_name}{}", &name[hash..]))
                .copied()
        });
        let initial = initial(body, scope);
        let needs = Needs {
            types,
            scope,
            type_name: &type_name,
            method,
            arguments: RefCell::default(),
        };
        let backward = Backward::solve(&graph, &needs);
        let normal = states::entries(&graph, false, &initial);
        let thrown = states::entries(&graph, true, &initial);
        Self {
            graph,
            type_name,
            method,
            normal,
            thrown,
            backward,
        }
    }

    /// The uses of this body that need a value that is not null.
    pub(super) fn needs<'b>(&'b self, types: &'b UnitTypeFacts, scope: &'b NullScope) -> Needs<'b> {
        Needs {
            types,
            scope,
            type_name: &self.type_name,
            method: self.method,
            arguments: RefCell::default(),
        }
    }
}

fn initial(body: &ControlFlowGraph, scope: &NullScope) -> State {
    parameters(body)
        .into_iter()
        .filter(|access| {
            scope
                .nullable_parameters
                .contains(&access.declaration.start_offset())
        })
        .map(|access| (access.declaration, Nullity::Parameter))
        .collect()
}

/// The parameter accesses of the body, in the order of the parameters.
pub(crate) fn parameters(body: &ControlFlowGraph) -> Vec<&VariableAccess> {
    body.blocks()
        .get(body.entry())
        .map(|entry| {
            entry
                .accesses
                .iter()
                .filter(|access| access.kind == AccessKind::Parameter)
                .collect()
        })
        .unwrap_or_default()
}

/// The uses that need a value that is not null, as the annotations of the file and calls say.
pub(super) struct Needs<'a> {
    types: &'a UnitTypeFacts,
    scope: &'a NullScope,
    type_name: &'a str,
    method: Option<Method>,
    /// Why each argument of each call needs a value, asked once: the fixpoint asks again for every
    /// pass over the body.
    arguments: RefCell<BTreeMap<(Span, usize), Option<Use>>>,
}

impl Needs<'_> {
    /// Why argument `index` of `call` needs a value, if it does.
    pub(super) fn argument(&self, call: &NullEvent<'_>, index: usize) -> Option<Use> {
        let at = call.node?.span;
        if let Some(known) = self.arguments.borrow().get(&(at, index)) {
            return *known;
        }
        let found = self.argument_at(at, index);
        self.arguments.borrow_mut().insert((at, index), found);
        found
    }

    fn argument_at(&self, at: Span, index: usize) -> Option<Use> {
        let target = self.types.call_target(&at)?;
        let annotations = target.parameter_annotations.get(index)?;
        annotations
            .iter()
            .any(|name| NON_NULL.contains(&after_dot(name)))
            .then_some(Use::Parameter)
    }

    /// Whether the method requires the value it returns to be not null.
    pub(super) fn returns(&self) -> bool {
        self.method.is_some_and(|method| method.non_null_return)
    }

    /// Whether the field requires the value stored into it to be not null.
    pub(super) fn field(&self, name: &str) -> bool {
        self.scope
            .non_null_fields
            .get(self.type_name)
            .is_some_and(|names| names.contains(name))
    }
}
