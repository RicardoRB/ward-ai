//! Java checks on the checked exceptions a block can throw, read from the call facts of its calls.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use crate::domain::checks::symbol_facts::{methods, simple, types};
use crate::domain::checks::inheritance::symbol_members::{is_subtype, parent_of};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const UNCHECKED_CREATED: [&str; 8] = [
    "IllegalArgumentException",
    "IllegalStateException",
    "UnsupportedOperationException",
    "NullPointerException",
    "ArithmeticException",
    "IndexOutOfBoundsException",
    "ClassCastException",
    "RuntimeException",
];

/// What the checks read: the call and the checked exceptions of every expression.
pub fn need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call, FactKind::Throws])
}

fn is_call(expression: &SyntaxNode) -> bool {
    expression.children.iter().any(|c| c.kind == "methodCall" || c.kind == "'new'")
}

/// Whether every call and creation under `block` resolved, declares only exceptions Ward knows and
/// none of them checked, and the block throws only exceptions it creates of well-known unchecked
/// types.
fn throws_nothing_checked(block: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let calls_quiet = visits(block, &|k| k == "expression").into_iter().filter(|v| is_call(v.node)).all(|v| {
        let at = types.at(&v.node.span);
        // an incomplete list holds a type variable or a wildcard, which may stand for a checked
        // exception, or a class Ward cannot find
        at.call.as_ref().is_some_and(|c| c.declaring_type.is_some()) && at.more.thrown.is_empty() && at.more.thrown_complete
    });
    let throws_quiet = all_descendants(block).into_iter().filter(|n| n.kind == "statement" && n.children.first().is_some_and(|c| c.kind == "'throw'")).all(|s| {
        kid(s, "expression")
            .and_then(|e| kid(e, "creator"))
            .and_then(|c| kid(c, "createdName"))
            .is_some_and(|created| UNCHECKED_CREATED.contains(&text(created).as_str()))
    });
    let no_resources = visits(block, &|k| k == "resourceSpecification").is_empty();
    calls_quiet && throws_quiet && no_resources
}

/// A `catch (Exception ...)` whose try block throws nothing checked.
pub fn catching_unchecked() -> TypedFind {
    Box::new(|root, types| {
        let mut found: Vec<Span> = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            let Some(block) = visit.node.children.get(1).filter(|b| b.kind == "block" && visit.node.children[0].kind == "'try'") else {
                continue;
            };
            if !throws_nothing_checked(block, types) {
                continue;
            }
            for catch in kids(visit.node, "catchClause") {
                let Some(caught) = kid(catch, "catchType") else { continue };
                if matches!(text(caught).as_str(), "Exception" | "java.lang.Exception") {
                    found.push(caught.span);
                }
            }
        }
        found
    })
}

fn declares_checked(written: &str, all: &[(&SyntaxNode, String)]) -> bool {
    let own = simple(written);
    let known = parent_of(own, all).is_some() || own == "Exception" || own == "Throwable";
    let unchecked = own == "RuntimeException" || own == "Error" || is_subtype(own, "RuntimeException", all) || is_subtype(own, "Error", all);
    known && !unchecked && (!written.contains('.') || written.starts_with("java."))
}

/// The names a file uses as `Type::name` or `this::name`: the throws clause of such a method may be
/// what the functional interface asks for.
fn method_references(root: &SyntaxNode) -> Vec<String> {
    visits(root, &|k| k == "expression")
        .into_iter()
        .filter(|v| v.node.children.iter().any(|c| c.kind == "'::'"))
        .filter_map(|v| v.node.children.last().map(text))
        .collect()
}

/// A checked exception in the `throws` clause of a method that cannot be overridden and never
/// throws it.
pub fn checked_exception_not_thrown() -> TypedFind {
    Box::new(|root, types_| {
        let all = types(root);
        let referenced = method_references(root);
        let mut found = Vec::new();
        for (class, _) in &all {
            for method in methods(class) {
                let fixed = method.has("private") || method.has("static") || method.has("final");
                let Some(clause) = kid(method.decl, "qualifiedNameList") else { continue };
                let Some(body) = method.body.filter(|_| fixed && !method.annotated() && !referenced.contains(&method.name)) else { continue };
                if !throws_nothing_checked(body, types_) {
                    continue;
                }
                found.extend(kids(clause, "qualifiedName").into_iter().filter(|q| declares_checked(&text(q), &all)).map(|q| q.span));
            }
        }
        found
    })
}
