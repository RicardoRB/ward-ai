//! Substitutes type parameters and binds the names of a type to a scope, as 0.12.x `Instantiate`
//! does: a name that already resolves keeps its scope.

use super::model::{Guard, Member, Param, PRIMITIVES, Sig, TsType};
use super::program::{Lookup, NameRef};
use std::collections::HashMap;
use std::sync::Arc;

/// A substitution of type parameters by name.
pub type Subst = HashMap<String, TsType>;

/// `ty` with `subst` applied and its names bound to `scope`.
pub fn apply(ty: &TsType, subst: &Subst, scope: Option<&Lookup>) -> TsType {
    match ty {
        TsType::Named(name, args, reference) => named(name, args, reference.as_ref(), subst, scope),
        TsType::Union(parts) => TsType::Union(all(parts, subst, scope)),
        TsType::Inter(parts) => TsType::Inter(all(parts, subst, scope)),
        TsType::Tuple(elements) => TsType::Tuple(all(elements, subst, scope)),
        TsType::Arr(element) => TsType::Arr(Box::new(apply(element, subst, scope))),
        TsType::Fn(sig) => TsType::Fn(Box::new(apply_sig(sig, subst, scope))),
        TsType::Obj(members) => TsType::Obj(members.iter().map(|member| apply_member(member, subst, scope)).collect()),
        TsType::Typeof(..) | TsType::Unknown => ty.clone(),
    }
}

fn named(name: &str, args: &[TsType], reference: Option<&Arc<NameRef>>, subst: &Subst, scope: Option<&Lookup>) -> TsType {
    if args.is_empty()
        && let Some(found) = subst.get(name) {
            return found.clone();
        }
    let bound = match (reference, scope) {
        (Some(reference), _) => Some(Arc::clone(reference)),
        (None, Some(scope)) if is_reference(name) => Some(Arc::new(NameRef::new(scope.clone(), name))),
        _ => None,
    };
    TsType::Named(name.to_owned(), all(args, subst, scope), bound)
}

fn is_reference(name: &str) -> bool {
    name.chars().next().is_some_and(|first| first != '"' && !first.is_ascii_digit() && first != '-') && !super::literals::starts_number(name) && !PRIMITIVES.contains(&name)
}

fn all(types: &[TsType], subst: &Subst, scope: Option<&Lookup>) -> Vec<TsType> {
    types.iter().map(|ty| apply(ty, subst, scope)).collect()
}

/// `sig` with `subst` applied, its own type parameters left alone.
pub fn apply_sig(sig: &Sig, subst: &Subst, scope: Option<&Lookup>) -> Sig {
    let mut inner = subst.clone();
    for name in &sig.type_params {
        inner.remove(name);
    }
    let params = sig.params.iter().map(|param| Param { name: param.name.clone(), ty: apply(&param.ty, &inner, scope), optional: param.optional, rest: param.rest }).collect();
    let guard = sig.guard.as_ref().map(|guard| Box::new(Guard { param: guard.param.clone(), ty: apply(&guard.ty, &inner, scope) }));
    Sig { type_params: sig.type_params.clone(), params, returns: apply(&sig.returns, &inner, scope), guard }
}

/// `member` with `subst` applied.
pub fn apply_member(member: &Member, subst: &Subst, scope: Option<&Lookup>) -> Member {
    Member {
        name: member.name.clone(),
        ty: apply(&member.ty, subst, scope),
        sigs: member.sigs.iter().map(|sig| apply_sig(sig, subst, scope)).collect(),
        flags: member.flags,
        decorators: member.decorators.clone(),
    }
}
