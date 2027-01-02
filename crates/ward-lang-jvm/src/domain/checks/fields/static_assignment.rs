//! Constructors that assign static fields.
use crate::domain::checks::jnodes::{field_names, members_of, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn written_modifiers(holder: &SyntaxNode) -> Vec<String> {
    holder
        .children
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier"))
        .map(text)
        .collect()
}

/// An assignment in a constructor to a static field that is not final.
pub fn assignment_to_non_final_static() -> FindBoxed {
    let target = pattern("^(?:(\\w+)\\.)?(\\w+)(?:[-+*/%&|^]|<<|>>>?)?=(?!=)");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .flat_map(|v| {
                let all = members_of(v.node);
                let statics: BTreeSet<String> = all
                    .iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .filter(|m| {
                        let modifiers = written_modifiers(m.holder);
                        modifiers.iter().any(|w| w == "static")
                            && !modifiers.iter().any(|w| w == "final")
                    })
                    .flat_map(|m| field_names(m.node))
                    .collect();
                let class_name = name(v.node);
                all.iter()
                    .filter(|m| m.node.kind == members::CONSTRUCTOR)
                    .flat_map(|m| visits(m.node, &|k| k == "expression"))
                    .filter_map(|visit| {
                        let found = target.captures(&text(visit.node))?;
                        let field = found.text(2).to_owned();
                        let qualifier = found.text(1);
                        (statics.contains(&field)
                            && (qualifier.is_empty() || qualifier == class_name))
                            .then(|| Hit::with(visit.node.span, field))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}
