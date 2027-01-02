//! The rules about a call: what it passes, what it dereferences, and what it casts.
use super::flow::{Call, Known, arguments, call};
use super::library;
use super::model::{Method, Type};
use super::private_guards;
use super::syntax::{self, BINARY, first, scan};
use super::{Unit, hit, methods, written};
use crate::domain::checks::finder_checks::Hit;
use crate::domain::types::NULLABLE_BOUND;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::CallTarget;
use ward_analysis_engine::domain::check::{text, visits};

const MARKED: &str = "org.jspecify.annotations.NullMarked";
const UNMARKED: &str = "org.jspecify.annotations.NullUnmarked";
pub(super) const PRIMITIVES: [&str; 8] = [
    "boolean", "byte", "char", "short", "int", "long", "float", "double",
];
/// The children of `a[i]`: the array, `[`, the index and `]`.
const INDEXED: usize = 4;

/// The method or constructor a call resolves to in this file, and the type that holds it.
pub(super) struct Callee<'a> {
    pub owner: &'a Type<'a>,
    pub method: &'a Method<'a>,
}

/// The method of this file that `expression` runs, when exactly one fits.
pub(super) fn resolve<'a>(
    unit: &'a Unit<'a>,
    ty: &'a Type<'a>,
    expression: &SyntaxNode,
) -> Option<Callee<'a>> {
    if let Some(found) = call(expression)
        && (found.receiver.is_empty() || found.receiver == "this")
    {
        return unique(ty, &found.name, found.args.len(), false);
    }
    let parts = &expression.children;
    if parts.len() == 2 && text(&parts[0]) == "new" {
        let name = created(&parts[1]);
        let owner = unit.types.iter().find(|candidate| candidate.name == name)?;
        return unique(owner, &name, arguments(expression).len(), true);
    }
    None
}

fn created(creator: &SyntaxNode) -> String {
    first(creator, "createdName").map_or_else(String::new, syntax::base_name)
}

fn unique<'a>(
    owner: &'a Type<'a>,
    name: &str,
    arity: usize,
    constructor: bool,
) -> Option<Callee<'a>> {
    let mut found = owner.methods.iter().filter(|method| {
        method.constructor == constructor
            && (constructor || method.name == name)
            && method.params.len() == arity
    });
    let method = found.next()?;
    found.next().is_none().then_some(Callee { owner, method })
}

/// A null, or a nullable name, passed for a parameter that must not be null.
pub(super) fn pass_nullable(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        let known = Known::of(ty, method, unit.facts);
        for expression in syntax::expressions(method.body) {
            let args = arguments(expression);
            let target = unit.facts.call_target(&expression.span);
            if let Some(callee) = resolve(unit, ty, expression) {
                passes(&callee, target, &args, &known, hits);
            } else if let Some(target) = target {
                passes_foreign(target, &args, &known, hits);
            }
        }
    })
}

fn passes(callee: &Callee<'_>, target: Option<&CallTarget>, args: &[&SyntaxNode], known: &Known, hits: &mut Vec<Hit>) {
    if target.is_some_and(may_reach_another) {
        return;
    }
    let notes = &callee.method.notes;
    let marked = !notes.has("NullUnmarked") && (callee.owner.marked || notes.has("NullMarked"));
    for (index, arg) in args.iter().enumerate() {
        let param = &callee.method.params[index];
        let required = super::flow::non_null(&param.notes, marked, param.primitive);
        if !param.varargs && required && known.nullish(arg) && !target.is_some_and(|target| bounded(target, index)) {
            hits.push(hit(arg, written(arg)));
        }
    }
}

/// Whether the call may reach a method other than the one typed, such as an inherited overload
/// with a type of an absent library: the typer then gives a target that says nothing of its
/// parameters, so a method of the same file must not be read in its place either.
fn may_reach_another(target: &CallTarget) -> bool {
    target.parameter_annotations.is_empty() && !target.parameters.is_empty()
}

/// Reports a null passed for a parameter of a callee declared in another file, when that callee's
/// type is `@NullMarked` and the parameter is not `@Nullable`.
fn passes_foreign(
    target: &CallTarget,
    args: &[&SyntaxNode],
    known: &Known,
    hits: &mut Vec<Hit>,
) {
    if !marks_every_argument(target, args.len()) {
        return;
    }
    for (index, arg) in args.iter().enumerate() {
        if non_null_reference(target, index) && known.nullish(arg) {
            hits.push(hit(arg, written(arg)));
        }
    }
}

/// Whether the parameter's type is a type variable whose bound admits null.
fn bounded(target: &CallTarget, index: usize) -> bool {
    target.parameter_annotations.get(index).is_some_and(|notes| notes.iter().any(|note| note == NULLABLE_BOUND))
}

/// A marker on the method decides over one on its class.
fn null_marked(target: &CallTarget) -> bool {
    let has = |notes: &[String], marker: &str| notes.iter().any(|note| note == marker);
    if has(&target.annotations, UNMARKED) {
        return false;
    }
    has(&target.annotations, MARKED) || has(&target.declaring_annotations, MARKED) && !has(&target.declaring_annotations, UNMARKED)
}

fn marks_every_argument(target: &CallTarget, arguments: usize) -> bool {
    null_marked(target)
        && !target.is_varargs
        && target.parameters.len() == arguments
        && target.parameter_annotations.len() == arguments
}

fn non_null_reference(target: &CallTarget, index: usize) -> bool {
    let nullable = target.parameter_annotations[index]
        .iter()
        // A name that a star import of an absent library gives stays without its package.
        .any(|note| note.rsplit('.').next().is_some_and(|name| syntax::NULLABLE.contains(&name)));
    !nullable && !PRIMITIVES.contains(&target.parameters[index].name.as_str())
}

/// A member access on a name or a call that may be null, which the method never checks.
pub(super) fn dereference_nullable(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        let known = Known::of(ty, method, unit.facts);
        let before = hits.len();
        for expression in syntax::expressions(method.body) {
            let parts = &expression.children;
            if parts.len() == BINARY
                && text(&parts[1]) == "."
                && parts[0].kind == "expression"
                && (known.nullable(&parts[0]) || library::nullable(&parts[0], ty, method))
            {
                hits.push(hit(&parts[0], written(&parts[0])));
            }
        }
        private_guards::drop_checked(ty, method, hits, before);
    })
}

/// A null stored in an array whose elements must not be null.
pub(super) fn nullable_to_array(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        if !ty.marked {
            return;
        }
        let arrays = arrays(ty, method);
        for expression in syntax::expressions(method.body) {
            if syntax::operator(expression) != "=" {
                continue;
            }
            let value = &expression.children[2];
            let target = &expression.children[0].children;
            if syntax::is_null(value)
                && target.len() == INDEXED
                && text(&target[1]) == "["
                && arrays.get(&text(&target[0])).copied().unwrap_or(false)
            {
                hits.push(hit(value, text(&target[0])));
            }
        }
    })
}

/// Maps each array or other variable name to whether it is an array of non-null elements.
fn arrays(ty: &Type<'_>, method: &Method<'_>) -> BTreeMap<String, bool> {
    let mut arrays = BTreeMap::new();
    for field in &ty.fields {
        arrays.insert(field.name.clone(), field.array() && !field.notes.nullable());
    }
    for param in &method.params {
        let declared = first(param.node, "typeType");
        let array = declared.is_some_and(syntax::is_array) && !param.notes.nullable();
        arrays.insert(param.name.clone(), array);
    }
    for local in scan(method.body, &["localVariableDeclaration"]) {
        let declared = first(local, "typeType");
        let array = declared.is_some_and(syntax::is_array);
        let nullable = syntax::notes_in(local).nullable()
            || declared.is_some_and(|node| syntax::notes_in(node).nullable());
        for visit in visits(local, &|kind| kind == "variableDeclaratorId") {
            arrays.insert(text(visit.node), array && !nullable);
        }
    }
    arrays
}

/// A call of `castToNonNull` on a value that is plainly not null.
pub(super) fn cast_to_nonnull(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|_, method, hits| {
        for expression in syntax::expressions(method.body) {
            let Some(Call { name, args, .. }) = call(expression) else {
                continue;
            };
            if name == "castToNonNull"
                && let Some(arg) = args.first()
                && plainly_non_null(arg)
            {
                hits.push(hit(arg, written(arg)));
            }
        }
    })
}

fn plainly_non_null(argument: &SyntaxNode) -> bool {
    let written = text(argument);
    written.starts_with('"') || written == "this" || written.starts_with("new")
}
