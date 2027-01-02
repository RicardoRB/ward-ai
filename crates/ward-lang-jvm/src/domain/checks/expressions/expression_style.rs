//! Java checks on expressions and statements that the syntax tree decides: operators mixed without
//! parentheses, constant conditions, casts after `instanceof`, calls that undo themselves, and
//! control variables changed in the body of their loop.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::style_nodes::{binary, call_arguments, call_name, call_on, call_or_bare, has_token, token, type_name, unparenthesized};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const ASSIGNMENTS: [&str; 11] = ["'='", "'+='", "'-='", "'*='", "'/='", "'%='", "'&='", "'|='", "'^='", "'<<='", "'>>='"];
const COMPARISONS: [&str; 8] = ["'&&'", "'||'", "'=='", "'!='", "'<'", "'>'", "'<='", "'>='"];

fn identifier_text(expression: &SyntaxNode) -> Option<String> {
    let primary = kid(expression, "primary")?;
    kid(primary, "identifier").map(text)
}

fn changed_variable(expression: &SyntaxNode) -> Option<String> {
    let [first, second, ..] = expression.children.as_slice() else { return None };
    if first.kind == "expression" && (ASSIGNMENTS.contains(&second.kind.as_str()) || matches!(second.kind.as_str(), "'++'" | "'--'")) {
        return identifier_text(first);
    }
    let prefix = matches!(first.kind.as_str(), "'++'" | "'--'") && second.kind == "expression";
    prefix.then(|| identifier_text(second)).flatten()
}

fn control_variables(control: &SyntaxNode) -> BTreeSet<String> {
    if let Some(enhanced) = kid(control, "enhancedForControl") {
        return kid(enhanced, "variableDeclaratorId").map(text).into_iter().collect();
    }
    let declared = kid(control, "forInit").map(all_descendants).unwrap_or_default();
    declared.into_iter().filter(|n| n.kind == "variableDeclaratorId").map(text).collect()
}

/// An assignment, increment or decrement of the variable a `for` loop declares, inside its body.
pub fn modified_control_variable() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            let Some(control) = token(visit.node, "'for'").and_then(|_| kid(visit.node, "forControl")) else { continue };
            let names = control_variables(control);
            let Some(body) = kids(visit.node, "statement").last().copied() else { continue };
            let changes = all_descendants(body).into_iter().filter(|n| n.kind == "expression");
            hits.extend(changes.filter(|e| changed_variable(e).is_some_and(|n| names.contains(&n))).map(|e| Hit::with(e.span, changed_variable(e).unwrap_or_default())));
        }
        hits
    })
}

/// A call `Objects.hash(...)` that is given the result of `hashCode()` of one of its arguments.
pub fn hash_code_in_objects_hash() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "expression") {
            let Some((receiver, call)) = call_on(visit.node) else { continue };
            if !matches!(text(receiver).as_str(), "Objects" | "java.util.Objects") || call_name(call) != "hash" {
                continue;
            }
            for argument in call_arguments(call) {
                // `super.hashCode()` is the only way to include the state of the superclass.
                let hashed = call_on(argument).is_some_and(|(of, inner)| text(of) != "super" && call_name(inner) == "hashCode" && call_arguments(inner).is_empty());
                if hashed {
                    hits.push(Hit::at(argument.span));
                }
            }
        }
        hits
    })
}

fn operator_of(expression: &SyntaxNode) -> Option<&str> {
    binary(expression).map(|(_, op, _)| op.kind.as_str())
}

fn mixes_precedence(expression: &SyntaxNode) -> bool {
    let Some((left, op, right)) = binary(expression) else { return false };
    let inner = [operator_of(left), operator_of(right)];
    op.kind == "'||'" && inner.contains(&Some("'&&'"))
}

/// A `||` over an unparenthesized `&&`.
pub fn operator_precedence() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .map(|v| v.node)
            .filter(|e| mixes_precedence(e))
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// A `throw new` of a class that says nothing about what went wrong.
pub fn throw_specific_exceptions() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "createdName")
            .into_iter()
            .filter(|v| v.ancestors.iter().rev().nth(2).is_some_and(|s| has_token(s, "'throw'")))
            .filter(|v| matches!(type_name(v.node, &["java.lang."]).as_str(), "RuntimeException" | "Exception" | "Throwable" | "Error"))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn constant(expression: &SyntaxNode) -> bool {
    let inner = unparenthesized(expression);
    if let Some(literal) = kid(inner, "primary").and_then(|p| kid(p, "literal")) {
        return !has_token(literal, "'null'");
    }
    if let Some((left, op, right)) = binary(inner) {
        return COMPARISONS.contains(&op.kind.as_str()) && constant(left) && constant(right);
    }
    has_token(inner, "'!'") && inner.children.get(1).is_some_and(constant)
}

fn constant_comparison(expression: &SyntaxNode) -> bool {
    binary(expression).is_some() && constant(expression)
}

/// A comparison or boolean combination whose operands are all literals.
pub fn complex_boolean_constant() -> FindBoxed {
    Box::new(|root, _| {
        let found: Vec<&SyntaxNode> = visits(root, &|k| k == "expression").into_iter().map(|v| v.node).filter(|e| constant_comparison(e)).collect();
        let outermost = found.iter().filter(|e| !found.iter().any(|o| o.span != e.span && o.span.start_offset() <= e.span.start_offset() && e.span.end_offset() <= o.span.end_offset()));
        outermost.map(|e| Hit::at(e.span)).collect()
    })
}

fn string_literal(expression: &SyntaxNode) -> Option<String> {
    let literal = kid(kid(expression, "primary")?, "literal")?;
    let token = literal.children.first().filter(|t| t.kind == "STRING_LITERAL")?;
    token.fields.get("text").cloned()
}

fn concatenated<'a>(expression: &'a SyntaxNode, parts: &mut Vec<&'a SyntaxNode>) -> bool {
    match binary(expression) {
        Some((left, op, right)) if op.kind == "'+'" => concatenated(left, parts) && concatenated(right, parts),
        Some(_) => false,
        None => {
            parts.push(expression);
            string_literal(expression).is_some()
        }
    }
}

fn breaks_lines(parts: &[&SyntaxNode]) -> bool {
    let lines = &parts[..parts.len().saturating_sub(1)];
    parts.len() > 1 && lines.iter().all(|p| string_literal(p).is_some_and(|t| t.ends_with("\\n\"")))
}

/// A `+` chain of string literals that each end a line, which a text block writes plainly.
pub fn string_concat_to_text_block() -> FindBoxed {
    Box::new(|root, _| {
        let chains: Vec<&SyntaxNode> = visits(root, &|k| k == "expression")
            .into_iter()
            // the head of a longer `+` chain is not a literal-only chain: the rest decides
            .filter(|v| !v.parent().is_some_and(|p| binary(p).is_some_and(|(_, op, _)| op.kind == "'+'")))
            .map(|v| v.node)
            .filter(|e| {
                let mut parts = Vec::new();
                binary(e).is_some() && concatenated(e, &mut parts) && breaks_lines(&parts)
            })
            .collect();
        let outermost = chains.iter().filter(|e| !chains.iter().any(|o| o.span != e.span && o.span.start_offset() <= e.span.start_offset() && e.span.end_offset() <= o.span.end_offset()));
        outermost.map(|e| Hit::at(e.span)).collect()
    })
}

/// The tested value and type of `value instanceof Type` without a binding.
fn plain_instanceof(expression: &SyntaxNode) -> Option<(String, String)> {
    let [value, keyword, ty] = expression.children.as_slice() else { return None };
    let shaped = value.kind == "expression" && keyword.kind == "'instanceof'" && ty.kind == "typeType";
    shaped.then(|| (text(value), text(ty)))
}

fn conjuncts(condition: &SyntaxNode) -> Vec<&SyntaxNode> {
    match binary(condition) {
        Some((left, op, right)) if op.kind == "'&&'" => conjuncts(left).into_iter().chain(conjuncts(right)).collect(),
        _ => vec![condition],
    }
}

fn casts_to(body: &SyntaxNode, value: &str, ty: &str) -> bool {
    all_descendants(body).into_iter().any(|n| {
        let [open, cast_type, _, operand] = n.children.as_slice() else { return false };
        n.kind == "expression" && open.kind == "'('" && cast_type.kind == "typeType" && text(cast_type) == ty && text(operand) == value
    })
}

/// An `if` that tests `instanceof` without a binding and casts the value in its body.
pub fn pattern_matching_instanceof() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            let Some(condition) = token(visit.node, "'if'").and_then(|_| kid(visit.node, "expression")) else { continue };
            let Some(then) = kid(visit.node, "statement") else { continue };
            let tested = conjuncts(condition).into_iter().find_map(|c| plain_instanceof(c).filter(|(v, t)| casts_to(then, v, t)));
            if tested.is_some() {
                hits.push(Hit::at(condition.span));
            }
        }
        hits
    })
}

fn getter_suffix(call: &SyntaxNode) -> Option<String> {
    let name = call_name(call);
    let suffix = name.strip_prefix("get").or_else(|| name.strip_prefix("is"))?;
    (!suffix.is_empty() && call_arguments(call).is_empty()).then(|| suffix.to_owned())
}

/// `target.setX(target.getX())`: a property set to its own value.
pub fn self_set() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .map(|v| v.node)
            .filter(|e| sets_itself(e))
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

fn sets_itself(expression: &SyntaxNode) -> bool {
    let Some((receiver, call)) = call_or_bare(expression) else { return false };
    let name = call_name(call);
    let Some(property) = name.strip_prefix("set").filter(|p| !p.is_empty()) else { return false };
    let arguments = call_arguments(call);
    let [argument] = arguments.as_slice() else { return false };
    let Some((inner_receiver, getter)) = call_or_bare(argument) else { return false };
    getter_suffix(getter).is_some_and(|suffix| suffix == property) && inner_receiver == receiver
}

fn is_fail_call(statement: &SyntaxNode) -> bool {
    let Some(expression) = kid(statement, "expression") else { return false };
    let Some((qualifier, call)) = call_or_bare(expression) else { return false };
    call_name(call) == "fail" && matches!(qualifier.as_str(), "" | "Assert" | "Assertions" | "TestCase")
}

/// A call to `fail` in a `catch` block, which turns the exception into an assertion message.
pub fn catch_fail() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "catchClause") {
            let Some(block) = kid(visit.node, "block") else { continue };
            for holder in kids(block, "blockStatement") {
                if let Some(statement) = kid(holder, "statement").filter(|s| is_fail_call(s)) {
                    hits.push(Hit::at(statement.span));
                }
            }
        }
        hits
    })
}
