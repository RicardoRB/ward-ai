//! String literals repeated beside a constant that holds them.
use crate::domain::checks::jnodes::{holder_modifiers, kid, members_of};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn constant_value(declarator: &SyntaxNode) -> Option<(String, String)> {
    let written = text(declarator);
    let equals = written.find('=')?;
    let value = &written[equals + 1..];
    let quoted = value.starts_with('"')
        && value.ends_with('"')
        && value.len() > 2
        && value[1..].find('"') == Some(value.len() - 2);
    quoted.then(|| (value.to_owned(), written[..equals].to_owned()))
}

/// A string literal repeated in a class that already holds it as a constant.
pub fn deduplicate_constants() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|class| {
                let mut constants: BTreeMap<String, String> = BTreeMap::new();
                let mut initializers: Vec<*const SyntaxNode> = Vec::new();
                for member in members_of(class.node)
                    .iter()
                    .filter(|m| m.node.kind == members::FIELD)
                {
                    let modifiers = holder_modifiers(member.holder);
                    let string_typed =
                        kid(member.node, "typeType").is_some_and(|t| text(t).ends_with("String"));
                    if !(modifiers.iter().any(|w| w == "static")
                        && modifiers.iter().any(|w| w == "final")
                        && string_typed)
                    {
                        continue;
                    }
                    for declarator in all_descendants(member.node)
                        .into_iter()
                        .filter(|n| n.kind == "variableDeclarator")
                    {
                        if let Some((value, constant)) = constant_value(declarator) {
                            constants.entry(value).or_insert(constant);
                            initializers.extend(
                                all_descendants(declarator)
                                    .into_iter()
                                    .filter(|n| n.kind == "expression")
                                    .map(std::ptr::from_ref),
                            );
                        }
                    }
                }
                visits(class.node, &|k| k == "expression")
                    .into_iter()
                    .filter(|v| {
                        constants.contains_key(&text(v.node))
                            && !initializers.contains(&std::ptr::from_ref(v.node))
                    })
                    .filter(|v| v.ancestors.iter().all(|a| a.kind != "annotation"))
                    .map(|v| Hit::with(v.node.span, constants[&text(v.node)].clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}
