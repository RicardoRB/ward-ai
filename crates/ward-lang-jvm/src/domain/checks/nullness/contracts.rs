//! The rules about `@RequiresNonNull` and `@EnsuresNonNull` contracts of one file.
use super::flow::{self, Call, call};
use super::init::Setter;
use super::model::{Method, Type};
use super::syntax::{self, Notes};
use super::values::shadowed;
use super::{Unit, hit};
use super::super::scope::library_type;
use crate::domain::checks::support::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

pub(super) const REQUIRES: &str = "RequiresNonNull";
pub(super) const ENSURES: &str = "EnsuresNonNull";
const ENSURES_IF: &str = "EnsuresNonNullIf";
/// The children of an `if` statement: the word, the condition in parentheses and the branches.
const CONDITION: usize = 2;
const THEN: usize = 4;

/// The field names that the annotations named `name` list.
pub(super) fn values(notes: &Notes<'_>, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for note in notes.nodes.iter().filter(|n| syntax::simple_name(n) == name) {
        for value in strings(note) {
            if !out.contains(&value) {
                out.push(value);
            }
        }
    }
    out
}

/// Whether the answer of the call is asked: it is part of a condition of an `if`, a `while`, a
/// `?:`, an `&&` or an `||`.
fn tested(method: &Method<'_>, found: &flow::Call<'_>) -> bool {
    let within = |condition: &SyntaxNode| {
        condition.span.start_offset() <= found.node.span.start_offset()
            && found.node.span.end_offset() <= condition.span.end_offset()
    };
    let of_statement = syntax::scan(method.body, &["statement"]).into_iter().any(|statement| {
        let parts = &statement.children;
        let asks = parts.first().is_some_and(|c| matches!(leaf_text(c), "if" | "while"));
        asks && parts.iter().filter(|c| c.kind != "statement").any(within)
    });
    of_statement
        || syntax::expressions(method.body).into_iter().any(|expression| {
            match syntax::operator(expression).as_str() {
                "&&" | "||" => within(expression),
                "?" => expression.children.first().is_some_and(within),
                _ => false,
            }
        })
}

/// The fields that the contracts make non-null in `method`: those it requires of its caller, and
/// those that a method of `ty` it calls ensures, always or when it returns true.
pub(super) fn held_by_contract(ty: &Type<'_>, method: &Method<'_>) -> BTreeSet<String> {
    let mut held: BTreeSet<String> = values(&method.notes, REQUIRES).into_iter().collect();
    let calls = syntax::expressions(method.body).into_iter().filter_map(call);
    for found in calls.filter(|found| found.receiver.is_empty() || found.receiver == "this") {
        let callees = ty
            .methods
            .iter()
            .filter(|callee| callee.name == found.name && callee.params.len() == found.args.len());
        for callee in callees {
            held.extend(values(&callee.notes, ENSURES));
            if tested(method, &found) {
                held.extend(values(&callee.notes, ENSURES_IF));
            }
        }
    }
    held
}

pub(super) fn strings(annotation: &SyntaxNode) -> Vec<String> {
    leaves(annotation)
        .into_iter()
        .map(leaf_text)
        .filter(|written| written.len() > 1 && written.starts_with('"') && written.ends_with('"'))
        .map(|written| {
            let value = &written[1..written.len() - 1];
            value.strip_prefix("this.").unwrap_or(value).to_owned()
        })
        .collect()
}

fn field_names(ty: &Type<'_>, nullable_only: bool) -> BTreeSet<String> {
    ty.fields
        .iter()
        .filter(|field| !nullable_only || field.notes.nullable())
        .map(|field| field.name.clone())
        .collect()
}

/// A contract that names something that is not a field of the type.
pub(super) fn annotation_value_invalid(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in unit.types.iter().filter(|ty| ty.supertypes.is_empty()) {
        let fields = field_names(ty, false);
        for note in ty.methods.iter().flat_map(|method| method.notes.nodes.iter()) {
            let name = syntax::simple_name(note);
            if name == REQUIRES || name == ENSURES {
                hits.extend(
                    strings(note)
                        .into_iter()
                        .filter(|value| !value.contains('.') && !fields.contains(value))
                        .map(|value| hit(note, value)),
                );
            }
        }
    }
    hits
}

/// A method that ensures a field is non-null and can complete without establishing it.
pub(super) fn postcondition_not_satisfied(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        for method in ty.methods.iter().filter(|method| method.body.is_some()) {
            hits.extend(
                values(&method.notes, ENSURES)
                    .into_iter()
                    .filter(|field| !field.contains('.'))
                    .filter(|field| !establishes(unit, ty, method, field))
                    .map(|field| hit(method.node, field)),
            );
        }
    }
    hits
}

/// Whether the method sets the field, itself or through a method that it calls, never completes,
/// or rules out a null field on the way to its first `return`.
fn establishes(unit: &Unit<'_>, ty: &Type<'_>, method: &Method<'_>, field: &str) -> bool {
    let setter = Setter {
        types: &unit.types,
        name: field,
    };
    syntax::always_throws(method.body)
        || setter.sets(ty, method.body, &shadowed(method))
        || method.body.is_some_and(|body| {
            body.children
                .iter()
                .take_while(|holder| !syntax::returns(holder))
                .filter_map(|holder| syntax::first(holder, "statement"))
                .any(|statement| rules_out_null(unit.root, ty, statement, field))
        })
}

/// Whether execution continues after the statement only when the field is not null.
fn rules_out_null(root: &SyntaxNode, ty: &Type<'_>, statement: &SyntaxNode, field: &str) -> bool {
    let parts = &statement.children;
    if syntax::starts(statement, "if") {
        return parts.len() > THEN
            && compares_to_null(&parts[CONDITION], field, "==")
            && exits(&parts[THEN], "throw");
    }
    syntax::first(statement, "expression")
        .and_then(call)
        .is_some_and(|found| {
            let required = found.name == "requireNonNull"
                && of_objects(root, &found.receiver)
                && found.args.first().is_some_and(|arg| syntax::name(arg) == field);
            required || ensured_by(ty, &found, field)
        })
}

/// Whether the call with this receiver is `java.util.Objects.requireNonNull`: a method of the
/// same name of another type may let null pass.
fn of_objects(root: &SyntaxNode, receiver: &str) -> bool {
    match receiver {
        "java.util.Objects" => true,
        "Objects" => library_type(root, "Objects", "java.util.Objects"),
        "" => visits(root, &|k| k == "importDeclaration").iter().any(|v| {
            matches!(
                text(v.node).as_str(),
                "importstaticjava.util.Objects.requireNonNull;" | "importstaticjava.util.Objects.*;"
            )
        }),
        _ => false,
    }
}

fn compares_to_null(condition: &SyntaxNode, field: &str, operator: &str) -> bool {
    syntax::operator(condition) == operator
        && syntax::is_null(&condition.children[2])
        && syntax::name(&condition.children[0]) == field
}

/// Whether the statement, or the block it is, ends by leaving with one of `words`.
fn exits(statement: &SyntaxNode, words: &str) -> bool {
    let last = syntax::first(statement, "block").map_or(Some(statement), |block| {
        block
            .children
            .iter()
            .rev()
            .find_map(|holder| syntax::first(holder, "statement"))
    });
    last.is_some_and(|last| words.split(' ').any(|word| syntax::starts(last, word)))
}

/// Whether the call is of a method of `ty` and every such method ensures the field.
fn ensured_by(ty: &Type<'_>, found: &Call<'_>, field: &str) -> bool {
    let callees = callees(ty, found);
    !callees.is_empty()
        && callees
            .iter()
            .all(|callee| values(&callee.notes, ENSURES).iter().any(|name| name == field))
}

fn callees<'t, 'a>(ty: &'t Type<'a>, found: &Call<'_>) -> Vec<&'t Method<'a>> {
    if !(found.receiver.is_empty() || found.receiver == "this") {
        return Vec::new();
    }
    ty.methods
        .iter()
        .filter(|callee| callee.name == found.name && callee.params.len() == found.args.len())
        .collect()
}

/// A call of a method that requires a nullable field to be non-null, with no check of it.
pub(super) fn precondition_not_satisfied(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        for caller in ty.methods.iter().filter(|method| method.body.is_some()) {
            check_calls(unit.root, ty, caller, &mut hits);
        }
    }
    hits
}

fn check_calls(unit_root: &SyntaxNode, ty: &Type<'_>, caller: &Method<'_>, hits: &mut Vec<Hit>) {
    let guarded = flow::guarded(caller);
    let nullable = field_names(ty, true);
    let held = values(&caller.notes, REQUIRES);
    let Some(body) = caller.body else {
        return;
    };
    for visit in visits(body, &|kind| kind == "expression") {
        let Some(found) = call(visit.node) else {
            continue;
        };
        let chain = visit.chain();
        for callee in callees(ty, &found) {
            hits.extend(
                values(&callee.notes, REQUIRES)
                    .into_iter()
                    .filter(|field| nullable.contains(field) && !guarded.contains(field))
                    .filter(|field| !held.contains(field))
                    .filter(|field| !established_before(unit_root, ty, &chain, field))
                    .map(|field| hit(visit.node, field)),
            );
        }
    }
}

/// Whether, on every way to the last node of `chain`, a call has ensured the field: a statement
/// before it that calls a method with `@EnsuresNonNull`, or a condition that calls one with
/// `@EnsuresNonNullIf`.
fn established_before(root: &SyntaxNode, ty: &Type<'_>, chain: &[&SyntaxNode], field: &str) -> bool {
    chain.windows(2).any(|pair| {
        let (outer, inner) = (pair[0], pair[1]);
        let index = outer
            .children
            .iter()
            .position(|child| std::ptr::eq(child, inner));
        match index {
            Some(index) if outer.kind == "block" => outer.children[..index]
                .iter()
                .filter_map(|holder| syntax::first(holder, "statement"))
                .any(|statement| {
                    rules_out_null(root, ty, statement, field) || leaves_unless(ty, statement, field)
                }),
            Some(index) if syntax::starts(outer, "if") && index >= THEN => {
                tests(ty, &outer.children[CONDITION], field, index == THEN)
            }
            _ => false,
        }
    })
}

/// `if (!has()) return;`, after which `has()` was true.
fn leaves_unless(ty: &Type<'_>, statement: &SyntaxNode, field: &str) -> bool {
    let parts = &statement.children;
    syntax::starts(statement, "if")
        && parts.len() > THEN
        && tests(ty, &parts[CONDITION], field, false)
        && exits(&parts[THEN], "return throw continue break")
}

/// Whether the condition being `outcome` means that the field is not null.
fn tests(ty: &Type<'_>, condition: &SyntaxNode, field: &str, outcome: bool) -> bool {
    let parts = &condition.children;
    match parts.as_slice() {
        [primary] if primary.kind == "primary" => syntax::first(primary, "expression")
            .is_some_and(|inner| tests(ty, inner, field, outcome)),
        [not, inner] if text(not) == "!" => tests(ty, inner, field, !outcome),
        [left, operator, right] if text(operator) == if outcome { "&&" } else { "||" } => {
            tests(ty, left, field, outcome) || tests(ty, right, field, outcome)
        }
        _ => call(condition).is_some_and(|found| {
            let callees = callees(ty, &found);
            !callees.is_empty()
                && callees
                    .iter()
                    .all(|callee| ensures_when(callee, field) == Some(outcome))
        }),
    }
}

/// The result with which `@EnsuresNonNullIf` of the method ensures the field.
fn ensures_when(method: &Method<'_>, field: &str) -> Option<bool> {
    let note = method
        .notes
        .nodes
        .iter()
        .find(|note| syntax::simple_name(note) == ENSURES_IF)?;
    strings(note)
        .iter()
        .any(|name| name == field)
        .then(|| !text(note).contains("result=false"))
}
