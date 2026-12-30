//! Whether a value is a decorator, by its type: one of the decorator types of the library, an
//! intersection with one, or a function with the parameters of a decorator. A call that gives one
//! is a decorator factory also where it does not stand behind an `@`.

use super::Typer;
use crate::domain::types::instantiate::apply;
use crate::domain::types::members::{is_nullish, substitution};
use crate::domain::types::model::{DeclKind, Param, Sig, TsType};
use crate::domain::types::refs::sym_of_type;
use crate::domain::types::tree::parts;
use ward_analysis_api::domain::ir::SyntaxNode;

const DECORATOR_TYPES: [&str; 4] = ["ClassDecorator", "MethodDecorator", "PropertyDecorator", "ParameterDecorator"];
/// How deep aliases and intersections are read.
const MAX_DEPTH: usize = 6;

impl<'t> Typer<'t> {
    /// Whether `node` is a call that gives a decorator.
    pub fn gives_decorator(&self, node: &'t SyntaxNode) -> bool {
        let found = parts(node);
        found.len() == 2 && found[1].kind == "arguments" && is_decorator(&self.type_of(node), 0)
    }
}

fn is_decorator(ty: &TsType, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    match ty {
        TsType::Named(name, args, _) => {
            DECORATOR_TYPES.contains(&name.as_str()) || sym_of_type(ty).is_some_and(|sym| {
                sym.of(DeclKind::Alias).first().is_some_and(|alias| {
                    let subst = substitution(&alias.decl.header.type_params, args);
                    is_decorator(&apply(&alias.decl.ty, &subst, Some(&alias.scope)), depth + 1)
                })
            })
        }
        TsType::Inter(intersected) => intersected.iter().any(|part| is_decorator(part, depth + 1)),
        TsType::Union(members) => {
            let mut present = members.iter().filter(|member| !is_nullish(member)).peekable();
            present.peek().is_some() && present.all(|member| is_decorator(member, depth + 1))
        }
        TsType::Fn(sig) => takes_decorated(sig),
        _ => false,
    }
}

/// Whether `sig` has the parameters of a decorator: the class alone, or the object, the key of a
/// member and at most its descriptor or index.
fn takes_decorated(sig: &Sig) -> bool {
    let target = |param: &Param, objects: &[&str]| {
        mentions(&param.ty, objects) || (param.name == "target" && param.ty.name().is_some_and(|name| sig.type_params.iter().any(|own| own == name)))
    };
    match sig.params.as_slice() {
        [class] => target(class, &["Function"]),
        [object, key] | [object, key, _] => target(object, &["Function", "Object", "object"]) && mentions(&key.ty, &["symbol"]),
        _ => false,
    }
}

/// Whether `ty`, or a member of the union it is, has one of `names`.
fn mentions(ty: &TsType, names: &[&str]) -> bool {
    match ty {
        TsType::Union(members) => members.iter().any(|member| mentions(member, names)),
        _ => ty.name().is_some_and(|name| names.contains(&name)),
    }
}
