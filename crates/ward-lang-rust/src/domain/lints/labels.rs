//! Labels of loops and blocks that nothing jumps to.
use super::Found;
use crate::domain::trees::{count_tokens, leaf, text};
use ward_analysis_api::domain::ir::SyntaxNode;

const LABEL: &str = "LIFETIME_OR_LABEL";

/// Every `loopLabel` whose loop or block holds no leaf that spells the label again.
pub(crate) fn unused(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    let code: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind != "comment").collect();
    for (index, label) in code.iter().enumerate().filter(|(_, c)| c.kind == "loopLabel") {
        let name = leaf(label, LABEL).map(text);
        let body = code.get(index + 1);
        if let (Some(name), Some(body)) = (name, body)
            // A label that starts with an underscore says that nothing has to name it, as for a binding.
            && !name.starts_with("'_")
            && count_tokens(body, LABEL, &name) == 0
        {
            found.push(Found::sure(label.span));
        }
    }
    node.children.iter().for_each(|child| visit(child, found));
}
