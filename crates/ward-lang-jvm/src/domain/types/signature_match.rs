//! Whether a method has the signature of one it overrides, from the classes the typer knows. Each
//! declaration is erased in terms of its own class, and the generic types are compared after the
//! superclass arguments stand for the class parameters. What cannot be told is not the same.
use super::classes::Classes;
use super::jtype::{Bindings, JType};
use super::model::{JvmClass, JvmMethod, TypeParam};
use std::sync::Arc;

/// The longest chain of bounds followed to an erasure, so that a cycle ends.
const MAX_BOUNDS: usize = 16;

/// A method with the class that declares it.
#[derive(Clone, Copy)]
pub(super) struct Declared<'a> {
    pub class: &'a JvmClass,
    pub method: &'a JvmMethod,
}

/// The types of a method.
#[derive(PartialEq, Eq)]
struct Types {
    /// The bounds of each type parameter; `Object` for none.
    bounds: Vec<Vec<JType>>,
    parameters: Vec<JType>,
    returns: JType,
}

impl Types {
    fn of(method: &JvmMethod) -> Self {
        let bounds = method.type_params.iter().map(|p| match p.bounds.as_slice() {
            [] => vec![JType::object()],
            written => written.to_vec(),
        });
        Self { bounds: bounds.collect(), parameters: method.params.clone(), returns: method.returns.clone() }
    }

    fn all(&self) -> impl Iterator<Item = &JType> {
        self.bounds.iter().flatten().chain(&self.parameters).chain([&self.returns])
    }

    fn substituted(&self, bindings: &Bindings) -> Self {
        let each = |types: &[JType]| types.iter().map(|ty| ty.substitute(bindings)).collect();
        Self {
            bounds: self.bounds.iter().map(|b| each(b)).collect(),
            parameters: each(&self.parameters),
            returns: self.returns.substitute(bindings),
        }
    }
}

/// The names of the type parameters of a method by position, since two methods may differ in them.
fn positions(method: &JvmMethod) -> impl Iterator<Item = (String, JType)> + '_ {
    method.type_params.iter().enumerate().map(|(at, p)| (p.name.clone(), JType::Var(format!("#{at}"))))
}

impl Classes {
    /// Whether `mine` has the signature of `theirs`, whose class parameters `bound` stand for.
    pub(super) fn same_signature(&self, mine: Declared<'_>, theirs: Declared<'_>, bound: &Bindings) -> bool {
        mine.method.is_varargs() == theirs.method.is_varargs()
            && mine.method.type_params.len() == theirs.method.type_params.len()
            && !self.lost_varargs(theirs)
            && !self.lost_arguments(mine)
            && !self.lost_arguments(theirs)
            && self.erasure(mine).is_some_and(|own| Some(own) == self.erasure(theirs))
            && {
                let own: Bindings = positions(mine.method).collect();
                let mut inherited = bound.clone();
                inherited.extend(positions(theirs.method));
                Types::of(mine.method).substituted(&own) == Types::of(theirs.method).substituted(&inherited)
            }
    }

    /// Whether it is unknown if a parameter of an inherited method is a `vararg`: the Kotlin model
    /// drops the flag and keeps the element type. Only it leaves a method the project declares
    /// with parameters and no names for them, since a Java source fills them in.
    fn lost_varargs(&self, inherited: Declared<'_>) -> bool {
        let method = inherited.method;
        !method.params.is_empty() && method.param_names.is_empty() && self.declares(&inherited.class.name)
    }

    /// Whether a type of a method that a source declares, the override or an inherited one of the
    /// project, names a generic class with no arguments: the source typer drops the arguments it
    /// cannot resolve, so what was written is not known.
    fn lost_arguments(&self, declared: Declared<'_>) -> bool {
        self.declares(&declared.class.name) && Types::of(declared.method).all().any(|ty| self.raw(ty))
    }

    fn raw(&self, ty: &JType) -> bool {
        match ty {
            JType::Class { name, args } if args.is_empty() => {
                self.find(name).is_some_and(|class| !class.type_params.is_empty())
            }
            JType::Class { args, .. } => args.iter().any(|arg| self.raw(arg)),
            JType::Array(component) => self.raw(component),
            JType::Wildcard { bound: Some(bound), .. } => self.raw(bound),
            JType::Primitive(_) | JType::Var(_) | JType::Wildcard { bound: None, .. } => false,
        }
    }

    /// The erasure of each type of a method, by the bounds of its own declaration and of the
    /// classes around it.
    fn erasure(&self, declared: Declared<'_>) -> Option<Types> {
        let mut levels = vec![declared.method.type_params.clone(), declared.class.type_params.clone()];
        levels.extend(self.outer_classes(&declared.class.name).iter().map(|c| c.type_params.clone()));
        let erase = |ty: &JType| erased(ty, &levels, 0);
        let types = Types::of(declared.method);
        Some(Types {
            bounds: types.bounds.iter().map(|b| b.first().and_then(erase).map(|t| vec![t])).collect::<Option<_>>()?,
            parameters: types.parameters.iter().map(erase).collect::<Option<_>>()?,
            returns: erase(&types.returns)?,
        })
    }

    /// The classes around the class of this binary name, innermost first.
    fn outer_classes(&self, name: &str) -> Vec<Arc<JvmClass>> {
        let names = std::iter::successors(name.rsplit_once('$'), |(outer, _)| outer.rsplit_once('$'));
        names.filter_map(|(outer, _)| self.find(outer)).collect()
    }
}

/// The erasure of `ty` where `levels` declare its variables, innermost first.
fn erased(ty: &JType, levels: &[Vec<TypeParam>], depth: usize) -> Option<JType> {
    match ty {
        JType::Primitive(_) => Some(ty.clone()),
        JType::Class { name, .. } => Some(JType::class(name)),
        JType::Array(component) => erased(component, levels, depth).map(|c| JType::Array(Box::new(c))),
        JType::Var(name) => {
            let level = levels.iter().position(|l| l.iter().any(|p| &p.name == name))?;
            let parameter = levels[level].iter().find(|p| &p.name == name)?;
            match parameter.bounds.first() {
                Some(bound) if depth < MAX_BOUNDS => erased(bound, &levels[level..], depth + 1),
                Some(_) => None,
                None => Some(JType::object()),
            }
        }
        JType::Wildcard { .. } => None,
    }
}
