//! The methods named `init...` that set an object up once it is built, and give a field a value on
//! every path.
use super::Unit;
use super::flow::{Known, call};
use super::model::{Method, Type};
use super::syntax::{self, first, scan};
use super::values::{initializers, shadowed};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The names that a method that sets an object up starts with, the longest first.
const NAMES: [&str; 3] = ["initialize", "initialise", "init"];
/// How many parentheses, casts and branches of one value are followed.
const DEPTH: usize = 16;

/// Whether such a method of `ty` always gives the field `name` a value.
pub(super) fn always_set_up<'a>(unit: &Unit<'a>, ty: &Type<'a>, name: &str) -> bool {
    ty.methods
        .iter()
        .filter(|method| !method.constructor && is_named_set_up(&method.name) && runs(unit, method))
        .any(|method| always_sets(unit, ty, method, name))
}

/// Whether something can call the method: a private one needs a call in the file.
fn runs(unit: &Unit<'_>, method: &Method<'_>) -> bool {
    !method.is_private
        || unit
            .types
            .iter()
            .flat_map(|ty| &ty.methods)
            .flat_map(|caller| syntax::expressions(caller.body))
            .filter_map(call)
            .any(|found| found.name == method.name && found.args.len() == method.params.len())
}

/// Whether the method gives the field a value before it can return, and never one that may be null.
fn always_sets(unit: &Unit<'_>, ty: &Type<'_>, method: &Method<'_>, name: &str) -> bool {
    let hidden = shadowed(method);
    let given: Vec<&SyntaxNode> = syntax::expressions(method.body)
        .into_iter()
        .filter(|expression| targets(expression, name, &hidden))
        .collect();
    let known = Known::of(ty, method, unit.facts);
    given.iter().all(|e| !may_be_null(&e.children[2], method, &known, DEPTH))
        && straight(method)
            .into_iter()
            .any(|statement| given.iter().any(|e| on_assignment_chain(statement, e)))
}

/// `init`, or `init`, `initialize` or `initialise` before another word: not `initial`.
fn is_named_set_up(name: &str) -> bool {
    NAMES
        .iter()
        .find_map(|start| name.strip_prefix(start))
        .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_ascii_lowercase()))
}

/// The expressions that the body runs as statements of its own, up to the first statement that can
/// return.
fn straight<'a>(method: &Method<'a>) -> Vec<&'a SyntaxNode> {
    let Some(block) = method.body.map(|body| first(body, "block").unwrap_or(body)) else {
        return Vec::new();
    };
    block
        .children
        .iter()
        .filter(|child| child.kind == "blockStatement")
        .take_while(|holder| !returns(holder))
        .filter_map(|holder| first(holder, "statement"))
        .filter(|statement| statement.children.len() == 2)
        .filter_map(|statement| first(statement, "expression"))
        .collect()
}

fn returns(holder: &SyntaxNode) -> bool {
    scan(Some(holder), &["statement"])
        .into_iter()
        .any(|statement| statement.children.first().is_some_and(|word| text(word) == "return"))
}

/// Whether `wanted` is `expression` or a later assignment of the chain `a = b = value`.
fn on_assignment_chain(expression: &SyntaxNode, wanted: &SyntaxNode) -> bool {
    std::ptr::eq(expression, wanted)
        || (syntax::operator(expression) == "=" && on_assignment_chain(&expression.children[2], wanted))
}

/// Whether the expression assigns the field, as `name =` or `this.name =`.
fn targets(expression: &SyntaxNode, name: &str, hidden: &BTreeSet<String>) -> bool {
    syntax::operator(expression) == "=" && {
        let target = text(&expression.children[0]);
        target == format!("this.{name}") || (target == name && !hidden.contains(name))
    }
}

/// Whether the value is null, declared nullable, or a local that is given null.
fn may_be_null(value: &SyntaxNode, method: &Method<'_>, known: &Known, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return true;
    };
    if known.nullish(value) || nullable_variable(&syntax::name(value), method) {
        return true;
    }
    match value.children.as_slice() {
        [primary] if primary.kind == "primary" => {
            first(primary, "expression").is_some_and(|inner| may_be_null(inner, method, known, depth))
        }
        [_, question, yes, _, no] if text(question) == "?" => {
            may_be_null(yes, method, known, depth) || may_be_null(no, method, known, depth)
        }
        [_, equals, assigned] if text(equals) == "=" => may_be_null(assigned, method, known, depth),
        [open, .., cast] if text(open) == "(" && cast.kind == "expression" => may_be_null(cast, method, known, depth),
        [switch] => switch.kind == "switchExpression",
        _ => false,
    }
}

/// Whether `name` is a parameter declared nullable, or a local that the method gives null.
fn nullable_variable(name: &str, method: &Method<'_>) -> bool {
    let parameter = method.params.iter().any(|p| p.name == name && p.notes.nullable());
    let declared_null = scan(method.body, &["variableDeclarator"])
        .into_iter()
        .filter(|local| first(local, "variableDeclaratorId").is_some_and(|id| text(id) == name))
        .any(|local| initializers(local).into_iter().any(syntax::is_null));
    let given_null = syntax::expressions(method.body)
        .into_iter()
        .any(|e| syntax::operator(e) == "=" && text(&e.children[0]) == name && syntax::is_null(&e.children[2]));
    parameter || declared_null || given_null
}
