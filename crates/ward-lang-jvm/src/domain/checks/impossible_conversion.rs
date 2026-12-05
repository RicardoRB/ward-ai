//! A cast or `instanceof` that can never succeed because of what a local variable holds: the
//! value last assigned to it is of exactly one known type, and the target is neither that type
//! nor one above it. The types come from a data-flow analysis over the control-flow graph of
//! each body, so a variable declared as `Object` but set to a `String` is known as a `String`.
use super::support::all_descendants;
use super::type_state::{Known, State, TypeState};
use crate::domain::flow::JavaControlFlow;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::ControlFlowLowering;
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, text};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const EXPRESSION: &str = "expression";
const TYPE_TYPE: &str = "typeType";
const CAST_PARTS: usize = 4;
const INSTANCEOF_PARTS: usize = 3;

/// What the check reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A cast between types where neither is above the other.
    Cast,
    /// A cast of a value of exactly one type to a subtype of it.
    Downcast,
    /// An `instanceof` test that is always false.
    Instanceof,
    /// A cast of a primitive array to another primitive array type.
    PrimitiveArrayCast,
}

impl Mode {
    /// The mode written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "cast" => Some(Self::Cast),
            "downcast" => Some(Self::Downcast),
            "instanceof" => Some(Self::Instanceof),
            "primitive-array-cast" => Some(Self::PrimitiveArrayCast),
            _ => None,
        }
    }
}

/// The check: the conversions of one mode that cannot succeed.
pub struct ImpossibleConversionCheck {
    mode: Mode,
    message: String,
}

impl ImpossibleConversionCheck {
    /// A check of `mode` with the message of the rule.
    #[must_use]
    pub const fn new(mode: Mode, message: String) -> Self {
        Self { mode, message }
    }

    fn impossible(
        &self,
        node: &SyntaxNode,
        block: &BasicBlock,
        known: &State,
        types: &UnitTypeFacts,
    ) -> bool {
        if node.kind != EXPRESSION {
            return false;
        }
        let parts = &node.children;
        let cast =
            parts.len() == CAST_PARTS && text(&parts[0]) == "(" && parts[1].kind == TYPE_TYPE;
        let test = parts.len() >= INSTANCEOF_PARTS && text(&parts[1]) == "instanceof";
        if !(if self.mode == Mode::Instanceof {
            test
        } else {
            cast
        }) {
            return false;
        }
        let operand = if cast { &parts[3] } else { &parts[0] };
        let target = if cast { &parts[1] } else { type_of_test(parts) };
        held(operand, block, known)
            .zip(types.type_of(&target.span))
            .is_some_and(|(value, wanted)| self.conflict(value, wanted, target, types))
    }

    fn conflict(
        &self,
        value: &Known,
        wanted: &TypeRef,
        target: &SyntaxNode,
        types: &UnitTypeFacts,
    ) -> bool {
        if !value.exact {
            return false;
        }
        if self.mode == Mode::PrimitiveArrayCast {
            primitive_arrays(&value.ty, wanted)
        } else {
            self.unrelated_classes(value, wanted, target, types)
        }
    }

    fn unrelated_classes(
        &self,
        value: &Known,
        wanted: &TypeRef,
        target: &SyntaxNode,
        types: &UnitTypeFacts,
    ) -> bool {
        let classes = value.ty.array_depth == 0 && wanted.array_depth == 0;
        let related = value.ty.name == wanted.name || value.ancestors.contains(&wanted.name);
        if !classes || related || !value.ancestors_known {
            return false;
        }
        if self.mode == Mode::Instanceof {
            return true;
        }
        let above: BTreeSet<&str> = types
            .members_of(&target.span)
            .map(|members| members.ancestors.iter().map(|a| a.name.as_str()).collect())
            .unwrap_or_default();
        !above.is_empty() && above.contains(value.ty.name.as_str()) == (self.mode == Mode::Downcast)
    }
}

impl RuleCheck for ImpossibleConversionCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(
            &[EXPRESSION, TYPE_TYPE],
            &[FactKind::Type, FactKind::Shape, FactKind::Members],
        )
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        let state = TypeState::new(types);
        let mut matches = Vec::new();
        for graph in JavaControlFlow.lower(unit, root).graphs {
            state.walk(&graph, &mut |node, block, known| {
                let mut candidates = vec![node];
                candidates.extend(all_descendants(node));
                matches.extend(
                    candidates
                        .into_iter()
                        .filter(|c| self.impossible(c, block, known, types))
                        .map(|c| RuleMatch::at(c.span, self.message.clone())),
                );
            });
        }
        matches
    }
}

fn type_of_test(parts: &[SyntaxNode]) -> &SyntaxNode {
    let last = &parts[parts.len() - 1];
    if last.kind == TYPE_TYPE {
        return last;
    }
    all_descendants(last)
        .into_iter()
        .find(|node| node.kind == TYPE_TYPE)
        .unwrap_or(last)
}

fn is_name(written: &str) -> bool {
    let mut chars = written.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// What the local variable named by `operand` holds, if it is known.
fn held<'k>(operand: &SyntaxNode, block: &BasicBlock, known: &'k State) -> Option<&'k Known> {
    if !is_name(&text(operand)) {
        return None;
    }
    block
        .accesses
        .iter()
        .filter(|access| access.kind == AccessKind::Read && access.span == operand.span)
        .find_map(|access| known.get(&access.declaration))
}

fn primitive_arrays(held: &TypeRef, wanted: &TypeRef) -> bool {
    held.primitive
        && wanted.primitive
        && held.array_depth > 0
        && wanted.array_depth > 0
        && (held.name != wanted.name || held.array_depth != wanted.array_depth)
}
