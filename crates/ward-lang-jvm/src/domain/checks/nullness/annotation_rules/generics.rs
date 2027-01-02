//! The rules about the nullness of type arguments, such as `List<@Nullable String>`.
use super::calls::resolve;
use super::flow::{arguments, returned};
use super::generic_args::{self as args, Argument, Env, declared_of};
use super::model::Method;
use super::override_pairs::pairs;
use super::syntax::{self, first, scan};
use super::values::initializers;
use super::{Unit, hit, methods, written};
use crate::domain::checks::finder_checks::Hit;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

const LOCAL: &str = "localVariableDeclaration";
const FACTORIES: [&str; 3] = ["List", "Set", "Arrays"];
const FACTORY_METHODS: [&str; 2] = ["of", "asList"];

fn widen(value: &SyntaxNode, declared: &[Argument], env: &Env, hits: &mut Vec<Hit>) {
    if let Some(actual) = args::of_value(value, env)
        && args::widens(declared, &actual)
    {
        hits.push(hit(value, written(value)));
    }
}

/// A value with nullable type arguments stored where the declared type has none.
pub(super) fn assign_generic(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        if !ty.marked {
            return;
        }
        let env = args::env(ty, method);
        for local in scan(method.body, &[LOCAL]) {
            if let Some(flags) = declared_of(local) {
                for value in initializers(local) {
                    widen(value, &flags, &env, hits);
                }
            }
        }
        for expression in syntax::expressions(method.body) {
            if syntax::operator(expression) == "="
                && let Some(flags) = env.get(&syntax::name(&expression.children[0]))
            {
                widen(&expression.children[2], flags, &env, hits);
            }
        }
    })
}

/// A value with nullable type arguments passed for a parameter whose type has none.
pub(super) fn pass_generic(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        let env = args::env(ty, method);
        for expression in syntax::expressions(method.body) {
            let Some(callee) = resolve(unit, ty, expression) else {
                continue;
            };
            if !callee.owner.marked {
                continue;
            }
            for (index, arg) in arguments(expression).iter().enumerate() {
                if let Some(declared) = declared_of(callee.method.params[index].node) {
                    widen(arg, &declared, &env, hits);
                }
            }
        }
    })
}

/// The type arguments of the return type of a method.
fn return_args(method: &Method<'_>) -> Option<Vec<Argument>> {
    first(method.node, "typeTypeOrVoid").and_then(declared_of)
}

/// A returned value with nullable type arguments where the return type has none.
pub(super) fn return_generic(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        if !ty.marked {
            return;
        }
        let env = args::env(ty, method);
        if let Some(flags) = return_args(method) {
            for value in returned(method.body) {
                widen(value, &flags, &env, hits);
            }
        }
    })
}

/// An override whose return type has nullable arguments where the overridden one has none.
pub(super) fn override_return(unit: &Unit<'_>) -> Vec<Hit> {
    pairs(unit)
        .iter()
        .filter(|pair| pair.super_type.marked)
        .filter(|pair| {
            matches!(
                (return_args(pair.method), return_args(pair.overridden)),
                (Some(own), Some(inherited)) if args::widens(&inherited, &own)
            )
        })
        .map(|pair| hit(pair.method.node, pair.method.name.clone()))
        .collect()
}

/// An override whose parameter type has non-null arguments where the overridden one allows null.
pub(super) fn override_param(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for pair in pairs(unit).iter().filter(|pair| pair.ty.marked) {
        for (own, inherited) in pair.method.params.iter().zip(&pair.overridden.params) {
            if let (Some(mine), Some(theirs)) =
                (declared_of(own.node), declared_of(inherited.node))
                    && args::widens(&mine, &theirs)
            {
                hits.push(hit(own.node, own.name.clone()));
            }
        }
    }
    hits
}

/// A nullable argument for a type parameter of a class of this file that does not allow null.
pub(super) fn type_parameter(unit: &Unit<'_>) -> Vec<Hit> {
    let allowed: BTreeMap<&str, Vec<bool>> = unit
        .types
        .iter()
        .map(|ty| (ty.name.as_str(), allowed_by(ty.node)))
        .collect();
    let mut hits = Vec::new();
    for visit in visits(unit.root, &|kind| kind == "typeType" || kind == "createdName") {
        let name = syntax::base_name(visit.node);
        let (Some(declared), Some(actual)) = (allowed.get(name.as_str()), args::of(visit.node))
        else {
            continue;
        };
        for (allows, given) in declared.iter().zip(&actual) {
            if *given == Argument::Nullable && !*allows {
                hits.push(hit(visit.node, name.clone()));
            }
        }
    }
    hits
}

/// Per type parameter of `ty`, whether its bound is annotated nullable.
fn allowed_by(ty: &SyntaxNode) -> Vec<bool> {
    first(ty, "typeParameters").map_or_else(Vec::new, |parameters| {
        visits(parameters, &|kind| kind == "typeParameter")
            .iter()
            .map(|parameter| {
                visits(parameter.node, &|kind| kind == "annotation")
                    .iter()
                    .any(|note| syntax::simple_name(note.node) == "Nullable")
            })
            .collect()
    })
}

/// A collection factory called with a null element where the declared type has non-null ones.
pub(super) fn inference_failure(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        if !ty.marked {
            return;
        }
        for local in scan(method.body, &[LOCAL]) {
            let strict = declared_of(local).is_some_and(|flags| flags.contains(&Argument::NonNull));
            if strict {
                hits.extend(
                    initializers(local)
                        .into_iter()
                        .filter(|value| null_element(value))
                        .map(|value| hit(value, written(value))),
                );
            }
        }
    })
}

fn null_element(value: &SyntaxNode) -> bool {
    super::flow::call(value).is_some_and(|call| {
        FACTORIES.contains(&call.receiver.as_str())
            && FACTORY_METHODS.contains(&call.name.as_str())
            && call.args.iter().any(|arg| syntax::is_null(arg))
    })
}
