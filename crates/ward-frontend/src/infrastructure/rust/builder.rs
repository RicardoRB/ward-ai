//! The builder: the token stream and the helpers every part of the shape pass shares.

use super::lexer::Lexeme;
use super::recovery::attribute_tree;
use crate::infrastructure::java::node::{J, r};
use crate::infrastructure::source::{Src, Tok};
use std::cell::RefCell;
use std::ops::Range;
use tree_sitter::Node;

/// An outer attribute that tree-sitter did not parse, shaped from the text of the attribute
/// alone.
struct Hidden {
    range: Range<usize>,
    attr: J,
}

/// The shape pass: the tokens of `RustLexer.g4`, without those of the hidden attributes, which
/// the nodes that own them take through [`B::hidden_before`].
pub(super) struct B<'s, 'a> {
    pub(super) src: &'s Src<'a>,
    pub(super) toks: Vec<Lexeme>,
    hidden: Vec<Hidden>,
    placed: RefCell<Vec<bool>>,
}

/// The children of `n` without comments.
pub(super) fn ch(n: Node) -> Vec<Node> {
    let mut cursor = n.walk();
    n.children(&mut cursor)
        .filter(|c| !matches!(c.kind(), "line_comment" | "block_comment"))
        .collect()
}

/// The named children of `n` without comments.
pub(super) fn named(n: Node) -> Vec<Node> {
    ch(n).into_iter().filter(Node::is_named).collect()
}

/// The named children of `n` and its `_` tokens, without comments.
pub(super) fn parts(n: Node) -> Vec<Node> {
    ch(n)
        .into_iter()
        .filter(|c| c.is_named() || c.kind() == "_")
        .collect()
}

pub(super) fn field<'t>(n: Node<'t>, name: &str) -> Option<Node<'t>> {
    n.child_by_field_name(name)
}

const IDENTIFIERS: &[&str] = &[
    "NON_KEYWORD_IDENTIFIER",
    "RAW_IDENTIFIER",
    "'macro_rules'",
    "'union'",
];

impl<'s, 'a> B<'s, 'a> {
    /// The builder of a file whose `hidden` attribute ranges are blank for tree-sitter.
    ///
    /// # Errors
    /// Returns the start byte of an attribute that does not parse alone.
    pub(super) fn hiding(
        src: &'s Src<'a>,
        tokens: Vec<Lexeme>,
        text: &str,
        hidden: &[Range<usize>],
    ) -> Result<Self, usize> {
        let mut shaped = Vec::new();
        if !hidden.is_empty() {
            let reader = Self::with(src, tokens.clone(), Vec::new());
            for range in hidden {
                let attr = attribute_tree(text, range)
                    .and_then(|tree| reader.attribute_of(tree.root_node()))
                    .ok_or(range.start)?;
                shaped.push(Hidden { range: range.clone(), attr });
            }
        }
        let kept = tokens
            .into_iter()
            .filter(|t| !hidden.iter().any(|h| h.contains(&t.start)))
            .collect();
        Ok(Self::with(src, kept, shaped))
    }

    fn with(src: &'s Src<'a>, toks: Vec<Lexeme>, hidden: Vec<Hidden>) -> Self {
        let placed = RefCell::new(vec![false; hidden.len()]);
        Self { src, toks, hidden, placed }
    }

    fn attribute_of(&self, root: Node) -> Option<J> {
        let item = named(root).into_iter().find(|c| c.kind() == "attribute_item")?;
        Some(self.outer_attr(item))
    }
}

// Positions and tokens.
impl B<'_, '_> {
    /// The hidden attributes that end right before the first token at or after `byte`, in source
    /// order. Each one goes to the first node that asks, the outermost.
    pub(super) fn hidden_before(&self, byte: usize) -> Vec<J> {
        let mut found = Vec::new();
        let mut cursor = byte;
        for (k, h) in self.hidden.iter().enumerate().rev() {
            if h.range.end > cursor {
                continue;
            }
            if self.idx(h.range.end) != self.idx(cursor) {
                break;
            }
            found.push(k);
            cursor = h.range.start;
        }
        let mut placed = self.placed.borrow_mut();
        found.reverse();
        found
            .into_iter()
            .filter(|k| !std::mem::replace(&mut placed[*k], true))
            .map(|k| self.hidden[k].attr.clone())
            .collect()
    }

    /// The start byte of a hidden attribute that no node took.
    pub(super) fn unplaced_attribute(&self) -> Option<usize> {
        let placed = self.placed.borrow();
        self.hidden
            .iter()
            .zip(placed.iter())
            .find_map(|(h, done)| (!done).then_some(h.range.start))
    }

    /// The index of the first token that starts at or after `byte`.
    pub(super) fn idx(&self, byte: usize) -> usize {
        self.toks.partition_point(|t| t.start < byte)
    }

    pub(super) fn kind(&self, i: usize) -> &str {
        self.toks.get(i).map_or("EOF", |t| t.kind.as_str())
    }

    pub(super) fn kind_at(&self, byte: usize) -> &str {
        self.kind(self.idx(byte))
    }

    pub(super) fn tok(&self, i: usize) -> J {
        match self.toks.get(i) {
            Some(t) => J::T(self.src.tok(t.kind.clone(), t.start, t.end)),
            None => J::T(self.eof()),
        }
    }

    pub(super) fn tok_at(&self, byte: usize) -> J {
        self.tok(self.idx(byte))
    }

    /// The tokens inside bytes `s..e`.
    pub(super) fn toks(&self, s: usize, e: usize) -> Vec<J> {
        (self.idx(s)..self.idx(e)).map(|i| self.tok(i)).collect()
    }

    /// The tokens of `n`.
    pub(super) fn all(&self, n: Node) -> Vec<J> {
        self.toks(n.start_byte(), n.end_byte())
    }

    pub(super) fn eof(&self) -> Tok {
        let len = self.src.text.len();
        let (line, col) = self.src.pos(len);
        Tok {
            kind: "EOF".into(),
            line,
            col,
            start: self.src.u16[len],
            stop: self.src.u16[len] - 1,
            eof: true,
        }
    }
}

// Empty nodes, names and paths.
impl B<'_, '_> {
    /// An empty rule whose start token is the first token at or after `byte`.
    pub(super) fn empty(&self, kind: &'static str, byte: usize) -> J {
        let tok = match self.toks.get(self.idx(byte)) {
            Some(t) => self.src.tok(String::new(), t.start, t.end),
            None => self.eof(),
        };
        // ANTLR's stop token of an empty rule is the token before it, so the span is empty.
        J::E(kind, Tok {
            stop: tok.start - 1,
            ..tok
        })
    }

    pub(super) fn is_ident(&self, i: usize) -> bool {
        IDENTIFIERS.contains(&self.kind(i))
    }

    /// `identifier` for an identifier token, the bare token otherwise (`_`, keywords).
    pub(super) fn ident(&self, i: usize) -> J {
        if self.is_ident(i) {
            r(self.src, "identifier", vec![self.tok(i)])
        } else {
            self.tok(i)
        }
    }

    pub(super) fn ident_at(&self, byte: usize) -> J {
        self.ident(self.idx(byte))
    }

    /// A path segment of `kind` (`simplePathSegment`, `pathIdentSegment`): an identifier or a
    /// path keyword.
    pub(super) fn segment(&self, kind: &'static str, i: usize) -> J {
        r(self.src, kind, vec![self.ident(i)])
    }

    /// `simplePath` from the tokens of bytes `s..e`.
    pub(super) fn simple_path(&self, s: usize, e: usize) -> J {
        let children = (self.idx(s)..self.idx(e))
            .map(|i| {
                if self.kind(i) == "'::'" {
                    self.tok(i)
                } else {
                    self.segment("simplePathSegment", i)
                }
            })
            .collect();
        r(self.src, "simplePath", children)
    }

    /// `lifetime` for the lifetime token at `byte`.
    pub(super) fn lifetime(&self, byte: usize) -> J {
        r(self.src, "lifetime", vec![self.tok_at(byte)])
    }

    /// The outermost descendant of `n` of `kind` that starts at `byte`.
    pub(super) fn sub<'t>(n: Node<'t>, byte: usize, kind: &str) -> Option<Node<'t>> {
        let mut node = n.descendant_for_byte_range(byte, byte)?;
        let mut found = None;
        loop {
            if node.start_byte() != byte {
                break;
            }
            if node.kind() == kind {
                found = Some(node);
            }
            if node.id() == n.id() {
                break;
            }
            match node.parent() {
                Some(parent) => node = parent,
                None => break,
            }
        }
        found
    }
}
