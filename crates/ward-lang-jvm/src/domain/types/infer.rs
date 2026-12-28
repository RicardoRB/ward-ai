//! Infers the type variables of a generic method from its arguments, and reads the shape of a
//! functional interface.
use super::classes::Classes;
use super::hierarchy::Found;
use super::jtype::{Bindings, JType};
use super::model::{ABSTRACT, JvmMethod, Kind};
use super::overload::{Argument, parameter_at};
use std::collections::HashSet;

/// The parameters and result of the one abstract method of a functional interface.
pub(super) struct Shape {
    pub params: Vec<JType>,
    pub returns: JType,
}

impl Classes {
    /// The bindings of the type parameters of `chosen` that its arguments settle.
    pub(super) fn infer(&self, chosen: &Found<JvmMethod>, arguments: &[Argument]) -> Bindings {
        let variables: HashSet<String> = chosen.member.type_params.iter().map(|p| p.name.clone()).collect();
        let mut bound = Bindings::new();
        if variables.is_empty() {
            return bound;
        }
        let params: Vec<JType> = chosen.member.params.iter().map(|p| p.substitute(&chosen.bindings)).collect();
        let varargs = chosen.member.is_varargs() && arguments.len() != params.len();
        for (index, argument) in arguments.iter().enumerate() {
            if let (false, Some(actual)) = (argument.deferred(), &argument.ty) {
                self.unify(&parameter_at(&params, index, varargs), actual, &variables, &mut bound);
            }
        }
        bound
    }

    /// Binds the variables in `pattern` to what `actual` has in their place.
    pub(super) fn unify(&self, pattern: &JType, actual: &JType, variables: &HashSet<String>, bound: &mut Bindings) {
        match (pattern, actual) {
            (JType::Var(name), _) if variables.contains(name) => self.bind(name, &actual.boxed(), bound),
            (JType::Array(component), JType::Array(other)) => self.unify(component, other, variables, bound),
            (JType::Wildcard { bound: Some(inner), .. }, _) => self.unify(inner, actual, variables, bound),
            (JType::Class { name, args }, JType::Class { .. }) => {
                if let Some(JType::Class { args: seen, .. }) = self.as_super(actual, name).filter(|view| view_arity(view) == args.len()) {
                    args.iter().zip(&seen).for_each(|(each, other)| self.unify(each, other, variables, bound));
                }
            }
            _ => {}
        }
    }

    fn bind(&self, name: &str, actual: &JType, bound: &mut Bindings) {
        if actual.is_null() || matches!(actual, JType::Wildcard { .. }) {
            return;
        }
        let replace = match bound.get(name) {
            None => Some(actual.clone()),
            Some(existing) if self.assignable(existing, actual, true) && existing != actual => Some(actual.clone()),
            Some(existing) if !self.assignable(actual, existing, true) => Some(JType::object()),
            Some(_) => None,
        };
        if let Some(replacement) = replace {
            bound.insert(name.to_owned(), replacement);
        }
    }

    /// The shape of the functional interface `ty`, none when it is not one.
    pub(super) fn shape(&self, ty: &JType) -> Option<Shape> {
        let JType::Class { name, args } = ty else { return None };
        let owner = self.find(name)?;
        if owner.kind != Kind::Interface {
            return None;
        }
        let mut abstracts = Vec::new();
        self.collect_abstract(&JType::Class { name: name.clone(), args: args.clone() }, &mut abstracts, &mut HashSet::new());
        let [single] = abstracts.as_slice() else { return None };
        let stripped: Bindings = single.bindings.iter().map(|(n, v)| (n.clone(), strip(v))).collect();
        Some(Shape {
            params: single.member.params.iter().map(|p| p.substitute(&stripped)).collect(),
            returns: single.member.returns.substitute(&stripped),
        })
    }

    fn collect_abstract(&self, site: &JType, out: &mut Vec<Found<JvmMethod>>, seen: &mut HashSet<String>) {
        let JType::Class { name, args } = site else { return };
        let Some(owner) = self.find(name) else { return };
        if !seen.insert(name.clone()) {
            return;
        }
        let bound = self.bindings(&owner, args);
        for method in &owner.methods {
            let new = out.iter().all(|found| found.member.name != method.name);
            if method.access & ABSTRACT != 0 && !object_method(method) && new {
                out.push(Found { member: method.clone(), owner: owner.clone(), bindings: bound.clone(), unread: Vec::new() });
            }
        }
        for parent in &owner.interfaces {
            self.collect_abstract(&parent.substitute(&bound), out, seen);
        }
    }
}

fn view_arity(view: &JType) -> usize {
    match view {
        JType::Class { args, .. } => args.len(),
        _ => 0,
    }
}

fn strip(ty: &JType) -> JType {
    match ty {
        JType::Wildcard { bound, .. } => bound.as_deref().cloned().unwrap_or_else(JType::object),
        other => other.clone(),
    }
}

fn object_method(method: &JvmMethod) -> bool {
    matches!((method.name.as_str(), method.params.len()), ("equals", 1) | ("hashCode" | "toString", 0))
}
