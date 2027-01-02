//! An assignment to a bare name that is both a parameter of the method and an instance field of
//! the class: the parameter is assigned and the field is not, unless the name is written `this.name`.
use crate::domain::tree_shapes::ASSIGNMENT_PARTS;
use crate::domain::checks::jnodes::{field_names, holder_modifiers, kid, kids, members_of};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const CALLABLES: [&str; 2] = ["methodDeclaration", "constructorDeclaration"];

fn instance_fields(declaration: &SyntaxNode) -> BTreeSet<String> {
    members_of(declaration)
        .into_iter()
        .filter(|m| m.node.kind == "fieldDeclaration" && !holder_modifiers(m.holder).iter().any(|w| w == "static"))
        .flat_map(|m| field_names(m.node))
        .collect()
}

fn parameters(callable: &SyntaxNode) -> BTreeSet<String> {
    kid(callable, "formalParameters")
        .map(|list| kids(list, "formalParameter").into_iter().filter_map(|p| kid(p, "variableDeclaratorId").map(text)).collect())
        .unwrap_or_default()
}

/// The bare names that are the target of a `=` in `node`, not looking inside a nested class.
fn assigned<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, String)>) {
    for child in &node.children {
        if child.kind == "classBody" {
            continue;
        }
        if child.kind == "expression" && child.children.len() == ASSIGNMENT_PARTS && child.children[1].kind == "'='" {
            let target = &child.children[0];
            if target.children.len() == 1 && let Some(identifier) = kid(&target.children[0], "identifier") {
                found.push((target, text(identifier)));
            }
        }
        assigned(child, found);
    }
}

fn static_callable(holder_words: &[String]) -> bool {
    holder_words.iter().any(|w| w == "static")
}

/// A parameter assigned by its bare name, where the class has an instance field of that name.
pub fn require_this() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for declaration in all_types(root) {
            let fields = instance_fields(declaration);
            for member in members_of(declaration).into_iter().filter(|m| CALLABLES.contains(&m.node.kind.as_str())) {
                if static_callable(&holder_modifiers(member.holder)) {
                    continue;
                }
                let hiding: BTreeSet<String> = parameters(member.node).intersection(&fields).cloned().collect();
                let mut targets = Vec::new();
                assigned(member.node, &mut targets);
                hits.extend(targets.into_iter().filter(|(_, n)| hiding.contains(n)).map(|(t, n)| Hit::with(t.span, n)));
            }
        }
        hits
    })
}

fn all_types(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    ward_analysis_engine::domain::check::visits(root, &|k| k == "classDeclaration")
        .into_iter()
        .map(|v| v.node)
        .collect()
}
