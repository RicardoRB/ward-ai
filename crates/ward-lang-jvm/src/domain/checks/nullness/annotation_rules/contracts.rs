//! The rules about `@RequiresNonNull` and `@EnsuresNonNull` contracts of one file.
use super::flow::{self, Call, call};
use super::init::Setter;
use super::model::{Method, Type};
use super::syntax::{self, Notes};
use super::values::shadowed;
use super::{Unit, hit};
use crate::domain::checks::scope::library_type;
use crate::domain::checks::finder_checks::Hit;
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

/// The fields that the contract of `method` requires of its caller: non-null all through it.
pub(super) fn required_of_caller(method: &Method<'_>) -> BTreeSet<String> {
    values(&method.notes, REQUIRES).into_iter().collect()
}

/// Whether, on every way through `body` to `used`, a method of `ty` has ensured the field: by a
/// call before the use, or by a condition whose outcome on this way says so.
pub(super) fn ensured_at(ty: &Type<'_>, body: &SyntaxNode, used: &SyntaxNode, field: &str) -> bool {
    let chain = path(body, used);
    chain.windows(2).any(|pair| {
        let (outer, inner) = (pair[0], pair[1]);
        let Some(index) = outer.children.iter().position(|child| std::ptr::eq(child, inner)) else {
            return false;
        };
        let parts = &outer.children;
        if syntax::starts(outer, "if") {
            return index >= THEN && (evaluates(ty, &parts[CONDITION], field) || tests(ty, &parts[CONDITION], field, index == THEN));
        }
        if syntax::starts(outer, "while") {
            return index >= THEN && tests(ty, &parts[CONDITION], field, true);
        }
        match connective(outer).as_str() {
            "&&" if index == 2 => return evaluates(ty, &parts[0], field) || tests(ty, &parts[0], field, true),
            "||" if index == 2 => return evaluates(ty, &parts[0], field) || tests(ty, &parts[0], field, false),
            "?" if index > 0 => return evaluates(ty, &parts[0], field) || tests(ty, &parts[0], field, index == 2),
            _ => {}
        }
        // What ran before this part: an earlier statement, or an earlier operand or argument.
        parts[..index].iter().any(|earlier| match earlier.kind.as_str() {
            "blockStatement" => completes_ensured(ty, earlier, field),
            "expression" | "expressionList" => evaluates(ty, earlier, field),
            _ => false,
        })
    })
}

/// The operator of a binary expression, or `?` for a ternary one.
fn connective(expression: &SyntaxNode) -> String {
    match expression.children.as_slice() {
        [_, question, _, _, _] if text(question) == "?" => "?".to_owned(),
        _ => syntax::operator(expression),
    }
}

/// The nodes from `from` down to `to`, both included; empty when `to` is not below `from`.
fn path<'a>(from: &'a SyntaxNode, to: &SyntaxNode) -> Vec<&'a SyntaxNode> {
    if std::ptr::eq(from, to) {
        return vec![from];
    }
    for child in &from.children {
        let mut below = path(child, to);
        if !below.is_empty() {
            below.insert(0, from);
            return below;
        }
    }
    Vec::new()
}

/// Whether evaluating the expression always calls a method that ensures the field.
fn evaluates(ty: &Type<'_>, node: &SyntaxNode, field: &str) -> bool {
    if matches!(node.kind.as_str(), "lambdaExpression" | "classBody" | "switchExpression") {
        return false;
    }
    if call(node).is_some_and(|found| ensured_by(ty, &found, field)) {
        return true;
    }
    let conditional = matches!(connective(node).as_str(), "&&" | "||" | "?");
    let parts = if conditional { &node.children[..1] } else { &node.children[..] };
    parts.iter().any(|part| evaluates(ty, part, field))
}

/// Whether the field is ensured wherever execution continues after the node.
fn completes_ensured(ty: &Type<'_>, node: &SyntaxNode, field: &str) -> bool {
    let parts = &node.children;
    let inside = |part: &SyntaxNode| completes_ensured(ty, part, field);
    match node.kind.as_str() {
        "expression" | "expressionList" => evaluates(ty, node, field),
        "blockStatement" | "block" | "localVariableDeclaration" | "variableDeclarators"
        | "variableDeclarator" | "variableInitializer" => parts.iter().any(inside),
        "statement" if syntax::starts(node, "if") && parts.len() > THEN => {
            let condition = &parts[CONDITION];
            let way = |branch: Option<&SyntaxNode>, outcome: bool| {
                tests(ty, condition, field, outcome)
                    || branch.is_some_and(|branch| inside(branch) || exits(branch, "return throw continue break"))
            };
            evaluates(ty, condition, field) || way(parts.get(THEN), true) && way(parts.get(THEN + 2), false)
        }
        // Past a `try`, its body ran through unless a `catch` took over and let execution go on.
        "statement" if syntax::starts(node, "try") => {
            let finished = parts.iter().any(|part| part.kind == "finallyBlock" && part.children.iter().any(inside));
            let handled = parts.iter().filter(|part| part.kind == "catchClause").all(|clause| {
                clause.children.iter().any(|part| part.kind == "block" && leaves_method(part))
            });
            finished || handled && parts.iter().any(|part| part.kind == "block" && inside(part))
        }
        "statement" if syntax::starts(node, "synchronized") => parts.iter().any(|part| part.kind == "block" && inside(part)),
        "statement" => parts.iter().any(|part| part.kind == "block" && inside(part)) && parts.len() == 1
            || parts.first().is_some_and(|part| part.kind == "expression" && inside(part))
            || syntax::starts(node, "return") && parts.iter().any(inside),
        _ => false,
    }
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
    // An assignment in the method itself counts wherever it is; a helper must be run on every way.
    let setter = Setter {
        types: &unit.types,
        name: field,
        every_path: true,
    };
    syntax::always_throws(method.body)
        || flow::assigns(method.body, field, &shadowed(method))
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

/// Whether the block ends by returning or throwing.
fn leaves_method(block: &SyntaxNode) -> bool {
    let last = block.children.iter().rev().find_map(|holder| syntax::first(holder, "statement"));
    last.is_some_and(|last| syntax::starts(last, "return") || syntax::starts(last, "throw"))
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
