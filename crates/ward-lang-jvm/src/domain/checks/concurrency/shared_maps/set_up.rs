//! A map that is filled only while its owner is being set up: every write holds one lock and comes
//! after a check of a flag of the object that refuses it once set up, so the reads that hold no lock
//! run once nothing writes.
use crate::domain::checks::bindings::{plain_name, unwrapped};
use crate::domain::checks::jnodes::{kid, kids, name};
use crate::domain::checks::finder_checks::{all_descendants, descendants};
use super::{Access, Subject, locks};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

pub(super) fn only(accesses: &[&Access<'_>], subject: &Subject<'_>) -> bool {
    let writes: Vec<&Access<'_>> = accesses.iter().copied().filter(|access| access.write).collect();
    locks::share_a_lock(&writes, subject) && writes.iter().all(|write| refused_late(write, subject))
}

/// The words that name the flag of a holder that is closing, which may still be read then.
const CLOSING: [&str; 8] = ["clos", "stop", "shut", "destroy", "dispos", "terminat", "cancel", "releas"];

/// Whether a statement before the write, in a block around it, is an `if` that throws on a flag of
/// the object.
fn refused_late(write: &Access<'_>, subject: &Subject<'_>) -> bool {
    let ancestors = &write.visit.ancestors;
    let locals: Vec<String> = ancestors
        .iter()
        .filter(|a| a.kind == "methodDeclaration")
        .flat_map(|method| descendants(method, "variableDeclaratorId"))
        .map(name)
        .collect();
    let flags: Vec<String> = flags(subject).into_iter().filter(|flag| !locals.contains(flag)).collect();
    ancestors.iter().enumerate().filter(|(_, a)| a.kind == "block").any(|(at, block)| {
        let inside = ancestors.get(at + 1).copied();
        block
            .children
            .iter()
            .take_while(|statement| !inside.is_some_and(|inside| std::ptr::eq(*statement, inside)))
            .any(|statement| refuses(statement, &flags))
    })
}

/// The fields of the class of the map and of those around it, without the map and the flags of a
/// holder that closes.
fn flags(subject: &Subject<'_>) -> Vec<String> {
    subject
        .bodies
        .iter()
        .flat_map(|body| kids(body, "classBodyDeclaration"))
        .filter_map(|member| kid(member, "memberDeclaration").and_then(|m| kid(m, "fieldDeclaration")))
        .flat_map(|field| descendants(field, "variableDeclaratorId"))
        .map(name)
        .filter(|field| !subject.names.contains(field) && !CLOSING.iter().any(|word| field.to_ascii_lowercase().contains(word)))
        .collect()
}

/// The getters of a flag that says the holder is set up, which a superclass may declare.
const SET_UP: [&str; 6] = ["isStarted", "isInitialized", "isInitialised", "isFrozen", "isSealed", "isBuilt"];

/// Whether the condition is one of [`SET_UP`], called on the object itself without arguments.
fn asks_set_up(condition: &SyntaxNode) -> bool {
    let written = text(condition);
    let written = written.strip_prefix("this.").unwrap_or(&written);
    written.strip_suffix("()").is_some_and(|called| SET_UP.contains(&called))
}

/// `if (flag) throw ...`: the condition is one flag as it is, neither negated nor compared.
fn refuses(statement: &SyntaxNode, flags: &[String]) -> bool {
    let Some(statement) = kid(statement, "statement") else { return false };
    let is_if = statement.children.first().is_some_and(|c| c.kind == "'if'");
    let condition = statement.children.iter().find(|c| matches!(c.kind.as_str(), "expression" | "parExpression"));
    let condition = condition.map(|c| kid(c, "expression").filter(|_| c.kind == "parExpression").unwrap_or(c));
    let flag = condition.and_then(|c| plain_name(unwrapped(c)).or_else(|| text(c).strip_prefix("this.").map(str::to_owned)));
    let refused = flag.is_some_and(|flag| flags.contains(&flag)) || condition.is_some_and(asks_set_up);
    is_if && refused && all_descendants(statement).into_iter().any(|n| n.kind == "'throw'")
}
