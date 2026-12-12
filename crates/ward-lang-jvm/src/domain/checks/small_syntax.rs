//! Small checks over blocks and methods: ignored `putIfAbsent`, overridable security checks, static calls through instances.
use super::jnodes::{Member, holder_modifiers, kid, kids, members_of, name};
use super::members;
use super::support::{FindBoxed, Hit, TypedHitFind, all_descendants};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

fn used_after(later: &[&ward_analysis_api::domain::ir::SyntaxNode], variable: &str) -> bool {
    later
        .iter()
        .flat_map(|statement| all_descendants(statement))
        .any(|node| node.kind == "identifier" && text(node) == variable)
}

/// A `putIfAbsent` whose value is read afterwards as if it had been stored.
pub fn put_if_absent_ignored() -> FindBoxed {
    let put = regex("^[\\w.]+\\.putIfAbsent\\(.*,(\\w+)\\);$");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "block") {
            let statements = kids(visit.node, "blockStatement");
            for (index, statement) in statements.iter().enumerate() {
                let Some(found) = put.captures(&text(statement)) else {
                    continue;
                };
                let variable = found.text(1);
                if used_after(&statements[index + 1..], variable) {
                    hits.push(Hit::with(statement.span, variable.to_owned()));
                }
            }
        }
        hits
    })
}

fn overridable(member: &Member<'_>) -> bool {
    !holder_modifiers(member.holder)
        .iter()
        .any(|m| ["private", "final", "static"].contains(&m.as_str()))
}

/// Whether an expression below `holder` starts with the call; the same words in a string or a comment
/// are no expression of that shape.
fn calls_a_check(holder: &ward_analysis_api::domain::ir::SyntaxNode, check: &JavaRegex) -> bool {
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
            if super::jnodes::modifiers(&visit)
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

/// What `static-qualified-using-expression` reads.
#[must_use]
pub fn static_qualified_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call, FactKind::Type])
}

/// A static method called through an expression instead of its type.
pub fn static_qualified_using_expression() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let call = visit.node;
                let target = types.call_target(&call.span).filter(|t| t.is_static)?;
                let first = call.children.first().filter(|c| c.kind == "expression")?;
                kid(call, "methodCall")?;
                types.type_of(&first.span)?;
                Some(Hit::with(call.span, target.name.clone()))
            })
            .collect()
    })
}
