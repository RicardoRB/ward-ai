//! The anchors of a document and the budget that stops an alias bomb.

use super::nodes;
use super::parser::Parser;
use super::source::{Fail, Res};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The most nodes the aliases of one document may expand to.
pub(super) const MAX_EXPANDED: u64 = 1_000_000;

/// The anchored nodes and the number of nodes that aliases expanded so far.
#[derive(Default)]
pub(super) struct Anchors {
    nodes: HashMap<String, SyntaxNode>,
    expanded: u64,
}

impl Anchors {
    pub(super) fn define(&mut self, name: String, node: SyntaxNode) {
        self.nodes.insert(name, node);
    }
}

fn size(node: &SyntaxNode) -> u64 {
    1 + node.children.iter().map(size).sum::<u64>()
}

fn is_name_char(c: char) -> bool {
    c > ' ' && !",[]{}".contains(c)
}

impl Parser {
    /// Reads the name after an `&` or `*` and leaves the cursor after it.
    pub(super) fn anchor_name(&mut self) -> Res<String> {
        let start = self.pos + 1;
        let mut end = start;
        while end < self.src.chars.len() && is_name_char(self.char_at(end)) {
            end += 1;
        }
        if end == start {
            return Err(self.fail("an anchor or alias needs a name", self.pos));
        }
        self.pos = end;
        Ok(self.slice(start, end))
    }

    /// The anchored node as it reads at `site`; fails for an unknown name or a bomb.
    pub(super) fn expand(&mut self, name: &str, site: Span) -> Res<SyntaxNode> {
        let Some(original) = self.anchors.nodes.get(name) else {
            let message = format!("the alias '{name}' has no anchor before it");
            return Err(Fail::new(message, site.start_offset()));
        };
        self.anchors.expanded += size(original);
        if self.anchors.expanded > MAX_EXPANDED {
            let message = "the aliases expand to too many nodes";
            return Err(Fail::new(message, site.start_offset()));
        }
        Ok(nodes::alias(original, site, name))
    }
}
