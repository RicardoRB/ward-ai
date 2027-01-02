//! The rules that follow a null value out of a method: returns, assignments and uses.
use super::flow::{Known, non_null, returned};
use super::model::{Method, Returns, Type};
use super::syntax::{self, first, scan};
use super::{Unit, hit, methods, written};
use crate::domain::checks::finder_checks::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{text, visits};

const LOCAL: &str = "localVariableDeclaration";
const BLOCK_STATEMENT: &str = "blockStatement";

/// A null, or a nullable name, returned from a method that must not return null.
pub(super) fn return_nullable(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        if method.returns != Returns::Reference || !non_null(&method.notes, ty.marked, false) {
            return;
        }
        let known = Known::of(ty, method, unit.facts);
        let dead = after_failure(method.body, unit.facts);
        for value in returned(method.body) {
            if known.nullish(value) && !dead.iter().any(|span| holds(span, value)) {
                hits.push(hit(value, written(value)));
            }
        }
    })
}

/// The statements that follow, in the same block, a call of a method that never returns.
pub(in crate::domain::checks) fn after_failure(body: Option<&SyntaxNode>, facts: &UnitTypeFacts) -> Vec<Span> {
    let Some(body) = body else {
        return Vec::new();
    };
    let mut dead = Vec::new();
    for visit in visits(body, &|_| true) {
        let statements = visit.node.children.iter().filter(|child| child.kind == BLOCK_STATEMENT);
        let after = statements.skip_while(|statement| !fails(statement, facts)).skip(1);
        dead.extend(after.map(|statement| statement.span));
    }
    dead
}

/// Whether the block statement is a call, and the call never returns.
fn fails(statement: &SyntaxNode, facts: &UnitTypeFacts) -> bool {
    first(statement, "statement")
        .and_then(|statement| first(statement, "expression"))
        .and_then(|expression| facts.call_target(&expression.span))
        .is_some_and(|target| target.never_returns)
}

pub(in crate::domain::checks) fn holds(span: &Span, node: &SyntaxNode) -> bool {
    span.start_offset() <= node.span.start_offset() && node.span.end_offset() <= span.end_offset()
}

/// A null, or a nullable name, assigned to a primitive local or returned as a primitive.
pub(super) fn unbox_nullable(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        let known = Known::of(ty, method, unit.facts);
        if method.returns == Returns::Primitive {
            for value in returned(method.body) {
                if known.nullable(value) {
                    hits.push(hit(value, written(value)));
                }
            }
        }
        for local in scan(method.body, &[LOCAL]) {
            let primitive = first(local, "typeType").is_some_and(syntax::is_primitive);
            if primitive {
                for value in initializers(local) {
                    if known.nullable(value) {
                        hits.push(hit(value, written(value)));
                    }
                }
            }
        }
    })
}

/// The initializer expressions of a local variable declaration.
pub(super) fn initializers(local: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(local, &|kind| kind == "variableInitializer")
        .iter()
        .flat_map(|visit| visit.node.children.iter())
        .filter(|node| node.kind == "expression")
        .collect()
}

/// A null, or a nullable name, assigned to a field that must not be null.
pub(super) fn assign_field(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        let known = Known::of(ty, method, unit.facts);
        let hidden = shadowed(method);
        for expression in syntax::expressions(method.body) {
            if syntax::operator(expression) != "=" {
                continue;
            }
            let value = &expression.children[2];
            if non_null_field(ty, &expression.children[0], &hidden) && known.nullish(value) {
                hits.push(hit(value, written(value)));
            }
        }
    })
}

fn non_null_field(ty: &Type<'_>, target: &SyntaxNode, hidden: &BTreeSet<String>) -> bool {
    let name = syntax::name(target);
    let plain = text(target) == name;
    ty.fields.iter().any(|field| {
        field.name == name
            && !(plain && hidden.contains(&name))
            && non_null(&field.notes, ty.marked, field.primitive())
    })
}

/// The parameter and local names of a method, which hide the fields of the same name.
pub(super) fn shadowed(method: &Method<'_>) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = method.params.iter().map(|p| p.name.clone()).collect();
    for local in scan(method.body, &[LOCAL]) {
        names.extend(
            visits(local, &|kind| kind == "variableDeclaratorId")
                .iter()
                .map(|visit| text(visit.node)),
        );
    }
    names
}

/// A switch expression with a null result, returned from a method that must not return null.
pub(super) fn switch_expression(unit: &Unit<'_>) -> Vec<Hit> {
    methods(unit, &|ty, method, hits| {
        if method.returns != Returns::Reference || !non_null(&method.notes, ty.marked, false) {
            return;
        }
        for value in returned(method.body) {
            let Some(switch) = first(value, "switchExpression") else {
                continue;
            };
            for visit in visits(switch, &|kind| kind == "switchRuleOutcome") {
                if text(visit.node) == "null;" {
                    hits.push(hit(visit.node, "null"));
                }
            }
        }
    })
}
