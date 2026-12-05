//! Reports each node of the given kinds that spans more lines than the limit (the same check as
//! `ward-lang-jvm`; each language registry names its own).
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The fewest leaves a body has with code between its braces.
const MIN_BODY_LEAVES: usize = 2;

/// The check.
pub struct LinesCheck {
    /// The node kinds to measure.
    pub kinds: BTreeSet<String>,
    /// The largest allowed line count.
    pub max: usize,
    /// The message; `{value}` and `{max}` are filled in.
    pub message: String,
    /// Whether blank and comment-only lines count; when not, only lines with code do.
    pub count_empty: bool,
    /// When not empty, the kind of the child block measured instead of the node.
    pub body_kind: String,
}

impl LinesCheck {
    fn lines(&self, node: &SyntaxNode) -> usize {
        if !self.body_kind.is_empty() {
            return self.body_code_lines(node);
        }
        if self.count_empty {
            node.span.end_line() - node.span.start_line() + 1
        } else {
            code_lines(node)
        }
    }

    /// The non-blank text lines of the child block, braces excluded.
    fn body_code_lines(&self, node: &SyntaxNode) -> usize {
        let Some(block) = node.children.iter().find(|c| c.kind == self.body_kind) else {
            return 0;
        };
        let all = leaves(block);
        if all.len() < MIN_BODY_LEAVES {
            return 0;
        }
        let mut lines = BTreeSet::new();
        for leaf in &all[1..all.len() - 1] {
            for (offset, part) in leaf_text(leaf).split(['\n']).enumerate() {
                if !part.trim().is_empty() {
                    lines.insert(leaf.span.start_line() + offset);
                }
            }
        }
        lines.len()
    }
}

/// The distinct lines that start a token of code.
fn code_lines(node: &SyntaxNode) -> usize {
    leaves(node)
        .iter()
        .map(|leaf| leaf.span.start_line())
        .collect::<BTreeSet<_>>()
        .len()
}

impl RuleCheck for LinesCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter_map(|visit| {
                let lines = self.lines(visit.node);
                (lines > self.max).then(|| {
                    let message = self
                        .message
                        .replace("{value}", &lines.to_string())
                        .replace("{max}", &self.max.to_string());
                    RuleMatch::at(visit.node.span, message)
                })
            })
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.kinds.clone()
    }
}
