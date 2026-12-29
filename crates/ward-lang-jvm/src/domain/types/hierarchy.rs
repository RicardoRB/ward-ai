//! Supertypes and members over the classes a unit can see, with the type arguments of the site of
//! the lookup applied.
use super::classes::Classes;
use super::jtype::{Bindings, JType, OBJECT};
use super::model::{Arity, CONSTRUCTOR, JvmClass, JvmField, JvmMethod};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

/// A member found on a type, with the class that declares it and the type arguments of that class
/// as seen from the site of the lookup.
#[derive(Clone)]
pub(super) struct Found<T> {
    pub member: T,
    pub owner: Arc<JvmClass>,
    pub bindings: Bindings,
    /// The numbers of arguments of the unresolved methods of this name that the lookup passed.
    pub unread: Vec<Arity>,
}

impl Classes {
    /// Maps the type parameters of `owner` to the arguments of `site`; a raw type erases.
    pub(super) fn bindings(&self, owner: &JvmClass, args: &[JType]) -> Bindings {
        let matching = args.len() == owner.type_params.len();
        owner
            .type_params
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let bound = if matching {
                    args[index].clone()
                } else {
                    JType::class(parameter.bounds.first().map_or(OBJECT, JType::erased_name))
                };
                (parameter.name.clone(), bound)
            })
            .collect()
    }

    /// The type of `name` with its own type parameters as arguments.
    pub(super) fn self_type(&self, name: &str) -> JType {
        let args = self
            .find(name)
            .map(|owner| owner.type_params.iter().map(|p| JType::Var(p.name.clone())).collect())
            .unwrap_or_default();
        JType::Class { name: name.to_owned(), args }
    }

    /// The direct supertypes of a class type with its arguments applied.
    pub(super) fn direct_supertypes(&self, site: &JType) -> Vec<JType> {
        let JType::Class { name, args } = site else { return Vec::new() };
        let Some(owner) = self.find(name) else { return Vec::new() };
        let bound = self.bindings(&owner, args);
        let mut supers: Vec<JType> = owner
            .supertypes()
            .into_iter()
            .map(|declared| declared.substitute(&bound))
            .filter(|applied| matches!(applied, JType::Class { .. }))
            .collect();
        if owner.superclass.is_none() && name != OBJECT {
            supers.insert(0, JType::object());
        }
        supers
    }

    /// `site` viewed as the class `target`, such as an `ArrayList` as a `List`.
    pub(super) fn as_super(&self, site: &JType, target: &str) -> Option<JType> {
        let mut pending = VecDeque::from([site.clone()]);
        let mut seen = HashSet::new();
        while let Some(next) = pending.pop_front() {
            if next.is_named(target) {
                return Some(next);
            }
            if seen.insert(next.erased_name().to_owned()) {
                pending.extend(self.direct_supertypes(&next));
            }
        }
        None
    }

    pub(super) fn is_subclass(&self, sub: &str, sup: &str) -> bool {
        sup == OBJECT || self.as_super(&JType::class(sub), sup).is_some()
    }

    /// The field `name` on `site` or its supertypes.
    pub(super) fn field(&self, site: &JType, name: &str) -> Option<Found<JvmField>> {
        let mut pending = VecDeque::from([site.clone()]);
        let mut seen = HashSet::new();
        while let Some(next) = pending.pop_front() {
            let JType::Class { name: class, args } = &next else { continue };
            let Some(owner) = self.find(class) else { continue };
            if !seen.insert(class.clone()) {
                continue;
            }
            if let Some(field) = owner.fields.iter().find(|field| field.name == name) {
                let bindings = self.bindings(&owner, args);
                return Some(Found { member: field.clone(), owner, bindings, unread: Vec::new() });
            }
            pending.extend(self.direct_supertypes(&next));
        }
        None
    }

    /// The methods named `name` on `site`, nearest first, those a nearer one overrides removed.
    pub(super) fn methods(&self, site: &JType, name: &str) -> Vec<Found<JvmMethod>> {
        let mut unread = Vec::new();
        let mut found = self.lookup(site, name, &mut unread);
        Self::pass_on(&mut found, &unread);
        found
    }

    /// Tells every candidate which numbers of arguments an unresolved method beside it takes.
    pub(super) fn pass_on(candidates: &mut [Found<JvmMethod>], unread: &[Arity]) {
        if !unread.is_empty() {
            candidates.iter_mut().for_each(|candidate| candidate.unread = unread.to_vec());
        }
    }

    /// As `methods`, for a lookup that goes on elsewhere: the unresolved methods of `name` that it
    /// passes are added to `unread`.
    pub(super) fn lookup(&self, site: &JType, name: &str, unread: &mut Vec<Arity>) -> Vec<Found<JvmMethod>> {
        let mut found = Vec::new();
        let mut signatures = HashSet::new();
        let mut pending = VecDeque::from([site.clone()]);
        let mut seen = HashSet::new();
        while let Some(next) = pending.pop_front() {
            let JType::Class { name: class, args } = &next else { continue };
            let Some(owner) = self.find(class) else { continue };
            if !seen.insert(class.clone()) {
                continue;
            }
            let bound = self.bindings(&owner, args);
            unread.extend(owner.unresolved.iter().filter(|method| method.name == name).map(|method| method.arity));
            for method in owner.methods.iter().filter(|method| method.name == name) {
                if signatures.insert(erased_signature(method, &bound)) {
                    found.push(Found { member: method.clone(), owner: Arc::clone(&owner), bindings: visible(method, &bound), unread: Vec::new() });
                }
            }
            if name != CONSTRUCTOR {
                pending.extend(self.direct_supertypes(&next));
            }
        }
        found
    }

    /// The binary name of the member class `name` of `owner` or its supertypes.
    pub(super) fn member_class(&self, owner: &str, name: &str) -> Option<String> {
        let mut pending = VecDeque::from([JType::class(owner)]);
        let mut seen = HashSet::new();
        while let Some(next) = pending.pop_front() {
            let candidate = format!("{}${name}", next.erased_name());
            if self.exists(&candidate) {
                return Some(candidate);
            }
            if seen.insert(next.erased_name().to_owned()) {
                pending.extend(self.direct_supertypes(&next));
            }
        }
        None
    }
}

fn visible(method: &JvmMethod, bound: &Bindings) -> Bindings {
    let mut visible = bound.clone();
    method.type_params.iter().for_each(|parameter| {
        visible.remove(&parameter.name);
    });
    visible
}

fn erased_signature(method: &JvmMethod, bound: &Bindings) -> String {
    method.params.iter().map(|parameter| erasure(&parameter.substitute(bound))).collect::<Vec<_>>().join(",")
}

/// The erasure of a type as text: a class name, a primitive, or either with brackets.
pub(super) fn erasure(ty: &JType) -> String {
    match ty {
        JType::Primitive(name) => name.clone(),
        JType::Class { name, .. } => name.clone(),
        JType::Array(component) => format!("{}[]", erasure(component)),
        JType::Var(_) => OBJECT.to_owned(),
        JType::Wildcard { bound: Some(bound), upper: true } => erasure(bound),
        JType::Wildcard { .. } => OBJECT.to_owned(),
    }
}
