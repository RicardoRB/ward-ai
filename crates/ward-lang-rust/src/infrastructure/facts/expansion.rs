//! What decides the expansion of a macro call in a body, read from one file in the walk that reads
//! its declarations. It is the file's text without comments and without the items that no expansion
//! reads: functions, types, `impl` and `trait` blocks, constants and statics, unless one says it is a
//! macro (`proc_macro*`, `macro_*`). Wherever they stand, also inside such an item, the macro
//! definitions, `use`, `mod`, `extern crate` and item-level macro calls stay.
use super::surface::{Fnv, is_comment};
use ra_ap_syntax::{SyntaxKind, SyntaxNode, SyntaxToken};

/// The state of the walk: whether the text is kept, of the innermost node that decides it.
#[derive(Default)]
pub(super) struct Walk {
    around: Vec<bool>,
    digest: Fnv,
    includes: bool,
}

impl Walk {
    pub(super) fn enter(&mut self, node: &SyntaxNode) {
        if let Some(kept) = decides(node) {
            self.around.push(kept);
        }
    }

    pub(super) fn leave(&mut self, node: &SyntaxNode) {
        if decides(node).is_some() {
            self.around.pop();
        }
    }

    pub(super) fn token(&mut self, token: &SyntaxToken) {
        if is_comment(token.kind()) {
            return;
        }
        self.includes |= is_include(token);
        if self.around.last() != Some(&false) {
            self.digest.feed(token.text());
        }
    }

    /// The digest of what stays, and whether the file has an `include!`, which reads the text of
    /// another file.
    pub(super) fn finish(&self) -> (u64, bool) {
        (self.digest.value(), self.includes)
    }
}

/// Whether `node` decides that its text stays.
fn decides(node: &SyntaxNode) -> Option<bool> {
    match node.kind() {
        SyntaxKind::FN | SyntaxKind::STRUCT | SyntaxKind::ENUM | SyntaxKind::UNION | SyntaxKind::IMPL | SyntaxKind::TRAIT | SyntaxKind::TYPE_ALIAS | SyntaxKind::CONST | SyntaxKind::STATIC => Some(says_macro(node)),
        SyntaxKind::MACRO_RULES | SyntaxKind::MACRO_DEF | SyntaxKind::USE | SyntaxKind::MODULE | SyntaxKind::EXTERN_CRATE => Some(true),
        SyntaxKind::MACRO_CALL => is_item(node).then_some(true),
        _ => None,
    }
}

fn says_macro(item: &SyntaxNode) -> bool {
    item.children().filter(|child| child.kind() == SyntaxKind::ATTR).any(|attribute| {
        let text = attribute.text().to_string();
        text.contains("proc_macro") || text.contains("macro_")
    })
}

/// Whether the macro call `node` stands where an item does.
fn is_item(node: &SyntaxNode) -> bool {
    node.parent().is_some_and(|parent| matches!(parent.kind(), SyntaxKind::SOURCE_FILE | SyntaxKind::ITEM_LIST | SyntaxKind::ASSOC_ITEM_LIST | SyntaxKind::EXTERN_ITEM_LIST))
}

/// Whether `token` names `include` in `include!`.
fn is_include(token: &SyntaxToken) -> bool {
    if token.text() != "include" {
        return false;
    }
    let mut next = token.next_token();
    while let Some(candidate) = next.clone().filter(|candidate| is_comment(candidate.kind())) {
        next = candidate.next_token();
    }
    next.is_some_and(|candidate| candidate.kind() == SyntaxKind::BANG)
}
