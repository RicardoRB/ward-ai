//! The last parameter of a method and assertions on parameters.
use crate::domain::checks::node_readers::declares_modifier;
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::annotations_of;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{spaced_text, text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const STATEMENT: &str = "statement";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn is_main(parameters: &SyntaxNode, owner: Option<&SyntaxNode>) -> bool {
    let named = owner.is_some_and(|m| {
        m.kind == members::METHOD
            && m.children
                .iter()
                .any(|c| c.kind == "identifier" && text(c) == "main")
    });
    named && all_descendants(parameters).iter().all(|n| n.kind != "','")
}

/// The last parameter of a method that is an array and could be varargs.
pub fn array_last_parameter() -> FindBoxed {
    let array = pattern("(?<!byte)\\[\\]\\w+$");
    Box::new(move |root, _| {
        visits(root, &|k| k == "formalParameters")
            .into_iter()
            .filter_map(|visit| {
                let last = all_descendants(visit.node)
                    .into_iter()
                    .rfind(|n| n.kind == "formalParameter")?;
                let owner = visit.parent();
                let overrides = visit
                    .ancestors
                    .iter()
                    .rev()
                    .find(|a| a.kind == "classBodyDeclaration")
                    .is_some_and(|holder| annotations_of(holder).contains("Override"));
                (array.is_match(&text(last)) && !is_main(visit.node, owner) && !overrides)
                    .then(|| Hit::with(last.span, spaced_text(last).replace(" [ ]", "[]")))
            })
            .collect()
    })
}

const ASSERT: &str = "'assert'";

fn parameter_names(callable: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(callable)
        .into_iter()
        .filter(|n| n.kind == "formalParameter")
        .flat_map(|p| kids(p, "variableDeclaratorId"))
        .map(text)
        .collect()
}

/// An `assert` in a public or protected method that reads one of its parameters.
pub fn assert_on_parameter() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .filter(|v| v.node.children.len() > 1 && v.node.children[0].kind == ASSERT)
            .filter(|v| {
                declares_modifier(&v.ancestors, "public")
                    || declares_modifier(&v.ancestors, "protected")
            })
            .filter(|v| {
                let callable = v
                    .ancestors
                    .iter()
                    .rfind(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR);
                callable.is_some_and(|callable| {
                    let names = parameter_names(callable);
                    all_descendants(&v.node.children[1])
                        .iter()
                        .any(|n| n.kind == "identifier" && names.contains(&text(n)))
                })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
