//! Java checks on the syntax of single statements and expressions: exceptions thrown without
//! context, redundant semicolons, patterns, assignments inside expressions, main methods and
//! names that are never read.
use super::jnodes::{kid, kids, modifiers};
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, leaf_text, leaves, text, visits};

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const IDENTIFIER: &str = "IDENTIFIER";
const UNNAMED: &str = "_";
const ASSIGNMENTS: [&str; 12] = [
    "'='", "'+='", "'-='", "'*='", "'/='", "'%='", "'&='", "'|='", "'^='", "'<<='", "'>>='",
    "'>>>='",
];

fn has(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| c.kind == kind)
}

fn is_simple_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

fn binds_variable(tokens: &[&str]) -> bool {
    let is_name = |t: &str| t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$');
    match tokens {
        [.., before, last] => is_name(last) && (is_name(before) || *before == ">" || *before == "]"),
        _ => false,
    }
}

/// The name a type pattern or the typed target of an `instanceof` binds, when it is not final.
fn unfinal_pattern_name(target: &SyntaxNode) -> Option<String> {
    let tokens: Vec<&str> = leaves(target).into_iter().map(leaf_text).collect();
    match target.kind.as_str() {
        "pattern" => (!tokens.contains(&"(") && !kids(target, "variableModifier").iter().any(|m| text(m) == "final"))
            .then(|| kid(target, "variableDeclarators").map(text))
            .flatten(),
        "typeType" => binds_variable(&tokens).then(|| tokens[tokens.len() - 1].to_owned()),
        _ => None,
    }
}

/// Whether `name` is assigned, incremented or decremented anywhere in `scope`.
fn assigned_in(scope: &SyntaxNode, name: &str) -> bool {
    all_descendants(scope).into_iter().filter(|n| n.kind == EXPRESSION).any(|n| match n.children.as_slice() {
        [target, op, _] => text(target) == name && ASSIGNMENTS.contains(&op.kind.as_str()),
        [first, second] => {
            let step = |n: &SyntaxNode| matches!(n.kind.as_str(), "'++'" | "'--'");
            (step(second) && text(first) == name) || (step(first) && text(second) == name)
        }
        _ => false,
    })
}

/// A `case Type name:` label that binds a variable which is not `final` and never assigned in the
/// group of statements the label leads to.
fn unfinal_colon_label(visit: &Visit<'_>, root: &SyntaxNode) -> Option<Hit> {
    let label = visit.node;
    let name = kid(label, "identifier").filter(|_| has(label, "typeType")).map(text)?;
    if kids(label, "variableModifier").iter().any(|m| text(m) == "final") {
        return None;
    }
    let scope = visit.ancestors.iter().rev().find(|a| a.kind == "switchBlockStatementGroup").copied().unwrap_or(root);
    (!assigned_in(scope, &name)).then(|| Hit::at(label.span))
}

/// A type pattern, after `instanceof` or in a `case`, whose variable is not declared `final` and is
/// never assigned in the block that holds it.
pub fn unfinal_pattern_variable() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == EXPRESSION || k == "pattern" || k == "switchLabel") {
            let node = visit.node;
            if node.kind == "switchLabel" {
                hits.extend(unfinal_colon_label(&visit, root));
                continue;
            }
            let (target, reported) = if node.kind == EXPRESSION {
                match node.children.last().filter(|_| has(node, "'instanceof'")) {
                    Some(target) => (target, node),
                    None => continue,
                }
            } else if visit.parent().is_some_and(|p| p.kind == EXPRESSION && has(p, "'instanceof'"))
                // shortcut: a record component `Foo(final int x)` is not read by the parser yet, so it could not comply.
                || visit.parent().is_some_and(|p| p.kind == "componentPattern")
            {
                continue;
            } else {
                (node, node)
            };
            let Some(name) = unfinal_pattern_name(target) else {
                continue;
            };
            let scope_kinds = ["block", "switchLabeledRule", "switchBlockStatementGroup"];
            let scope = visit.ancestors.iter().rev().find(|a| scope_kinds.contains(&a.kind.as_str())).copied().unwrap_or(root);
            if !assigned_in(scope, &name) {
                hits.push(Hit::at(reported.span));
            }
        }
        hits
    })
}

/// The `;` that ends the constants of an enum that declares nothing after it.
pub fn enum_semicolon_only() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "enumBodyDeclarations")
            .into_iter()
            .filter(|v| v.node.children.iter().all(|c| c.kind == "';'"))
            .filter(|v| v.parent().is_some_and(|p| has(p, "enumConstants")))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// An assignment that is part of a larger expression, except in the condition of a `while` or `do`.
pub fn inner_assignment() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| v.node.children.iter().any(|c| ASSIGNMENTS.contains(&c.kind.as_str())))
            .filter(|v| {
                v.parent()
                    .is_some_and(|p| matches!(p.kind.as_str(), "expression" | "primary" | "variableInitializer"))
            })
            .filter(|v| {
                let nearest = v.ancestors.iter().rev().find(|a| a.kind == STATEMENT);
                !nearest.is_some_and(|s| {
                    s.children
                        .first()
                        .is_some_and(|c| c.kind == "'while'" || c.kind == "'do'")
                })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn takes_string_array(method: &SyntaxNode) -> bool {
    let Some(parameters) = kid(method, "formalParameters") else {
        return false;
    };
    let Some(only) = kid(parameters, "formalParameter") else {
        return false;
    };
    let spelled = text(only);
    let spelled = spelled.strip_prefix("final").unwrap_or(&spelled);
    let spelled = spelled.strip_prefix("java.lang.").unwrap_or(spelled);
    spelled.starts_with("String") && (spelled.contains("[]") || spelled.contains("..."))
}

/// Whether the `main` method of `visit` starts a Spring application: its class carries
/// `@SpringBootApplication`, or its body names `SpringApplication` (`run`, `from`, the builder).
/// Such a method is the entry point of the application, not a leftover.
fn starts_application(visit: &Visit<'_>) -> bool {
    text(visit.node).contains("SpringApplication")
        || visit.ancestors.iter().any(|holder| {
            holder.children.iter().any(|child| {
                matches!(child.kind.as_str(), "modifier" | "classOrInterfaceModifier")
                    && text(child).starts_with("@SpringBootApplication")
            })
        })
}

/// A `public static void main(String[])` method that does not start a Spring application.
pub fn main_method() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "methodDeclaration")
            .into_iter()
            .filter(|v| !starts_application(v))
            .filter(|v| kid(v.node, "identifier").is_some_and(|n| text(n) == "main"))
            .filter(|v| kid(v.node, "typeTypeOrVoid").is_some_and(|t| text(t) == "void"))
            .filter(|v| {
                let held = modifiers(v);
                ["public", "static"].iter().all(|m| held.iter().any(|h| h == m))
            })
            .filter(|v| takes_string_array(v.node))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn null_checked(left: &SyntaxNode) -> Option<String> {
    let spelled = text(left);
    let name = spelled
        .strip_suffix("!=null")
        .or_else(|| spelled.strip_prefix("null!="))?;
    (has(left, "'!='") && is_simple_name(name)).then(|| name.to_owned())
}

/// `x != null && x instanceof T`: the null check adds nothing.
pub fn redundant_null_check() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| e.children.len() == 3 && e.children[1].kind == "'&&'")
            .filter(|e| {
                let right = &e.children[2];
                null_checked(&e.children[0]).is_some_and(|name| {
                    has(right, "'instanceof'") && right.children.first().is_some_and(|c| text(c) == name)
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// A lambda whose block body is a single `return` with a value.
pub fn block_lambda_return() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "lambdaBody")
            .into_iter()
            .map(|v| v.node)
            .filter(|body| {
                let Some(block) = kid(body, "block") else {
                    return false;
                };
                let statements = kids(block, "blockStatement");
                statements.len() == 1
                    && kid(statements[0], STATEMENT).is_some_and(|s| has(s, "'return'") && has(s, EXPRESSION))
            })
            .map(|body| Hit::at(body.span))
            .collect()
    })
}

fn uses_of(node: &SyntaxNode, name: &str) -> usize {
    leaves(node)
        .into_iter()
        .filter(|l| l.kind == IDENTIFIER && leaf_text(l) == name)
        .count()
}

/// A `catch` parameter that its block never reads.
pub fn unused_catch_parameter() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "catchClause")
            .into_iter()
            .map(|v| v.node)
            .filter_map(|catch| {
                let parameter = kid(catch, "identifier")?;
                let name = text(parameter);
                (name != UNNAMED && uses_of(catch, &name) == 1).then(|| Hit::at(parameter.span))
            })
            .collect()
    })
}

/// A `try` resource that nothing in the statement reads.
pub fn unused_try_resource() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for statement in visits(root, &|k| k == STATEMENT).into_iter().map(|v| v.node) {
            if !has(statement, "'try'") {
                continue;
            }
            let Some(specification) = kid(statement, "resourceSpecification") else {
                continue;
            };
            hits.extend(
                all_descendants(specification)
                    .into_iter()
                    .filter(|n| n.kind == "resource")
                    .filter_map(|resource| kid(resource, "variableDeclaratorId"))
                    .filter(|declared| {
                        let name = text(declared);
                        name != UNNAMED && uses_of(statement, &name) == 1
                    })
                    .map(|declared| Hit::at(declared.span)),
            );
        }
        hits
    })
}

fn declared_names(node: &SyntaxNode, out: &mut Vec<String>) {
    for child in &node.children {
        match child.kind.as_str() {
            "typeType" => {}
            "identifier" => out.push(text(child)),
            _ => declared_names(child, out),
        }
    }
}

/// A lambda parameter that the lambda never reads.
pub fn unused_lambda_parameter() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for lambda in visits(root, &|k| k == "lambdaExpression").into_iter().map(|v| v.node) {
            let Some(parameters) = kid(lambda, "lambdaParameters") else {
                continue;
            };
            let mut names = Vec::new();
            declared_names(parameters, &mut names);
            hits.extend(
                names
                    .into_iter()
                    .filter(|name| name != UNNAMED && uses_of(lambda, name) == 1)
                    .map(|_| Hit::at(parameters.span)),
            );
        }
        hits
    })
}

/// A record pattern that spells out the type arguments of its record.
pub fn record_pattern_type_arguments() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "pattern")
            .into_iter()
            .map(|v| v.node)
            .filter(|p| has(p, "'('"))
            .filter(|p| {
                kid(p, "typeType")
                    .is_some_and(|t| all_descendants(t).iter().any(|d| d.kind == "typeArguments"))
            })
            .map(|p| Hit::at(p.span))
            .collect()
    })
}
