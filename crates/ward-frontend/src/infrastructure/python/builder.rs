//! Tree building: the shared helpers and the token level of the rebuilt tree.

use ward_frontend_core::infrastructure::source::{N, Src, Tok};
use std::collections::VecDeque;
use tree_sitter::Node;
use ward_analysis_api::domain::ir::Kind;

pub(super) const SIMPLE: &[&str] = &[
    "expression_statement",
    "return_statement",
    "pass_statement",
    "break_statement",
    "continue_statement",
    "raise_statement",
    "import_statement",
    "import_from_statement",
    "future_import_statement",
    "global_statement",
    "nonlocal_statement",
    "assert_statement",
    "delete_statement",
    "type_alias_statement",
    "print_statement",
    "exec_statement",
];

/// A rule node. It counts itself and the tokens it holds against the budget of `src`; once that is
/// spent the node is empty and drops its children, so a measuring parse frees what it built.
pub(super) fn r(src: &Src, kind: &str, children: Vec<N>) -> N {
    let tokens = children.iter().filter(|c| matches!(c, N::Tok(_))).count() as u64;
    if src.budget.hold(1 + tokens) {
        N::Rule(src.kind(kind), children)
    } else {
        N::Rule(Kind::default(), Vec::new())
    }
}

/// Named children and tokens, without comments.
pub(super) fn kids(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|c| c.kind() != "comment" && c.kind() != "line_continuation" && !c.is_missing())
        .collect()
}

/// The position of the first node of `kind`. The grammar guarantees one in a tree without errors;
/// the last position stands in when a caller breaks that.
pub(super) fn index_of(nodes: &[Node], kind: &str) -> usize {
    nodes
        .iter()
        .position(|node| node.kind() == kind)
        .unwrap_or(nodes.len().saturating_sub(1))
}

pub(super) fn unwrap(mut node: Node) -> Node {
    while node.kind() == "type" || node.kind() == "as_pattern_target" {
        match node.named_child(0) {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

pub(super) struct B<'a, 'b> {
    pub(super) src: &'b Src<'a>,
    pub(super) layout: VecDeque<Tok>,
}

impl B<'_, '_> {
    // ----- tokens

    pub(super) fn t(&self, node: Node) -> N {
        let text = self.src.text(node);
        let kind = match node.kind() {
            "identifier" => name_kind(text),
            "integer" | "float" => "NUMBER".into(),
            "string" => "STRING".into(),
            "none" => "'None'".into(),
            "true" => "'True'".into(),
            "false" => "'False'".into(),
            "ellipsis" => "'...'".into(),
            _ if !node.is_named() => format!("'{text}'"),
            other => format!("?{other}"),
        };
        N::Tok(self.src.tok(kind, node.start_byte(), node.end_byte()))
    }

    /// Splits a `not in` or `is not` token into its two words.
    pub(super) fn words(&self, node: Node) -> Vec<N> {
        let text = self.src.text(node);
        let base = node.start_byte();
        let mut out = Vec::new();
        let mut start = None;
        for (i, ch) in text
            .char_indices()
            .chain(std::iter::once((text.len(), ' ')))
        {
            match (ch.is_whitespace(), start) {
                (false, None) => start = Some(i),
                (true, Some(s)) => {
                    let word = &text[s..i];
                    out.push(N::Tok(self.src.tok(
                        format!("'{word}'"),
                        base + s,
                        base + i,
                    )));
                    start = None;
                }
                _ => {}
            }
        }
        out
    }

    pub(super) fn take(&mut self, kind: &str) -> N {
        if let Some(tok) = self.layout.pop_front_if(|t| t.kind == kind) {
            return N::Tok(tok);
        }
        let at = self.layout.front().cloned();
        let mut missing = at.unwrap_or(Tok {
            kind: ward_analysis_api::domain::ir::Kind::default(),
            line: 0,
            col: 0,
            start: 0,
            stop: -1,
            eof: false,
        });
        missing.kind = format!("<missing {kind}>").into();
        N::Tok(missing)
    }

    pub(super) fn name(&self, node: Node) -> N {
        r(self.src, "name", vec![self.t(node)])
    }

    // ----- statements
}

/// ANTLR lexes the soft keywords as their own tokens; `name` accepts them.
pub(super) fn name_kind(text: &str) -> String {
    match text {
        "match" | "case" | "type" | "_" => format!("'{text}'"),
        _ => "NAME".into(),
    }
}

/// Groups the statements of a module or block: simple statements joined by ';' form one group.
pub(super) fn statements<'t>(body: &[Node<'t>]) -> Vec<Vec<Node<'t>>> {
    let mut groups: Vec<Vec<Node>> = Vec::new();
    let mut joining: Option<usize> = None;
    for node in body {
        if node.kind() == ";" {
            if let Some(group) = groups.last_mut() {
                group.push(*node);
            }
            joining = Some(node.start_position().row);
            continue;
        }
        if joining == Some(node.start_position().row) && SIMPLE.contains(&node.kind()) {
            if let Some(group) = groups.last_mut() {
                group.push(*node);
            }
        } else {
            groups.push(vec![*node]);
        }
        joining = None;
    }
    groups
}
