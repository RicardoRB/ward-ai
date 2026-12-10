//! A getter that is not synchronized while the setter of the same field is.
use super::jnodes::{Member, field_names, holder_modifiers, kid, members_of, name};
use super::jsyntax::{assignment_target, assignments};
use super::members;
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const CLASS: &str = "classDeclaration";
const SYNCHRONIZED: &str = "synchronized";

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

fn has(member: &Member<'_>, modifier: &str) -> bool {
    holder_modifiers(member.holder)
        .iter()
        .any(|m| m == modifier)
}

fn methods(class: &SyntaxNode) -> Vec<Member<'_>> {
    members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::METHOD)
        .collect()
}

fn takes_nothing(method: &SyntaxNode) -> bool {
    kid(method, "formalParameters").is_none_or(|list| {
        !all_descendants(list)
            .into_iter()
            .any(|n| n.kind == "formalParameter" || n.kind == "receiverParameter")
    })
}

fn returned(method: &SyntaxNode) -> Option<String> {
    let body = text(kid(method, "methodBody")?);
    let pattern = regex("^\\{return(?:this\\.)?(\\w+);\\}$");
    pattern
        .captures(&body)
        .and_then(|c| c.get(1).map(str::to_owned))
}

fn plain_field(class: &SyntaxNode, field: &str) -> bool {
    members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::FIELD && field_names(m.node).iter().any(|n| n == field))
        .any(|m| !has(&m, "volatile") && !has(&m, "final"))
}

fn writes_field(setter: &SyntaxNode, field: &str) -> bool {
    assignments(setter).into_iter().any(|a| {
        let target = assignment_target(a);
        target == field || target == format!("this.{field}")
    })
}

fn guarded_field(class: &SyntaxNode, getter: &Member<'_>) -> Option<String> {
    let method_name = name(getter.node);
    let named = regex("^(?:get|is)([A-Z]\\w*)$").captures(&method_name)?;
    let field = returned(getter.node)?;
    if has(getter, SYNCHRONIZED) || !takes_nothing(getter.node) || !plain_field(class, &field) {
        return None;
    }
    let setter = format!("set{}", named.get(1)?);
    methods(class)
        .iter()
        .any(|m| has(m, SYNCHRONIZED) && name(m.node) == setter && writes_field(m.node, &field))
        .then_some(field)
}

/// A getter left unsynchronized next to a synchronized setter of the same field.
pub fn sync_set_unsync_get() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            for getter in methods(visit.node) {
                if let Some(field) = guarded_field(visit.node, &getter) {
                    hits.push(Hit::with(getter.holder.span, field));
                }
            }
        }
        hits
    })
}
