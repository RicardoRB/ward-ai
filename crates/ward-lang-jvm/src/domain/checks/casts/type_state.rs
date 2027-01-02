//! A forward data-flow analysis over the control-flow graph of one body: for each local variable,
//! the type of the value last assigned to it, when every path to the point agrees. Parameters,
//! captured variables, compound assignments and values of unknown type leave a variable unknown.
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, Span, SyntaxNode, VariableAccess,
};
use ward_analysis_api::domain::types::{TypeKind, TypeRef, UnitTypeFacts};

const ASSIGNMENT_PARTS: usize = 3;

/// The type of a value held by a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// The static type of the value assigned.
    pub ty: TypeRef,
    /// The names of the supertypes above the type, when they are known.
    pub ancestors: BTreeSet<String>,
    /// Whether `ancestors` is complete.
    pub ancestors_known: bool,
    /// Whether the value is of exactly this type: made by `new`, or a final type.
    pub exact: bool,
}

/// What the variables of a point hold, by where they are declared.
pub type State = BTreeMap<Span, Known>;

/// The analysis over one unit's type facts.
pub struct TypeState<'t> {
    types: &'t UnitTypeFacts,
}

impl<'t> TypeState<'t> {
    /// An analysis reading `types`.
    #[must_use]
    pub const fn new(types: &'t UnitTypeFacts) -> Self {
        Self { types }
    }

    /// Visits every node of every block reachable from the entry, in block order, with the state
    /// of the variables before it.
    pub fn walk(
        &self,
        graph: &ControlFlowGraph,
        visitor: &mut dyn FnMut(&SyntaxNode, &BasicBlock, &State),
    ) {
        let entry = self.fixpoint(graph);
        for block in graph.blocks() {
            let Some(before) = entry.get(&block.id) else {
                continue;
            };
            let mut state = before.clone();
            for node in block.nodes.iter() {
                visitor(node, block, &state);
                self.apply(block, node, &mut state);
            }
        }
    }

    fn fixpoint(&self, graph: &ControlFlowGraph) -> BTreeMap<usize, State> {
        let mut entry = BTreeMap::from([(graph.entry(), State::new())]);
        let mut pending = VecDeque::from([graph.entry()]);
        while let Some(id) = pending.pop_front() {
            let Some(block) = graph.blocks().get(id) else {
                continue;
            };
            let mut state = entry.get(&id).cloned().unwrap_or_default();
            for node in block.nodes.iter() {
                self.apply(block, node, &mut state);
            }
            for edge in &block.successors {
                let merged = entry
                    .get(&edge.target)
                    .map_or_else(|| state.clone(), |known| meet(known, &state));
                if entry.get(&edge.target) != Some(&merged) {
                    entry.insert(edge.target, merged);
                    pending.push_back(edge.target);
                }
            }
        }
        entry
    }

    /// Applies the writes of `node` to `state`.
    fn apply(&self, block: &BasicBlock, node: &SyntaxNode, state: &mut State) {
        for access in block
            .accesses
            .iter()
            .filter(|a| inside(&node.span, &a.span))
        {
            match access.kind {
                AccessKind::Write => {
                    match value_of(node, access).and_then(|value| self.known(value)) {
                        Some(known) => state.insert(access.declaration, known),
                        None => state.remove(&access.declaration),
                    };
                }
                AccessKind::Parameter | AccessKind::Capture => {
                    state.remove(&access.declaration);
                }
                _ => {}
            }
        }
    }

    /// What the facts say about the value of `expression`, if its type is known.
    fn known(&self, expression: &SyntaxNode) -> Option<Known> {
        let span = &expression.span;
        let ty = self
            .types
            .type_of(span)
            .filter(|known| !known.primitive || known.array_depth > 0)?;
        let ancestors: BTreeSet<String> = self
            .types
            .members_of(span)
            .map(|members| members.ancestors.iter().map(|a| a.name.clone()).collect())
            .unwrap_or_default();
        let created = expression
            .children
            .first()
            .is_some_and(|c| c.kind == "'new'");
        let final_type = self.types.shape_of(span).is_some_and(|shape| {
            shape.is_final || matches!(shape.kind, TypeKind::Enum | TypeKind::Record)
        });
        Some(Known {
            ty: ty.clone(),
            ancestors_known: !ancestors.is_empty(),
            ancestors,
            exact: created || final_type,
        })
    }
}

/// Keeps the variables that both states hold with the same type.
fn meet(left: &State, right: &State) -> State {
    left.iter()
        .filter(|(span, known)| right.get(span) == Some(known))
        .map(|(span, known)| (*span, known.clone()))
        .collect()
}

fn inside(outer: &Span, inner: &Span) -> bool {
    inner.start_offset() >= outer.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// The expression assigned to the variable by a simple declaration or assignment.
fn value_of<'a>(node: &'a SyntaxNode, write: &VariableAccess) -> Option<&'a SyntaxNode> {
    let mut all = vec![node];
    all.extend(all_descendants(node));
    for candidate in all {
        if candidate.kind == "variableDeclarator" && declares(candidate, write) {
            return candidate
                .children
                .iter()
                .find(|child| child.kind == "variableInitializer")
                .and_then(|init| init.children.iter().find(|c| c.kind == "expression"));
        }
        if is_assignment(candidate)
            && candidate.children.len() == ASSIGNMENT_PARTS
            && candidate.children[1].kind == "'='"
            && candidate.children[0].span == write.span
        {
            return Some(&candidate.children[2]);
        }
    }
    None
}

fn declares(declarator: &SyntaxNode, write: &VariableAccess) -> bool {
    declarator
        .children
        .iter()
        .any(|child| child.kind == "variableDeclaratorId" && child.span == write.span)
}
