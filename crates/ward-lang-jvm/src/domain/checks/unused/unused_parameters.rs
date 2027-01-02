//! Catch parameters, resources and lambda parameters that are never read.
use crate::domain::checks::node_readers::{has};
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const STATEMENT: &str = "statement";

const IDENTIFIER: &str = "IDENTIFIER";

const UNNAMED: &str = "_";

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
