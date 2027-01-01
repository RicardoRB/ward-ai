//! A builder that is given the in-memory test server listens on no network, so no browser can frame
//! what it serves.

use super::chain::{Chain, Link, sole_chain};
use super::creates_builder;
use crate::domain::syntax::{child, children, sole_descendant, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The calls whose lambda configures the web host of a builder.
const HOST_CONFIGURATION: [&str; 2] = ["ConfigureWebHost", "ConfigureWebHostDefaults"];

/// Whether every builder the file creates is given the test server in a way that always runs.
pub fn every_builder(root: &SyntaxNode) -> bool {
    let (mut created, mut given) = (0, 0);
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        created += usize::from(creates(node));
        given += usize::from(chain_gives_its_builder(node)) + local_builders_given(node);
        pending.extend(&node.children);
    }
    created > 0 && given >= created
}

fn creates(node: &SyntaxNode) -> bool {
    node.kind == "primary_expression" && node.children.len() >= 2 && creates_builder(node)
}

/// Whether `node` is a whole chain that creates a builder and gives it the server itself.
fn chain_gives_its_builder(node: &SyntaxNode) -> bool {
    node.kind == "expression" && sole_chain(node).is_some_and(|chain| creation_end(&chain).is_some_and(|after| gives(&chain, after)))
}

/// The link after the call that creates a builder in `chain`.
fn creation_end(chain: &Chain) -> Option<usize> {
    let factory = chain.calls().find(|(_, method, _)| matches!(method.as_str(), "CreateBuilder" | "CreateDefaultBuilder"));
    factory.map(|(at, _, _)| at + 1)
}

/// Whether the chain, from link `from` on and before it builds, gives its builder the server.
fn gives(chain: &Chain, from: usize) -> bool {
    for (at, link) in chain.links.iter().enumerate().skip(from) {
        match link {
            Link::Member(name, _) if !matches!(chain.links.get(at + 1), Some(Link::Call(_))) && !matches!(name.as_str(), "WebHost" | "Host") => return false,
            Link::Call(arguments) => match chain.called(at).as_deref() {
                Some("UseTestServer") => return true,
                Some("Build") => return false,
                Some(method) if HOST_CONFIGURATION.contains(&method) && arguments.iter().any(|a| lambda_gives(a)) => return true,
                _ => {}
            },
            _ => {}
        }
    }
    false
}

/// Whether the host configuration lambda gives the server to its parameter.
fn lambda_gives(argument: &SyntaxNode) -> bool {
    let Some(lambda) = sole_descendant(argument, "lambda_expression") else { return false };
    let Some(parameter) = child(lambda, "anonymous_function_signature").map(text) else { return false };
    let Some(body) = child(lambda, "anonymous_function_body") else { return false };
    match child(body, "block").and_then(|b| child(b, "statement_list")) {
        Some(list) => given_later(&children(list, "statement").collect::<Vec<_>>(), &parameter),
        None => child(body, "expression").is_some_and(|e| is_given(e, &parameter)),
    }
}

/// Whether `expression` is a chain on `name` that gives it the server.
fn is_given(expression: &SyntaxNode, name: &str) -> bool {
    sole_chain(expression).is_some_and(|chain| chain.root_name().as_deref() == Some(name) && gives(&chain, 0))
}

/// Whether one of the statements gives `name` the server, with no way out before it.
fn given_later(statements: &[&SyntaxNode], name: &str) -> bool {
    for statement in statements {
        if statement_expression(statement).is_some_and(|e| is_given(e, name)) {
            return true;
        }
        if leaves(statement) {
            break;
        }
    }
    false
}

/// The expression of a statement that only evaluates one.
fn statement_expression(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let evaluated = child(child(statement, "embedded_statement")?, "expression_statement")?;
    child(child(evaluated, "statement_expression")?, "expression")
}

/// Whether a statement may return or jump past the ones after it.
fn leaves(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "return_statement" | "goto_statement" => true,
        "lambda_expression" | "local_function_declaration" => false,
        _ => node.children.iter().any(leaves),
    }
}

/// The builders declared by a statement of `node` and given the server by a later one.
fn local_builders_given(node: &SyntaxNode) -> usize {
    let statements: Vec<&SyntaxNode> = match node.kind.as_str() {
        "statement_list" => children(node, "statement").collect(),
        "compilation_unit" => children(node, "namespace_member_declaration").filter_map(|m| child(child(m, "global_statement")?, "statement")).collect(),
        _ => return 0,
    };
    let given = |at: usize| declared_builder(statements[at]).is_some_and(|name| given_later(&statements[at + 1..], &name));
    (0..statements.len()).filter(|at| given(*at)).count()
}

/// The local a statement declares as a new builder that its own chain does not give the server.
fn declared_builder(statement: &SyntaxNode) -> Option<String> {
    let declaration = child(child(statement, "declaration_statement")?, "local_variable_declaration")?;
    let declarator = child(declaration, "local_variable_declarator")?;
    let value = child(child(declarator, "local_variable_initializer")?, "expression")?;
    let chain = sole_chain(value)?;
    let after = creation_end(&chain)?;
    let built = chain.calls().any(|(_, method, _)| method == "Build");
    (!built && !gives(&chain, after)).then(|| child(declarator, "identifier").map(text))?
}
