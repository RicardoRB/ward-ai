//! The modifiers of a declaration node, which a frontend keeps in wrapper nodes around it.
use super::walk::{COMMENT_KIND, Visit, leaf_text, leaves};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The texts of the tokens that precede `visit`'s node inside its outermost modifier wrapper, then
/// the modifiers that open the node itself.
#[must_use]
pub fn modifiers(visit: &Visit<'_>, kinds: &BTreeSet<String>) -> Vec<String> {
    let chain = visit.chain();
    let outer = outer_index(&chain, visit.node, kinds);
    let start = visit.node.span.start_offset();
    let mut texts: Vec<String> = leaves(chain[outer])
        .into_iter()
        .take_while(|leaf| leaf.span.start_offset() < start)
        .map(|leaf| leaf_text(leaf).to_owned())
        .collect();
    texts.extend(leading(visit.node, kinds));
    texts
}

/// The highest non-root ancestor whose tokens before the node are all modifiers.
fn outer_index(chain: &[&SyntaxNode], node: &SyntaxNode, kinds: &BTreeSet<String>) -> usize {
    let mut index = usize::from(chain.len() > 1);
    while index + 1 < chain.len() && !only_modifiers_before(chain[index], node, false, kinds) {
        index += 1;
    }
    index
}

/// The texts of the modifier children that open `node`; only the leading run counts.
fn leading(node: &SyntaxNode, kinds: &BTreeSet<String>) -> Vec<String> {
    node.children
        .iter()
        .take_while(|child| kinds.contains(child.kind.as_str()))
        .flat_map(|child| leaves(child))
        .map(|leaf| leaf_text(leaf).to_owned())
        .collect()
}

/// Whether each token of `candidate` before `node` is a modifier token.
#[must_use]
pub fn only_modifiers_before(
    candidate: &SyntaxNode,
    node: &SyntaxNode,
    in_modifier: bool,
    kinds: &BTreeSet<String>,
) -> bool {
    let inside = in_modifier || kinds.contains(candidate.kind.as_str());
    if !candidate.children.is_empty() {
        return candidate
            .children
            .iter()
            .all(|child| only_modifiers_before(child, node, inside, kinds));
    }
    if !candidate.fields.contains_key("text") || candidate.kind == COMMENT_KIND {
        return true;
    }
    inside || candidate.span.start_offset() >= node.span.start_offset()
}

/// The siblings before the outermost modifier wrapper of `visit`'s node, nearest first, as
/// `Declaration.previousSiblings` lists them.
#[must_use]
pub fn previous_siblings<'a>(visit: &Visit<'a>, kinds: &BTreeSet<String>) -> Vec<&'a SyntaxNode> {
    let chain = visit.chain();
    let outer = outer_index(&chain, visit.node, kinds);
    let Some(parent) = outer.checked_sub(1).and_then(|index| chain.get(index)) else {
        return Vec::new();
    };
    let mut before: Vec<&SyntaxNode> = parent.children.iter().take_while(|child| *child != chain[outer]).collect();
    before.reverse();
    before
}

/// The sibling just before the outermost modifier wrapper of `visit`'s node, as
/// `Declaration.previousSibling` finds it.
#[must_use]
pub fn previous_sibling<'a>(visit: &Visit<'a>, kinds: &BTreeSet<String>) -> Option<&'a SyntaxNode> {
    let chain = visit.chain();
    let outer = outer_index(&chain, visit.node, kinds);
    let parent = chain.get(outer.checked_sub(1)?)?;
    let index = parent.children.iter().skip(1).position(|child| child == chain[outer])?;
    parent.children.get(index)
}
