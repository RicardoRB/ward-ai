//! Locals declared before an early exit that does not use them.
use crate::domain::checks::jnodes::{kid, kids, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use crate::domain::checks::written_names::names_word;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, visits};
use ward_analysis_engine::domain::regex::Builtin;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn is_impure(node: &SyntaxNode) -> bool {
    all_descendants(node)
        .iter()
        .any(|n| n.kind == "arguments" || n.kind == "'new'")
}

fn leaf_tokens(statement: &SyntaxNode) -> String {
    leaves(statement)
        .into_iter()
        .map(leaf_text)
        .filter(|t| !t.starts_with('"'))
        .fold(String::new(), |mut out, t| {
            out.push(' ');
            out.push_str(t);
            out
        })
}

/// The tokens of a statement that run when it runs: a lambda body only runs when something calls it.
fn executed_tokens(statement: &SyntaxNode) -> String {
    fn collect(node: &SyntaxNode, out: &mut String) {
        if node.kind == "lambdaExpression" {
            return;
        }
        if node.children.is_empty() {
            if !leaf_text(node).starts_with('"') {
                out.push(' ');
                out.push_str(leaf_text(node));
            }
            return;
        }
        node.children.iter().for_each(|child| collect(child, out));
    }
    let mut out = String::new();
    collect(statement, &mut out);
    out
}

fn exit_before_use(
    following: &[&SyntaxNode],
    name: &str,
    exit: &Builtin,
    throw: &Builtin,
) -> bool {
    let mut exited = false;
    for statement in following {
        let written = leaf_tokens(statement);
        if names_word(&written, name) {
            return exited;
        }
        if is_impure(statement) && !throw.is_match(&written) {
            return false;
        }
        exited = exited || exit.is_match(&executed_tokens(statement));
    }
    false
}

/// A local declared before an early return or throw that does not use it.
pub fn premature_declaration() -> FindBoxed {
    let exit = pattern("(?:^|[^\\w$])(?:return|throw)(?![\\w$])");
    let throw = pattern("(?:^|[^\\w$])throw(?![\\w$])");
    Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "block") {
            let statements = kids(visit.node, "blockStatement");
            for (index, statement) in statements.iter().enumerate() {
                let Some(declaration) = kid(statement, "localVariableDeclaration") else {
                    continue;
                };
                let inside = all_descendants(declaration);
                let declarators: Vec<&&SyntaxNode> = inside
                    .iter()
                    .filter(|n| n.kind == "variableDeclarator")
                    .collect();
                let [declarator] = declarators.as_slice() else {
                    continue;
                };
                if is_impure(declarator) {
                    continue;
                }
                let variable = all_descendants(declarator)
                    .first()
                    .map(|n| name(n))
                    .unwrap_or_default();
                if exit_before_use(&statements[index + 1..], &variable, &exit, &throw) {
                    found.push(Hit::with(declaration.span, variable));
                }
            }
        }
        found
    })
}
