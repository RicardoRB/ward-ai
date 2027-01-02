//! A `fail()` in a `try` whose `catch (Throwable)` swallows the `AssertionError` it throws: only a
//! check of the caught value that this error does not pass tells the two apart.
use crate::domain::checks::jnodes::{imported, kids};
use crate::domain::checks::scope::declares_type;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const ASSERTIONS: [&str; 7] = [
    "assertEquals", "assertNotEquals", "assertSame", "assertTrue", "assertFalse", "assertInstanceOf", "assertArrayEquals",
];
/// `AssertionError`, what it extends or implements, and the class JUnit 5 and 4 throw below it,
/// with the packages of each.
const PASSED_BY_FAIL: [(&str, &[&str]); 6] = [
    ("Object", &["java.lang"]),
    ("Serializable", &["java.io"]),
    ("Throwable", &["java.lang"]),
    ("Error", &["java.lang"]),
    ("AssertionError", &["java.lang"]),
    ("AssertionFailedError", &["org.opentest4j", "junit.framework"]),
];

/// A `try` that ends with `fail()` whose `catch (Throwable)` does not look at what it caught.
pub fn fail_swallowed_by_throwable() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == "statement")
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| fails_in_try(node))
            .filter(|node| {
                kids(node, "catchClause")
                    .into_iter()
                    .any(|clause| catches_throwable(clause) && !inspects(root, clause))
            })
            .map(|node| Hit::at(node.span))
            .collect()
    })
}

fn fails_in_try(node: &SyntaxNode) -> bool {
    node.children.first().is_some_and(|first| first.kind == "'try'")
        && node.child("block").is_some_and(|block| {
            kids(block, "blockStatement")
                .last()
                .and_then(|holder| holder.child("statement"))
                .and_then(|statement| statement.child(EXPRESSION))
                .is_some_and(is_fail)
        })
}

fn is_fail(expression: &SyntaxNode) -> bool {
    let call = match expression.children.as_slice() {
        [call] => call,
        [owner, _, call] if text(owner) == "Assert" => call,
        _ => return false,
    };
    call.kind == METHOD_CALL && name(call) == "fail"
}

fn name(call: &SyntaxNode) -> String {
    call.child("identifier").map(text).unwrap_or_default()
}

fn arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    call.child("arguments")
        .and_then(|list| list.child("expressionList"))
        .map(|list| kids(list, EXPRESSION))
        .unwrap_or_default()
}

fn catches_throwable(clause: &SyntaxNode) -> bool {
    clause.child("catchType").is_some_and(|types| {
        kids(types, "qualifiedName").into_iter().any(|one| matches!(text(one).as_str(), "Throwable" | "java.lang.Throwable"))
            || matches!(text(types).as_str(), "Throwable" | "java.lang.Throwable")
    })
}

/// The name of the caught value.
fn caught(clause: &SyntaxNode) -> String {
    clause.child("identifier").map(text).unwrap_or_default()
}

fn reads(node: &SyntaxNode, name: &str) -> bool {
    std::iter::once(node)
        .chain(all_descendants(node))
        .any(|found| found.kind == "identifier" && text(found) == name)
}

/// Whether the body of `clause` rethrows the caught value or checks it.
fn inspects(root: &SyntaxNode, clause: &SyntaxNode) -> bool {
    let value = caught(clause);
    let Some(body) = clause.child("block") else {
        return false;
    };
    kids(body, "blockStatement")
        .into_iter()
        .filter_map(|holder| holder.child("statement"))
        .any(|statement| checks(root, statement, &value))
}

fn checks(root: &SyntaxNode, statement: &SyntaxNode, value: &str) -> bool {
    let first = statement.children.first().map(|c| c.kind.as_str());
    match first {
        Some("'throw'") => reads(statement, value),
        Some("'if'") => guards(root, statement, value),
        _ => statement.child(EXPRESSION).is_some_and(|expression| asserts(root, expression, value)),
    }
}

/// `if (... value ...)` with a throw or an assertion below it.
fn guards(root: &SyntaxNode, statement: &SyntaxNode, value: &str) -> bool {
    let Some(condition) = statement.children.iter().find(|c| c.kind == EXPRESSION).or_else(|| statement.child("parExpression"))
    else {
        return false;
    };
    reads(condition, value)
        && !negated_wide_test(root, condition, value)
        && all_descendants(statement).into_iter().any(|node| {
            node.kind == "statement" && node.children.first().is_some_and(|c| c.kind == "'throw'")
                || node.kind == METHOD_CALL && (ASSERTIONS.contains(&name(node).as_str()) || ["assertThat", "fail"].contains(&name(node).as_str()))
        })
}

/// `!(value instanceof Throwable)`, which never holds for the error of `fail()`.
fn negated_wide_test(root: &SyntaxNode, condition: &SyntaxNode, value: &str) -> bool {
    let inner = stripped(condition);
    matches!(inner.children.as_slice(), [not, operand] if not.kind == "'!'" && wide_test(root, operand, value))
}

fn stripped(expression: &SyntaxNode) -> &SyntaxNode {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [open, inner, _] if open.kind == "'('" => stripped(inner),
            _ => expression,
        },
        _ => expression,
    }
}

/// `value instanceof T` with a `T` that the error of `fail()` is, or `value != null`.
fn wide_test(root: &SyntaxNode, expression: &SyntaxNode, value: &str) -> bool {
    let [left, operator, right] = stripped(expression).children.as_slice() else {
        return false;
    };
    match operator.kind.as_str() {
        "'instanceof'" => text(left) == value && wide_type(root, &first_type(right)),
        "'!='" => text(left) == value && text(right) == "null" || text(right) == value && text(left) == "null",
        _ => false,
    }
}

/// The type of a pattern or of a written type.
fn first_type(node: &SyntaxNode) -> String {
    let written = std::iter::once(node).chain(all_descendants(node)).find(|n| n.kind == "typeType");
    text(written.unwrap_or(node))
}

fn wide_type(root: &SyntaxNode, written: &str) -> bool {
    let (package, simple) = written.rsplit_once('.').unwrap_or(("", written));
    PASSED_BY_FAIL.iter().any(|(name, packages)| {
        *name == simple
            && if package.is_empty() {
                !declares_type(root, simple)
                    && imported(root)
                        .iter()
                        .filter_map(|import| import.rsplit_once('.'))
                        .filter(|(_, last)| *last == simple)
                        .all(|(from, _)| packages.contains(&from))
            } else {
                packages.contains(&package)
            }
    })
}

/// `T.class` with a `T` that the error of `fail()` is.
fn wide_literal(root: &SyntaxNode, expression: &SyntaxNode) -> bool {
    text(expression).strip_suffix(".class").is_some_and(|written| wide_type(root, written))
}

/// Whether `expression` holds an assertion on the value that the error of `fail()` does not pass.
fn asserts(root: &SyntaxNode, expression: &SyntaxNode, value: &str) -> bool {
    let calls: Vec<&SyntaxNode> = std::iter::once(expression)
        .chain(all_descendants(expression))
        .filter(|node| node.kind == METHOD_CALL)
        .collect();
    calls.iter().any(|call| {
        let found = name(call);
        let given = arguments(call);
        if !given.iter().any(|argument| reads(argument, value)) {
            return false;
        }
        if found == "assertThat" {
            return fluent(root, &calls, call, value);
        }
        ASSERTIONS.contains(&found.as_str()) && !passes(root, &found, &given, value)
    })
}

/// Whether the error of `fail()` passes the JUnit assertion `name` of `given`.
fn passes(root: &SyntaxNode, name: &str, given: &[&SyntaxNode], value: &str) -> bool {
    let class_of_value = || given.iter().any(|a| text(a) == format!("{value}.getClass()"));
    let wide = || given.iter().any(|a| wide_literal(root, a));
    match name {
        "assertTrue" => given.iter().any(|a| wide_test(root, a, value)),
        "assertEquals" | "assertSame" => wide() && class_of_value(),
        "assertInstanceOf" => wide() && given.iter().any(|a| text(a) == value),
        _ => false,
    }
}

/// Whether the AssertJ or Hamcrest assertion that starts at `call` can fail for the error.
fn fluent(root: &SyntaxNode, calls: &[&SyntaxNode], call: &SyntaxNode, value: &str) -> bool {
    let given = arguments(call);
    if let [_, matcher] = given.as_slice() {
        return !std::iter::once(*matcher)
            .chain(all_descendants(matcher))
            .filter(|node| node.kind == METHOD_CALL)
            .any(|m| {
                name(m) == "notNullValue" || ["instanceOf", "isA"].contains(&name(m).as_str()) && arguments(m).iter().any(|a| wide_literal(root, a))
            });
    }
    if given.len() != 1 || text(given[0]) != value {
        return true;
    }
    let chained: Vec<_> = calls.iter().filter(|other| !std::ptr::eq(**other, call)).collect();
    let passes = |other: &SyntaxNode| match name(other).as_str() {
        "isNotNull" => true,
        "isInstanceOf" => arguments(other).iter().any(|a| wide_literal(root, a)),
        _ => false,
    };
    chained.is_empty() || !chained.iter().all(|other| passes(other))
}
