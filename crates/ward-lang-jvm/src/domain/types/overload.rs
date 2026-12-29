//! Picks the method a call reaches among the candidates, in the three phases of the language:
//! strict, loose (boxing) and variable arity.
use super::classes::Classes;
use super::hierarchy::Found;
use super::jtype::{Bindings, JType};
use super::model::JvmMethod;
use std::collections::HashSet;

const STRICT: usize = 1;
const VARARGS: usize = 3;

/// What is known about an argument: its type, or for a lambda its arity, or a method reference.
#[derive(Clone, Default)]
pub(super) struct Argument {
    pub ty: Option<JType>,
    pub arity: Option<usize>,
    pub reference: bool,
    /// Whether the argument is a value whose type is not known; `null` is not one.
    pub unknown: bool,
}

impl Argument {
    pub(super) fn of(ty: Option<JType>) -> Self {
        Self { ty, ..Self::default() }
    }

    pub(super) fn deferred(&self) -> bool {
        self.arity.is_some() || self.reference
    }
}

/// The type the parameter at `index` takes; the elements of the last one when it is variable arity.
pub(super) fn parameter_at(params: &[JType], index: usize, varargs: bool) -> JType {
    let Some(last) = params.last() else { return JType::object() };
    match last {
        JType::Array(component) if varargs && index + 1 >= params.len() => component.as_ref().clone(),
        _ => params[index.min(params.len() - 1)].clone(),
    }
}

impl Classes {
    pub(super) fn select(&self, candidates: &[Found<JvmMethod>], arguments: &[Argument]) -> Option<Found<JvmMethod>> {
        (STRICT..=VARARGS).find_map(|phase| {
            let applicable: Vec<&Found<JvmMethod>> =
                candidates.iter().filter(|candidate| self.applicable(candidate, arguments, phase)).collect();
            (!applicable.is_empty()).then(|| {
                let chosen = self.most_specific(&applicable, phase == VARARGS);
                chosen.map(|chosen| Self::hedged(chosen, &applicable, arguments))
            })
        })?
    }

    /// The chosen method without what it says of its parameters, when the call may reach another
    /// one: an unresolved method of the name that takes as many arguments, or, with an argument of
    /// unknown type, another candidate that says something else.
    fn hedged(mut chosen: Found<JvmMethod>, applicable: &[&Found<JvmMethod>], arguments: &[Argument]) -> Found<JvmMethod> {
        let unread = chosen.unread.iter().any(|arity| arity.takes(arguments.len()));
        let undecided = arguments.iter().any(|argument| argument.unknown)
            && applicable.iter().any(|other| other.member.param_annotations != chosen.member.param_annotations);
        if unread || undecided {
            chosen.member.param_annotations.clear();
        }
        chosen
    }

    /// The parameters of a candidate as the site sees them, its own type variables erased.
    pub(super) fn erased_params(candidate: &Found<JvmMethod>) -> Vec<JType> {
        let mut erased: Bindings = candidate.bindings.clone();
        for parameter in &candidate.member.type_params {
            erased.insert(parameter.name.clone(), parameter.bounds.first().cloned().unwrap_or_else(JType::object));
        }
        candidate.member.params.iter().map(|p| p.substitute(&erased)).collect()
    }

    fn applicable(&self, candidate: &Found<JvmMethod>, arguments: &[Argument], phase: usize) -> bool {
        let params = Self::erased_params(candidate);
        let varargs = phase == VARARGS;
        let arity = if varargs {
            candidate.member.is_varargs() && arguments.len() + 1 >= params.len()
        } else {
            params.len() == arguments.len()
        };
        arity
            && arguments
                .iter()
                .enumerate()
                .all(|(index, argument)| self.accepts(&parameter_at(&params, index, varargs), argument, phase > STRICT))
    }

    fn accepts(&self, parameter: &JType, argument: &Argument, loose: bool) -> bool {
        if argument.reference {
            return !parameter.is_primitive();
        }
        if let Some(arity) = argument.arity {
            return self.shape(parameter).is_some_and(|shape| shape.params.len() == arity);
        }
        argument.ty.as_ref().is_none_or(|ty| self.assignable(ty, parameter, loose))
    }

    fn most_specific(&self, applicable: &[&Found<JvmMethod>], varargs: bool) -> Option<Found<JvmMethod>> {
        if let [only] = applicable {
            return Some((*only).clone());
        }
        let best: Vec<&&Found<JvmMethod>> = applicable
            .iter()
            .filter(|candidate| applicable.iter().all(|other| self.more_specific(candidate, other, varargs)))
            .collect();
        if let [one] = best.as_slice() {
            return Some((**one).clone());
        }
        let signatures: HashSet<String> = applicable.iter().map(|c| format!("{:?}", Self::erased_params(c))).collect();
        (signatures.len() == 1).then(|| (*applicable[0]).clone())
    }

    fn more_specific(&self, first: &Found<JvmMethod>, second: &Found<JvmMethod>, varargs: bool) -> bool {
        let left = Self::erased_params(first);
        let right = Self::erased_params(second);
        let count = left.len().max(right.len());
        (0..count).all(|index| {
            let a = parameter_at(&left, index.min(left.len().saturating_sub(1)), varargs);
            let b = parameter_at(&right, index.min(right.len().saturating_sub(1)), varargs);
            self.assignable(&a, &b, false)
        })
    }
}
