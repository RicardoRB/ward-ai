//! Checks on the `throw new X(...)` statements inside a `catch` block: the context a new exception
//! carries, and the message of the caught exception it repeats.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const METHOD_LIKE: [&str; 4] = [
    "methodDeclaration",
    "constructorDeclaration",
    "compactConstructorDeclaration",
    "lambdaExpression",
];

fn has(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| c.kind == kind)
}

fn simple(written: &str) -> &str {
    written.rsplit('.').next().unwrap_or(written)
}

/// The simple name of the type created and the `arguments` of `throw new X(...)`, unless the
/// statement throws something else or the creation declares a class body.
fn thrown_creation(statement: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    if !has(statement, "'throw'") {
        return None;
    }
    let expression = statement.child("expression").filter(|e| has(e, "'new'"))?;
    let creator = expression.child("creator")?;
    let rest = creator.child("classCreatorRest").filter(|r| !has(r, "classBody"))?;
    let name = text(creator.child("createdName")?);
    Some((simple(name.split('<').next().unwrap_or(&name)).to_owned(), rest.child("arguments")?))
}

/// The `throw` statements of a catch block that create a new exception, with the created type.
fn throws_of(catch: &SyntaxNode) -> Vec<(&SyntaxNode, String, &SyntaxNode)> {
    let Some(block) = catch.child("block") else {
        return Vec::new();
    };
    all_descendants(block)
        .into_iter()
        .filter(|n| n.kind == "statement")
        .filter_map(|s| thrown_creation(s).map(|(name, arguments)| (s, name, arguments)))
        .collect()
}

fn declared_in(node: &SyntaxNode, skip: Option<&SyntaxNode>, out: &mut BTreeSet<String>) {
    for child in &node.children {
        if skip.is_some_and(|s| std::ptr::eq(s, child)) {
            continue;
        }
        if child.kind == "variableDeclaratorId" {
            out.extend(child.child("identifier").map(text));
        }
        declared_in(child, skip, out);
    }
}

fn lambda_names(lambda: &SyntaxNode, out: &mut BTreeSet<String>) {
    if let Some(parameters) = lambda.child("lambdaParameters") {
        out.extend(all_descendants(parameters).into_iter().filter(|n| n.kind == "identifier").map(text));
    }
}

/// The variables a throw in `catch` can read that were declared outside the catch block: the
/// parameters and locals of the enclosing methods, and the fields of the enclosing classes.
fn outer_variables(visit: &Visit<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for ancestor in &visit.ancestors {
        if ancestor.kind == "classBody" {
            for declaration in kids(ancestor, "classBodyDeclaration") {
                let field = declaration.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration"));
                if let Some(field) = field {
                    declared_in(field, None, &mut names);
                }
            }
        } else if METHOD_LIKE.contains(&ancestor.kind.as_str()) {
            lambda_names(ancestor, &mut names);
            declared_in(ancestor, Some(visit.node), &mut names);
        }
    }
    let mut inner = BTreeSet::new();
    declared_in(visit.node, None, &mut inner);
    inner.extend(visit.node.child("identifier").map(text));
    names.retain(|n| !inner.contains(n));
    names
}

fn uses_context(arguments: &SyntaxNode, context: &BTreeSet<String>) -> bool {
    all_descendants(arguments).into_iter().any(|n| match n.kind.as_str() {
        "primary" => n.child("identifier").is_some_and(|i| context.contains(&text(i))),
        "expression" => {
            matches!(n.children.as_slice(), [receiver, dot, member]
                if text(receiver) == "this" && dot.kind == "'.'" && member.kind == "identifier")
        }
        _ => false,
    })
}

/// Whether the caught exception is a whole argument of the creation, as its cause. A throw built
/// with `initCause(caught)` is not a `throw new` statement, so the check never sees it.
fn passes_cause(arguments: &SyntaxNode, caught: &str) -> bool {
    arguments.child("expressionList").is_some_and(|list| kids(list, "expression").into_iter().any(|e| text(e) == caught))
}

/// A `throw new X(...)` in a `catch` block whose arguments read no variable declared outside it
/// and do not pass the caught exception on as the cause.
pub fn exception_throw_without_context() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "catchClause") {
            let throws = throws_of(visit.node);
            if throws.is_empty() {
                continue;
            }
            let caught = visit.node.child("identifier").map(text).unwrap_or_default();
            let context = outer_variables(&visit);
            hits.extend(
                throws
                    .into_iter()
                    .filter(|(_, _, arguments)| !passes_cause(arguments, &caught) && !uses_context(arguments, &context))
                    .map(|(statement, _, _)| Hit::at(statement.span)),
            );
        }
        hits
    })
}

/// A `throw new T(... caught.getMessage() ...)` in the `catch` of a `T`.
pub fn cause_message_of_same_type() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for catch in visits(root, &|k| k == "catchClause").into_iter().map(|v| v.node) {
            let (Some(caught), Some(kind)) = (catch.child("identifier").map(text), catch.child("catchType")) else {
                continue;
            };
            if has(kind, "'|'") {
                continue;
            }
            let caught_type = text(kind);
            let call = format!("{caught}.getMessage()");
            hits.extend(
                throws_of(catch)
                    .into_iter()
                    .filter(|(_, thrown, _)| thrown == simple(&caught_type))
                    .filter(|(_, _, arguments)| {
                        all_descendants(arguments).into_iter().any(|n| n.kind == "expression" && text(n) == call)
                    })
                    .map(|(statement, _, _)| Hit::at(statement.span)),
            );
        }
        hits
    })
}
