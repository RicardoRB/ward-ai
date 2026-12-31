//! `swift-redundant-self`: an explicit `self.` that Swift does not need.
use super::trees::{child, descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use std::collections::BTreeSet;

const POSTFIX: &str = "postfix_expression";
const CLOSURE: &str = "closure_expression";
const IDENTIFIER: &str = "Identifier";

/// A `self.name` read or write in the body of a function, outside every closure, where nothing the
/// function declares or reads bare is also called `name`: the member would be found without `self.`.
/// A closure is left out because a class needs the explicit `self` in an escaping one, and any
/// other use of the name in the function (a parameter, a local, a bare read) might be what the
/// explicit `self.` tells apart from.
#[must_use]
pub fn redundant_self(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for function in descendants(root, "function_declaration") {
        // After `guard let self` in an Optional extension, `self` is the unwrapped value.
        let mut rebound = Vec::new();
        rebindings(function, function.span.end_offset(), &mut rebound);
        let mut bare = BTreeSet::new();
        bare_names(function, &mut bare);
        let mut explicit = Vec::new();
        explicit_members(function, &bare, &mut explicit);
        explicit.retain(|owner| !rebound.iter().any(|(from, to)| (*from..*to).contains(&owner.start_offset())));
        found.append(&mut explicit);
    }
    found.sort_by_key(Span::start_offset);
    found.dedup();
    found
}

/// The parts of a function where `self` names what a binding gave it: the block of an `if` or
/// `while` that binds it, and what follows a `guard` in the block around it.
fn rebindings(node: &SyntaxNode, block_end: usize, found: &mut Vec<(usize, usize)>) {
    let block_end = if node.kind == "code_block" { node.span.end_offset() } else { block_end };
    match node.kind.as_str() {
        CLOSURE => return,
        "if_statement" | "while_statement" if binds_self(node) => {
            found.extend(child(node, "code_block").map(|block| (block.span.start_offset(), block.span.end_offset())));
        }
        "guard_statement" if binds_self(node) => found.push((node.span.end_offset(), block_end)),
        _ => {}
    }
    node.children.iter().for_each(|part| rebindings(part, block_end, found));
}

/// Whether the conditions of a statement bind `self`.
fn binds_self(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        CLOSURE | "code_block" | "else_clause" => false,
        "optional_binding_condition" => child(node, "pattern").is_some_and(|pattern| leaves(pattern).iter().any(|leaf| token(leaf) == Some("self"))),
        _ => node.children.iter().any(binds_self),
    }
}

/// The member of a `self.member` chain: the self expression and the member token.
fn self_member(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    if node.kind != POSTFIX {
        return None;
    }
    let [owner, dot, member] = node.children.as_slice() else { return None };
    let is_self = owner.kind == POSTFIX
        && child(owner, "primary_expression").is_some_and(|primary| child(primary, "self_expression").is_some())
        && leaves(owner).iter().any(|leaf| token(leaf) == Some("self"));
    let named = child(member, IDENTIFIER).or_else(|| (member.kind == IDENTIFIER).then_some(member));
    (is_self && token(dot) == Some(".")).then_some(()).and(named).map(|member| (owner, member))
}

/// The names the function uses on their own: every identifier that is not the member of a `.`.
fn bare_names(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    if node.kind == POSTFIX
        && let [owner, dot, _] = node.children.as_slice()
        && token(dot) == Some(".")
    {
        return bare_names(owner, names);
    }
    if node.kind == IDENTIFIER
        && let Some(text) = token(node)
    {
        names.insert(text.to_owned());
    }
    node.children.iter().for_each(|part| bare_names(part, names));
}

fn explicit_members(node: &SyntaxNode, bare: &BTreeSet<String>, found: &mut Vec<Span>) {
    if node.kind == CLOSURE {
        return;
    }
    if let Some((owner, member)) = self_member(node)
        && token(member).is_some_and(|name| !bare.contains(name))
    {
        found.push(owner.span);
    }
    node.children.iter().for_each(|part| explicit_members(part, bare, found));
}
