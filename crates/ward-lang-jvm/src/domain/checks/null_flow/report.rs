//! Reports what the null data-flow of a body finds at a single event: a dereference of a variable
//! that is null or marked possibly null, a null check of a value already dereferenced, and a null
//! passed to a call, returned or stored where it must not be.

use super::events::{Kind, NullEvent, Operand};
use super::scope::{self, NullScope};
use super::solved::NullSolved;
use super::states::{self, Nullity, State};
use super::{Finding, Pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};

/// The single-event findings of the bodies of one file.
pub(super) struct NullReport<'a> {
    types: &'a UnitTypeFacts,
    scope: &'a NullScope,
    callees: &'a BTreeMap<String, BTreeSet<usize>>,
}

impl<'a> NullReport<'a> {
    /// A report over the facts, declarations and callee dereferences of the file.
    pub(super) const fn new(
        types: &'a UnitTypeFacts,
        scope: &'a NullScope,
        callees: &'a BTreeMap<String, BTreeSet<usize>>,
    ) -> Self {
        Self {
            types,
            scope,
            callees,
        }
    }

    /// The findings of the events of `body`, each looked at on its own.
    pub(super) fn direct(&self, body: &NullSolved<'_>) -> Vec<Finding> {
        let mut found = Vec::new();
        for (id, entry) in &body.thrown {
            let mut any = entry.clone();
            let mut normal = body.normal.get(id).cloned();
            for event in body.graph.events_of(*id) {
                found.extend(self.examine(body, event, normal.as_ref(), &any));
                states::apply(&mut any, event);
                if let Some(normal) = normal.as_mut() {
                    states::apply(normal, event);
                }
            }
        }
        found
    }

    fn examine(
        &self,
        body: &NullSolved<'_>,
        event: &NullEvent<'_>,
        normal: Option<&State>,
        any: &State,
    ) -> Option<Finding> {
        if event.kind == Kind::Call {
            return self.passed(body, event, normal);
        }
        let pattern = match event.kind {
            Kind::Deref => dereference(event, normal, any),
            Kind::Compare => compared(event, normal, any),
            Kind::Return => returned(body, event, normal),
            Kind::Store => self.stored(body, event, normal),
            _ => None,
        } ?;
        event.node.map(|node| Finding::at(pattern, node.span))
    }

    fn stored(
        &self,
        body: &NullSolved<'_>,
        event: &NullEvent<'_>,
        normal: Option<&State>,
    ) -> Option<Pattern> {
        let required = self
            .scope
            .non_null_fields
            .get(&body.type_name)
            .is_some_and(|names| names.contains(&event.name));
        (required && definitely_null(&event.operand, normal))
            .then_some(Pattern::StoreIntoNonnullField)
    }

    /// Looks at the arguments of `call` that are certainly null.
    fn passed(
        &self,
        body: &NullSolved<'_>,
        call: &NullEvent<'_>,
        normal: Option<&State>,
    ) -> Option<Finding> {
        let node = call.node?;
        let target = self.types.call_target(&node.span)?;
        if target.name == "equals" && target.parameters.len() == 1 {
            return None;
        }
        (0..call.args.len())
            .filter(|index| definitely_null(&call.args[*index].operand, normal))
            .find_map(|index| self.parameter(body, call, target, index))
            .map(|pattern| Finding::at(pattern, node.span))
    }

    fn parameter(
        &self,
        body: &NullSolved<'_>,
        call: &NullEvent<'_>,
        target: &CallTarget,
        index: usize,
    ) -> Option<Pattern> {
        if body
            .needs(self.types, self.scope)
            .argument(call, index)
            .is_some()
        {
            return Some(Pattern::NonnullParamViolation);
        }
        let declaring = target.declaring_type.as_ref()?;
        let key = scope::key(&declaring.name, &target.name, target.parameters.len());
        let callee = self.scope.methods.get(&key)?;
        if !self
            .callees
            .get(&key)
            .is_some_and(|derefed| derefed.contains(&index))
        {
            return None;
        }
        if callee.is_private || callee.is_static || callee.constructor {
            return Some(Pattern::NullParamDerefNonvirtual);
        }
        (callee.is_final || callee.closed_type)
            .then_some(Pattern::NullParamDerefAllTargetsDangerous)
    }
}

fn dereference(event: &NullEvent<'_>, normal: Option<&State>, any: &State) -> Option<Pattern> {
    let variable = event.variable?;
    let now = normal.and_then(|normal| normal.get(&variable).copied());
    let closing = event.name == "close";
    if now == Some(Nullity::Null) {
        return Some(if closing {
            Pattern::ClosingNull
        } else {
            Pattern::AlwaysNull
        });
    }
    if any.get(&variable) == Some(&Nullity::Null) {
        return Some(if closing {
            Pattern::ClosingNull
        } else {
            Pattern::AlwaysNullException
        });
    }
    (now == Some(Nullity::Parameter)).then_some(Pattern::ArgumentMightBeNull)
}

/// A null check of a variable that an earlier dereference already proved not null. A check in a
/// `finally` of a variable that may still be null when an exception skipped its assignment is
/// needed, so the check is reported only when every path, thrown ones too, dereferenced it.
fn compared(event: &NullEvent<'_>, normal: Option<&State>, any: &State) -> Option<Pattern> {
    let variable = event.variable?;
    (normal.and_then(|normal| normal.get(&variable)) == Some(&Nullity::Derefed)
        && any.get(&variable) == Some(&Nullity::Derefed))
        .then_some(Pattern::WouldHaveBeenNpe)
}

fn returned(
    body: &NullSolved<'_>,
    event: &NullEvent<'_>,
    normal: Option<&State>,
) -> Option<Pattern> {
    let name = body.graph.graph.body();
    let special = name.contains("#clone(") || name.contains("#toString(");
    let required = body.method.is_some_and(|method| method.non_null_return);
    (!special && required && definitely_null(&event.operand, normal))
        .then_some(Pattern::NonnullReturnViolation)
}

/// Whether `operand` is the literal null or a variable that holds null.
fn definitely_null(operand: &Operand, state: Option<&State>) -> bool {
    operand.is_null
        || state
            .zip(operand.variable)
            .is_some_and(|(state, variable)| state.get(&variable) == Some(&Nullity::Null))
}
