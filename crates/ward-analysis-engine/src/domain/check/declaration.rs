//! The modifiers of a declaration node, which a frontend keeps in wrapper nodes around it.
use super::walk::{COMMENT_KIND, Visit, is_token, leaf_text, leaves};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The texts of the tokens that precede `visit`'s node inside its outermost modifier wrapper, then
/// the modifiers that open the node itself.
#[must_use]
pub fn modifiers(visit: &Visit<'_>, kinds: &BTreeSet<String>) -> Vec<String> {
    let chain = visit.chain();
    let outer = outer_index(&chain, visit.node, kinds);
    let mut texts = Vec::new();
    texts_before(chain[outer], visit.node.span.start_offset(), &mut texts);
    texts.extend(leading(visit.node, kinds));
    texts
}

/// Adds the texts of the tokens below `node` that start before `end`. A child that starts at `end` or later is not
/// walked: a grammar whose statement list nests holds the rest of the file there.
fn texts_before(node: &SyntaxNode, end: usize, texts: &mut Vec<String>) {
    if node.span.start_offset() >= end {
        return;
    }
    if is_token(node) {
        texts.push(leaf_text(node).to_owned());
    }
    node.children.iter().for_each(|child| texts_before(child, end, texts));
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

/// Whether each token of `candidate` before `node` is a modifier token. What starts with `node` or after it is not
/// walked.
#[must_use]
pub fn only_modifiers_before(
    candidate: &SyntaxNode,
    node: &SyntaxNode,
    in_modifier: bool,
    kinds: &BTreeSet<String>,
) -> bool {
    if candidate.span.start_offset() >= node.span.start_offset() {
        return true;
    }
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
    inside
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
    let mut before: Vec<&SyntaxNode> = parent.children.iter().take_while(|child| !std::ptr::eq(*child, chain[outer])).collect();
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
    let index = parent.children.iter().skip(1).position(|child| std::ptr::eq(child, chain[outer]))?;
    parent.children.get(index)
}

#[cfg(test)]
mod tests {
    use super::super::walk::{Visit, visits};
    use super::{modifiers, only_modifiers_before, previous_sibling, previous_siblings};
    use std::collections::BTreeSet;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};

    fn span(start: usize, end: usize) -> Span {
        Span::new(1, start + 1, 1, end + 1, start, end).expect("an ordered span")
    }

    fn token(text: &str, start: usize) -> SyntaxNode {
        let mut leaf = SyntaxNode::leaf("token", span(start, start + text.len()));
        leaf.fields.insert("text", text.to_owned());
        leaf
    }

    fn node(kind: &'static str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let start = children[0].span.start_offset();
        let end = children[children.len() - 1].span.end_offset();
        let mut node = SyntaxNode::leaf(kind, span(start, end));
        node.children = children.into();
        node
    }

    /// `import a public final class B class C`, where the list of what follows a statement nests inside it.
    fn nested_statements() -> SyntaxNode {
        let last = node("list", vec![node("declaration", vec![token("class", 34), token("C", 40)])]);
        let modifier = node("modifiers", vec![token("public", 9), token("final", 16)]);
        let second = node("wrapper", vec![modifier, node("declaration", vec![token("class", 22), token("B", 28)])]);
        node("file", vec![node("import", vec![token("import", 0), token("a", 7)]), node("list", vec![second, last])])
    }

    fn kinds() -> BTreeSet<String> {
        BTreeSet::from(["modifiers".to_owned()])
    }

    fn declarations(root: &SyntaxNode) -> Vec<Visit<'_>> {
        visits(root, &|kind| kind == "declaration")
    }

    #[test]
    fn the_modifiers_of_a_declaration_are_the_tokens_of_its_wrapper_before_it() {
        let root = nested_statements();
        let found = declarations(&root);
        assert_eq!(modifiers(&found[0], &kinds()), ["public", "final"]);
        assert!(modifiers(&found[1], &kinds()).is_empty());
    }

    #[test]
    fn the_siblings_before_a_declaration_are_those_of_its_outermost_wrapper() {
        let root = nested_statements();
        let found = declarations(&root);
        assert_eq!(previous_sibling(&found[0], &kinds()).map(|node| node.kind.as_str()), Some("import"));
        assert_eq!(previous_sibling(&found[1], &kinds()).map(|node| node.kind.as_str()), Some("wrapper"));
        assert_eq!(previous_siblings(&found[1], &kinds()).len(), 1);
    }

    #[test]
    fn a_token_after_the_declaration_never_counts_as_one_before_it() {
        let root = nested_statements();
        let found = declarations(&root);
        assert!(only_modifiers_before(&root.children[1], found[0].node, false, &kinds()));
        assert!(!only_modifiers_before(&root.children[1], found[1].node, false, &kinds()));
        assert!(!only_modifiers_before(&root, found[0].node, false, &kinds()));
    }
}
