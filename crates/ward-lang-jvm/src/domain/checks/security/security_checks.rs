//! Security checks that a subclass can override.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{Member, holder_modifiers, members_of, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::{text, visits};

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn overridable(member: &Member<'_>) -> bool {
    !holder_modifiers(member.holder)
        .iter()
        .any(|m| ["private", "final", "static"].contains(&m.as_str()))
}

/// Whether an expression below `holder` starts with the call; the same words in a string or a comment
/// are no expression of that shape.
fn calls_a_check(holder: &ward_analysis_api::domain::ir::SyntaxNode, check: &Builtin) -> bool {
    all_descendants(holder)
        .into_iter()
        .any(|node| node.kind == "expression" && check.is_match(&text(node)))
}

/// A security check in a method of a non-final class that a subclass can override.
pub fn overridable_security_check() -> FindBoxed {
    let check = regex(
        "^(?:System\\.getSecurityManager\\(\\)\\.check\\w+\\(|AccessController\\.checkPermission\\()",
    );
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            if crate::domain::checks::jnodes::modifiers(&visit)
                .iter()
                .any(|m| m == "final")
            {
                continue;
            }
            hits.extend(
                members_of(visit.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::METHOD && overridable(m))
                    .filter(|m| calls_a_check(m.holder, &check))
                    .map(|m| Hit::with(m.holder.span, name(m.node))),
            );
        }
        hits
    })
}
