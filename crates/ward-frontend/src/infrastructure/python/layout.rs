//! Lexer emulation: the NEWLINE, INDENT, DEDENT and EOF tokens of `Python3LexerBase`.

use ward_frontend_core::infrastructure::source::{Src, Tok};
use std::collections::VecDeque;
use tree_sitter::Node;

/// How far before the end of the text the end-of-file token starts when blocks are still open.
const EOF_BACK_OFFSET: i64 = 4;

/// The real tokens in order, as byte ranges: every leaf, with a whole `string` as one token.
pub(super) fn leaves(root: Node) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    collect(root, &mut out);
    out
}

fn collect(node: Node, out: &mut Vec<(usize, usize)>) {
    if node.kind() == "comment" || node.kind() == "line_continuation" || node.is_missing() {
        return;
    }
    if node.kind() == "string" || node.child_count() == 0 {
        if node.end_byte() > node.start_byte() {
            out.push((node.start_byte(), node.end_byte()));
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, out);
    }
}

fn indentation(spaces: &[u8]) -> usize {
    spaces.iter().fold(0, |count, &c| {
        if c == b'\t' {
            count + 8 - count % 8
        } else {
            count + 1
        }
    })
}

pub(super) fn layout(src: &Src, leaves: &[(usize, usize)]) -> VecDeque<Tok> {
    let bytes = src.text.as_bytes();
    let mut lexer = Lexer {
        src,
        out: VecDeque::new(),
        indents: Vec::new(),
        opened: 0,
        last_line: 1,
    };
    let mut at = 0;
    for &(start, end) in leaves {
        lexer.gap(bytes, at, start);
        match &bytes[start..end] {
            b"(" | b"[" | b"{" => lexer.opened += 1,
            b")" | b"]" | b"}" => lexer.opened -= 1,
            _ => {}
        }
        lexer.last_line = src.pos(start).0;
        at = end;
    }
    lexer.gap(bytes, at, bytes.len());
    lexer.finish(bytes.len());
    lexer.out
}

struct Lexer<'a, 'b> {
    src: &'b Src<'a>,
    out: VecDeque<Tok>,
    indents: Vec<usize>,
    opened: i32,
    last_line: usize,
}

impl Lexer<'_, '_> {
    fn gap(&mut self, bytes: &[u8], from: usize, to: usize) {
        let mut i = from;
        while i < to {
            match bytes[i] {
                b'#' => {
                    while i < to && !matches!(bytes[i], b'\r' | b'\n' | 0x0c) {
                        i += 1;
                    }
                }
                b'\\' => {
                    let mut j = i + 1;
                    while j < to && matches!(bytes[j], b' ' | b'\t') {
                        j += 1;
                    }
                    if j < to && bytes[j] == b'\r' && j + 1 < to && bytes[j + 1] == b'\n' {
                        i = j + 2;
                    } else if j < to && matches!(bytes[j], b'\r' | b'\n' | 0x0c) {
                        i = j + 1;
                    } else {
                        i += 1;
                    }
                }
                b'\r' | b'\n' | 0x0c => i = self.newline(bytes, i),
                _ => i += 1,
            }
        }
    }

    /// One NEWLINE match (a line break and the spaces after it) and `onNewLine`.
    fn newline(&mut self, bytes: &[u8], i: usize) -> usize {
        let j = if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            i + 2
        } else {
            i + 1
        };
        let mut k = j;
        while k < bytes.len() && matches!(bytes[k], b' ' | b'\t') {
            k += 1;
        }
        let next = bytes.get(k).copied();
        let next_next = bytes.get(k + 1);
        let blank = matches!(next, Some(b'\r' | b'\n' | 0x0c | b'#'));
        if self.opened > 0 || (next_next.is_some() && blank) {
            return k;
        }
        let (line, col) = self.src.pos(k);
        let stop = self.src.u16[k] - 1;
        self.push("NEWLINE", line, col, stop - (j - i) as i64 + 1, stop);
        let indent = indentation(&bytes[j..k]);
        let previous = self.indents.last().copied().unwrap_or(0);
        if indent > previous {
            self.indents.push(indent);
            self.push("INDENT", line, col, stop - (k - j) as i64 + 1, stop);
        } else {
            while self.indents.last().is_some_and(|&top| top > indent) {
                self.indents.pop();
                self.push("DEDENT", self.last_line, col, stop, stop);
            }
        }
        k
    }

    fn finish(&mut self, len: usize) {
        let (line, col) = self.src.pos(len);
        let stop = self.src.u16[len] - 1;
        if self.indents.is_empty() {
            self.out.push_back(Tok {
                kind: "EOF".into(),
                line,
                col,
                start: stop + 1,
                stop,
                eof: true,
            });
            return;
        }
        self.push("NEWLINE", line, col, stop, stop);
        while self.indents.pop().is_some() {
            self.push("DEDENT", self.last_line, col, stop, stop);
        }
        self.out.push_back(Tok {
            kind: "EOF".into(),
            line,
            col,
            start: stop - EOF_BACK_OFFSET,
            stop,
            eof: true,
        });
    }

    fn push(&mut self, kind: &'static str, line: usize, col: usize, start: i64, stop: i64) {
        self.out.push_back(Tok {
            kind: kind.into(),
            line,
            col,
            start,
            stop,
            eof: false,
        });
    }
}
