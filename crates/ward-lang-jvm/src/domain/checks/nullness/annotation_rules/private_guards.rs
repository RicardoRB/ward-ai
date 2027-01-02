//! Follows the null check of a field into a private helper: a field the helper dereferences is not
//! reported when every call of the helper in the class is preceded by a check of that field, as an
//! early return, a throw, `requireNonNull` or an `if (field != null)` around the call. This is a
//! difference from NullAway, which reads each method alone. The analysis is syntactic and stays
//! silent only when it is sure: a helper that is not private, an overloaded or referenced one, a
//! call outside a method, a call in a lambda that is guarded only outside it, a field that the
//! caller assigns or shadows, and a helper called only by other helpers all keep the finding.
use super::flow::call;
use super::model::{Method, Type};
use super::syntax::{self, BINARY, first};
use crate::domain::checks::finder_checks::Hit;
use std::collections::BTreeSet;
use std::ptr;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const EXPRESSION: &str = "expression";
const BLOCK: &str = "block";
const STATEMENT: &str = "statement";
const LAMBDA: &str = "lambdaExpression";
const METHODS: [&str; 2] = ["methodDeclaration", "constructorDeclaration"];
const EXITS: [&str; 4] = ["return", "throw", "continue", "break"];
/// The index of the then-branch in `if ( condition ) then`.
const THEN: usize = 4;
/// The number of children of an `if` without an `else`.
const PLAIN_IF: usize = 5;

/// The field a hit names: its text without a leading `this.`.
fn field_of(hit: &Hit) -> &str {
    hit.value.strip_prefix("this.").unwrap_or(&hit.value)
}

/// Removes the hits from `first_hit` on that name a field that every call of the private `helper`
/// checks.
pub(super) fn drop_checked(ty: &Type<'_>, helper: &Method<'_>, hits: &mut Vec<Hit>, first_hit: usize) {
    if !helper.is_private || hits.len() <= first_hit {
        return;
    }
    let fields: BTreeSet<&str> = ty
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .filter(|name| !helper.params.iter().any(|param| param.name == *name))
        .collect();
    let mut wanted: BTreeSet<String> = hits[first_hit..]
        .iter()
        .map(field_of)
        .filter(|name| fields.contains(name))
        .map(str::to_owned)
        .collect();
    let sites = sites(ty, &helper.name);
    if wanted.is_empty() || sites.is_empty() {
        return;
    }
    wanted.retain(|name| sites.iter().all(|site| guarded(site, name)));
    let mut index = 0;
    hits.retain(|hit| {
        index += 1;
        index <= first_hit || !wanted.contains(field_of(hit))
    });
}

/// Every call of `name` in the type, or nothing when the name is overloaded or used as a method
/// reference.
fn sites<'a>(ty: &Type<'a>, name: &str) -> Vec<Visit<'a>> {
    if ty.methods.iter().filter(|method| method.name == name).count() != 1 {
        return Vec::new();
    }
    let expressions = visits(ty.node, &|kind| kind == EXPRESSION);
    if expressions.iter().any(|visit| is_reference(visit.node, name)) {
        return Vec::new();
    }
    expressions
        .into_iter()
        .filter(|visit| is_call(visit.node, name))
        .collect()
}

fn is_reference(expression: &SyntaxNode, name: &str) -> bool {
    let parts = &expression.children;
    parts.len() == BINARY && text(&parts[1]) == "::" && text(&parts[2]) == name
}

fn is_call(expression: &SyntaxNode, name: &str) -> bool {
    call(expression)
        .is_some_and(|found| found.name == name && matches!(found.receiver.as_str(), "" | "this"))
}

/// Whether the field is checked before the call, inside the method or lambda around it.
fn guarded(site: &Visit<'_>, field: &str) -> bool {
    let chain = site.chain();
    let Some(mut start) = chain.iter().rposition(|node| METHODS.contains(&node.kind.as_str()))
    else {
        return false;
    };
    if touches(chain[start], field) {
        return false;
    }
    if let Some(lambda) = chain[start..]
        .iter()
        .rposition(|node| node.kind == LAMBDA)
    {
        start += lambda;
    }
    chain[start..]
        .windows(2)
        .any(|pair| checks(pair[0], pair[1], field))
}

/// Whether the method assigns the field or declares a variable of its name.
fn touches(method: &SyntaxNode, field: &str) -> bool {
    let shadowed = visits(method, &|kind| kind == "variableDeclaratorId")
        .iter()
        .any(|visit| text(visit.node) == field);
    shadowed
        || visits(method, &|kind| kind == EXPRESSION).iter().any(|visit| {
            syntax::operator(visit.node) == "="
                && visit
                    .node
                    .children
                    .first()
                    .is_some_and(|target| syntax::name(target) == field)
        })
}

/// Whether `node` makes `field` non-null for its child `next`.
fn checks(node: &SyntaxNode, next: &SyntaxNode, field: &str) -> bool {
    let parts = &node.children;
    if node.kind == BLOCK {
        let end = parts.iter().position(|part| ptr::eq(part, next)).unwrap_or(0);
        return parts[..end]
            .iter()
            .any(|statement| exits_when_null(statement, field));
    }
    node.kind == STATEMENT
        && parts.len() > THEN
        && text(&parts[0]) == "if"
        && ptr::eq(&parts[THEN], next)
        && compared(&parts[2], field, "!=", "&&")
}

/// Whether the block statement ends the block when the field is null, or checks it.
fn exits_when_null(block_statement: &SyntaxNode, field: &str) -> bool {
    let Some(statement) = first(block_statement, STATEMENT) else {
        return false;
    };
    let parts = &statement.children;
    if parts.len() == PLAIN_IF && text(&parts[0]) == "if" {
        return compared(&parts[2], field, "==", "||") && exits(&parts[THEN]);
    }
    parts.first().and_then(call).is_some_and(|found| {
        found.name == "requireNonNull"
            && found
                .args
                .first()
                .is_some_and(|argument| syntax::name(argument) == field)
    })
}

/// Whether the statement always leaves the enclosing block.
fn exits(statement: &SyntaxNode) -> bool {
    let Some(head) = statement.children.first() else {
        return false;
    };
    if head.kind != BLOCK {
        return EXITS.contains(&text(head).as_str());
    }
    let inner = &head.children;
    inner.len() > 2
        && first(&inner[inner.len() - 2], STATEMENT).is_some_and(exits)
}

/// Whether `condition` holds only if `field operator null`, joined by `join`.
fn compared(condition: &SyntaxNode, field: &str, operator: &str, join: &str) -> bool {
    let parts = &condition.children;
    if parts.len() != BINARY {
        return false;
    }
    let middle = text(&parts[1]);
    if middle == join {
        return compared(&parts[0], field, operator, join)
            || compared(&parts[2], field, operator, join);
    }
    middle == operator
        && (syntax::is_null(&parts[2]) && syntax::name(&parts[0]) == field
            || syntax::is_null(&parts[0]) && syntax::name(&parts[2]) == field)
}
