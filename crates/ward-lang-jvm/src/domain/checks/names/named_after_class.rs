//! Fields and methods named like their class.
use crate::domain::checks::jnodes::{Member, field_names, members_of, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

/// A field named like its class, whatever the case.
pub fn field_named_after_class() -> FindBoxed {
    members_named_after_class(
        |m| {
            if m.node.kind == members::FIELD {
                field_names(m.node)
            } else {
                Vec::new()
            }
        },
        |member, class_name| member.eq_ignore_ascii_case(class_name),
    )
}

/// A method named exactly like its class.
pub fn method_named_after_class() -> FindBoxed {
    members_named_after_class(
        |m| {
            if m.node.kind == members::METHOD {
                vec![name(m.node)]
            } else {
                Vec::new()
            }
        },
        |member, class_name| member == class_name,
    )
}

/// The members `select` names in each class, kept when `same` says the name is the class's.
fn members_named_after_class(
    select: fn(&Member<'_>) -> Vec<String>,
    same: fn(&str, &str) -> bool,
) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|v| {
                let class_name = name(v.node);
                members_of(v.node)
                    .into_iter()
                    .flat_map(|m| {
                        let names = select(&m);
                        names.into_iter().map(move |n| (m.node, n))
                    })
                    .filter(|(_, n)| same(n, &class_name))
                    .map(|(node, n)| Hit::with(node.span, n))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}
