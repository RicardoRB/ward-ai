//! Shape pass for Python: turns the tree-sitter-python tree into the tree Ward 0.12.x builds from
//! `Python3Parser.g4` (every rule level a node), with the NEWLINE, INDENT, DEDENT and EOF tokens of
//! `Python3LexerBase` emulated from the gaps between the real tokens.

use std::collections::VecDeque;
use tree_sitter::Node;

/// A token with the fields `SyntaxSpans` reads: start line, 0-based code-point column, and code-point
/// start and stop indexes (stop inclusive, so an empty token has stop = start - 1).
#[derive(Clone, Debug)]
pub struct Tok {
    pub kind: String,
    pub line: usize,
    pub col: usize,
    pub start: i64,
    pub stop: i64,
    pub eof: bool,
}

pub enum N {
    Rule(String, Vec<N>),
    Tok(Tok),
}

pub struct Src<'a> {
    pub(crate) text: &'a str,
    pub(crate) u16: Vec<i64>,
    line_starts: Vec<usize>,
}

impl<'a> Src<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut u16 = vec![0i64; text.len() + 1];
        let mut index = 0i64;
        for (byte, ch) in text.char_indices() {
            for slot in &mut u16[byte..byte + ch.len_utf8()] {
                *slot = index;
            }
            // ANTLR's CodePointCharStream counts code points, so an astral char is one column.
            index += 1;
        }
        u16[text.len()] = index;
        let mut line_starts = vec![0];
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            // Java's ANTLR CharStream counts \n only; \r alone does not start a line.
            if bytes[i] == b'\n' {
                line_starts.push(i + 1);
            }
            i += 1;
        }
        Src {
            text,
            u16,
            line_starts,
        }
    }

    /// 1-based line and 0-based code-point column of a byte offset.
    pub(crate) fn pos(&self, byte: usize) -> (usize, usize) {
        let line = self.line_starts.partition_point(|&start| start <= byte) - 1;
        (
            line + 1,
            (self.u16[byte] - self.u16[self.line_starts[line]]) as usize,
        )
    }

    pub(crate) fn tok(&self, kind: String, start: usize, end: usize) -> Tok {
        let (line, col) = self.pos(start);
        Tok {
            kind,
            line,
            col,
            start: self.u16[start],
            stop: self.u16[end] - 1,
            eof: false,
        }
    }

    pub(crate) fn text(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }
}

pub fn shape(root: Node, src: &Src) -> N {
    let layout = layout(src, &leaves(root));
    let mut builder = B { src, layout };
    builder.file_input(root)
}

// ---------------------------------------------------------------------------------------------
// Rendering in the format of SpikeTreeDumpTest.

pub fn render(tree: &N) -> String {
    let mut out = String::new();
    append(tree, 0, &mut out);
    out
}

fn append(node: &N, depth: usize, out: &mut String) {
    let (kind, span) = match node {
        N::Tok(t) => (t.kind.as_str(), token_span(t)),
        N::Rule(kind, _) => (kind.as_str(), rule_span(node)),
    };
    out.push_str(&format!(
        "{}{} {}:{}-{}:{}\n",
        "  ".repeat(depth),
        kind,
        span.0,
        span.1,
        span.2,
        span.3
    ));
    if let N::Rule(_, children) = node {
        for child in children {
            append(child, depth + 1, out);
        }
    }
}

pub(crate) fn width(t: &Tok) -> usize {
    (t.stop - t.start + 1).max(1) as usize
}

pub(crate) fn token_span(t: &Tok) -> (usize, usize, usize, usize) {
    (t.line, t.col + 1, t.line, t.col + width(t))
}

pub(crate) fn first(node: &N) -> Option<&Tok> {
    match node {
        N::Tok(t) => Some(t),
        N::Rule(_, children) => children.iter().find_map(first),
    }
}

fn last(node: &N) -> Option<&Tok> {
    match node {
        N::Tok(t) => Some(t),
        N::Rule(_, children) => children.iter().rev().find_map(last),
    }
}

pub(crate) fn rule_span(node: &N) -> (usize, usize, usize, usize) {
    let (Some(start), Some(stop)) = (first(node), last(node)) else {
        return (0, 0, 0, 0);
    };
    let zero = (start.line, start.col + 1, start.line, start.col + 1);
    if stop.stop < start.start {
        return zero;
    }
    let end_line = if stop.eof && stop.col == 0 && stop.line > start.line {
        stop.line - 1
    } else {
        stop.line
    };
    let end_col = if end_line == stop.line {
        stop.col + width(stop)
    } else {
        1
    };
    if end_line < start.line || (end_line == start.line && end_col < start.col + 1) {
        return zero;
    }
    (start.line, start.col + 1, end_line, end_col)
}

// ---------------------------------------------------------------------------------------------
// Lexer emulation.

/// The real tokens in order, as byte ranges: every leaf, with a whole `string` as one token.
fn leaves(root: Node) -> Vec<(usize, usize)> {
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

fn layout(src: &Src, leaves: &[(usize, usize)]) -> VecDeque<Tok> {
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
            start: stop - 4,
            stop,
            eof: true,
        });
    }

    fn push(&mut self, kind: &str, line: usize, col: usize, start: i64, stop: i64) {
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

// ---------------------------------------------------------------------------------------------
// Tree building.

const SIMPLE: &[&str] = &[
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

fn r(kind: &str, children: Vec<N>) -> N {
    N::Rule(kind.to_string(), children)
}

/// Named children and tokens, without comments.
fn kids(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|c| c.kind() != "comment" && c.kind() != "line_continuation" && !c.is_missing())
        .collect()
}

fn unwrap(mut node: Node) -> Node {
    while node.kind() == "type" || node.kind() == "as_pattern_target" {
        match node.named_child(0) {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

struct B<'a, 'b> {
    src: &'b Src<'a>,
    layout: VecDeque<Tok>,
}

impl B<'_, '_> {
    // ----- tokens

    fn t(&self, node: Node) -> N {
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
    fn words(&self, node: Node) -> Vec<N> {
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

    fn take(&mut self, kind: &str) -> N {
        if let Some(tok) = self.layout.pop_front_if(|t| t.kind == kind) {
            return N::Tok(tok);
        }
        let at = self.layout.front().cloned();
        let mut missing = at.unwrap_or(Tok {
            kind: String::new(),
            line: 0,
            col: 0,
            start: 0,
            stop: -1,
            eof: false,
        });
        missing.kind = format!("<missing {kind}>");
        N::Tok(missing)
    }

    fn name(&self, node: Node) -> N {
        r("name", vec![self.t(node)])
    }

    // ----- statements

    fn file_input(&mut self, module: Node) -> N {
        let mut children = Vec::new();
        for group in statements(&kids(module)) {
            let start = self.src.u16[group[0].start_byte()];
            while self
                .layout
                .front()
                .is_some_and(|t| t.kind == "NEWLINE" && t.start < start)
            {
                children.push(self.take("NEWLINE"));
            }
            children.push(self.stmt(&group));
        }
        while self.layout.front().is_some_and(|t| t.kind == "NEWLINE") {
            children.push(self.take("NEWLINE"));
        }
        children.push(self.take("EOF"));
        r("file_input", children)
    }

    fn stmt(&mut self, group: &[Node]) -> N {
        if SIMPLE.contains(&group[0].kind()) {
            return r("stmt", vec![self.simple_stmts(group)]);
        }
        r(
            "stmt",
            vec![r("compound_stmt", vec![self.compound(group[0])])],
        )
    }

    fn simple_stmts(&mut self, group: &[Node]) -> N {
        let mut children: Vec<N> = group
            .iter()
            .map(|n| {
                if n.kind() == ";" {
                    self.t(*n)
                } else {
                    self.simple_stmt(*n)
                }
            })
            .collect();
        children.push(self.take("NEWLINE"));
        r("simple_stmts", children)
    }

    fn simple_stmt(&mut self, n: Node) -> N {
        let k = kids(n);
        let inner = match n.kind() {
            "expression_statement" if k.len() == 1 && k[0].kind() == "yield" => r(
                "flow_stmt",
                vec![r("yield_stmt", vec![self.yield_expr(k[0])])],
            ),
            "expression_statement" => self.expr_stmt(&k),
            "return_statement" => {
                let mut c = vec![self.t(k[0])];
                if k.len() > 1 {
                    c.push(self.tse(&k[1..]));
                }
                r("flow_stmt", vec![r("return_stmt", c)])
            }
            "pass_statement" => r("pass_stmt", vec![self.t(k[0])]),
            "break_statement" => r("flow_stmt", vec![r("break_stmt", vec![self.t(k[0])])]),
            "continue_statement" => r("flow_stmt", vec![r("continue_stmt", vec![self.t(k[0])])]),
            "raise_statement" => {
                let c = k
                    .iter()
                    .map(|x| {
                        if x.is_named() {
                            self.test(*x)
                        } else {
                            self.t(*x)
                        }
                    })
                    .collect();
                r("flow_stmt", vec![r("raise_stmt", c)])
            }
            "import_statement" => r("import_stmt", vec![self.import_name(&k)]),
            "import_from_statement" | "future_import_statement" => {
                r("import_stmt", vec![self.import_from(&k)])
            }
            "global_statement" => r("global_stmt", self.names(&k)),
            "nonlocal_statement" => r("nonlocal_stmt", self.names(&k)),
            "assert_statement" => {
                let c = k
                    .iter()
                    .map(|x| {
                        if x.is_named() {
                            self.test(*x)
                        } else {
                            self.t(*x)
                        }
                    })
                    .collect();
                r("assert_stmt", c)
            }
            "delete_statement" => r("del_stmt", vec![self.t(k[0]), self.exprlist(&k[1..])]),
            "type_alias_statement" => self.type_stmt(&k),
            // tree-sitter keeps the Python 2 `print >> f, x`; Python3Parser.g4 reads it as a tuple
            // whose first item shifts the name `print`.
            "print_statement" if k.get(1).is_some_and(|x| x.kind() == "chevron") => {
                let chevron = kids(k[1]);
                let word = N::Tok(
                    self.src
                        .tok("NAME".into(), k[0].start_byte(), k[0].end_byte()),
                );
                let print = r(
                    "expr",
                    vec![r("atom_expr", vec![r("atom", vec![r("name", vec![word])])])],
                );
                let first = r(
                    "expr",
                    vec![print, self.t(chevron[0]), self.expr(chevron[1])],
                );
                let first = r(
                    "test",
                    vec![r(
                        "or_test",
                        vec![r(
                            "and_test",
                            vec![r("not_test", vec![r("comparison", vec![first])])],
                        )],
                    )],
                );
                let mut c = vec![first];
                c.extend(k[2..].iter().map(|x| {
                    if x.kind() == "," {
                        self.t(*x)
                    } else {
                        self.test(*x)
                    }
                }));
                r("expr_stmt", vec![r("testlist_star_expr", c)])
            }
            other => r(&format!("?{other}"), vec![]),
        };
        r("simple_stmt", vec![inner])
    }

    fn names(&self, k: &[Node]) -> Vec<N> {
        k.iter()
            .map(|x| {
                if x.kind() == "identifier" {
                    self.name(*x)
                } else {
                    self.t(*x)
                }
            })
            .collect()
    }

    fn expr_stmt(&mut self, k: &[Node]) -> N {
        if k.len() == 1 && k[0].kind() == "assignment" {
            return self.assignment(k[0]);
        }
        if k.len() == 1 && k[0].kind() == "augmented_assignment" {
            let a = kids(k[0]);
            let right = if a[2].kind() == "yield" {
                self.yield_expr(a[2])
            } else {
                self.testlist(&a[2..])
            };
            return r(
                "expr_stmt",
                vec![self.tse(&a[..1]), r("augassign", vec![self.t(a[1])]), right],
            );
        }
        r("expr_stmt", vec![self.tse(k)])
    }

    fn assignment(&mut self, n: Node) -> N {
        let mut children = Vec::new();
        let mut current = n;
        loop {
            let a = kids(current);
            children.push(self.tse(&a[..1]));
            if let Some(colon) = a.iter().position(|x| x.kind() == ":") {
                let mut ann = vec![self.t(a[colon]), self.test(a[colon + 1])];
                if a.len() > colon + 3 {
                    ann.push(self.t(a[colon + 2]));
                    ann.push(self.test(a[colon + 3]));
                }
                children.push(r("annassign", ann));
                break;
            }
            children.push(self.t(a[1]));
            let right = a[2];
            if right.kind() == "assignment" {
                current = right;
                continue;
            }
            children.push(if right.kind() == "yield" {
                self.yield_expr(right)
            } else {
                self.tse(&[right])
            });
            break;
        }
        r("expr_stmt", children)
    }

    fn import_name(&self, k: &[Node]) -> N {
        let items = k[1..]
            .iter()
            .map(|x| {
                if x.kind() == "," {
                    self.t(*x)
                } else {
                    self.dotted_as_name(*x)
                }
            })
            .collect();
        r(
            "import_name",
            vec![self.t(k[0]), r("dotted_as_names", items)],
        )
    }

    fn dotted_as_name(&self, n: Node) -> N {
        if n.kind() == "aliased_import" {
            let a = kids(n);
            return r(
                "dotted_as_name",
                vec![self.dotted_name(a[0]), self.t(a[1]), self.name(a[2])],
            );
        }
        r("dotted_as_name", vec![self.dotted_name(n)])
    }

    fn dotted_name(&self, n: Node) -> N {
        if n.child_count() == 0 {
            // `from __future__ import ...`: tree-sitter makes `__future__` a keyword token.
            let tok = self.src.tok("NAME".into(), n.start_byte(), n.end_byte());
            return r("dotted_name", vec![r("name", vec![N::Tok(tok)])]);
        }
        r("dotted_name", self.names(&kids(n)))
    }

    fn import_from(&self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0])];
        let module = k[1];
        if module.kind() == "relative_import" {
            for part in kids(module) {
                if part.kind() == "import_prefix" {
                    c.extend(self.dots(part));
                } else {
                    c.push(self.dotted_name(part));
                }
            }
        } else {
            c.push(self.dotted_name(module));
        }
        c.push(self.t(k[2]));
        let rest = &k[3..];
        if rest.len() == 1 && rest[0].kind() == "wildcard_import" {
            c.push(self.t(kids(rest[0])[0]));
            return r("import_from", c);
        }
        let (open, items, close) = match rest.first().map(|x| x.kind()) {
            Some("(") => (
                Some(rest[0]),
                &rest[1..rest.len() - 1],
                Some(rest[rest.len() - 1]),
            ),
            _ => (None, rest, None),
        };
        let names = items
            .iter()
            .map(|x| match x.kind() {
                "," => self.t(*x),
                "aliased_import" => {
                    let a = kids(*x);
                    r(
                        "import_as_name",
                        vec![self.name(kids(a[0])[0]), self.t(a[1]), self.name(a[2])],
                    )
                }
                _ => r("import_as_name", vec![self.name(kids(*x)[0])]),
            })
            .collect();
        c.extend(open.map(|o| self.t(o)));
        c.push(r("import_as_names", names));
        c.extend(close.map(|o| self.t(o)));
        r("import_from", c)
    }

    /// Relative-import dots: ANTLR lexes three dots in a row as one '...' token.
    fn dots(&self, prefix: Node) -> Vec<N> {
        let (start, end) = (prefix.start_byte(), prefix.end_byte());
        let text = &self.src.text[start..end];
        let mut out = Vec::new();
        let mut i = 0;
        while i < text.len() {
            if text[i..].starts_with("...") {
                out.push(N::Tok(self.src.tok(
                    "'...'".into(),
                    start + i,
                    start + i + 3,
                )));
                i += 3;
            } else if text[i..].starts_with('.') {
                out.push(N::Tok(self.src.tok("'.'".into(), start + i, start + i + 1)));
                i += 1;
            } else {
                i += 1;
            }
        }
        out
    }

    fn type_stmt(&self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0])];
        let left = unwrap(k[1]);
        if left.kind() == "generic_type" {
            let g = kids(left);
            c.push(self.name(g[0]));
            c.push(self.typeparams(g[1]));
        } else {
            c.push(self.name(left));
        }
        c.push(self.t(k[2]));
        c.push(self.test(k[3]));
        r("type_stmt", c)
    }

    fn compound(&mut self, n: Node) -> N {
        let k = kids(n);
        match n.kind() {
            "if_statement" => self.if_stmt(&k),
            "while_statement" => {
                let mut c = vec![
                    self.t(k[0]),
                    self.namedexpr_test(k[1]),
                    self.t(k[2]),
                    self.block(k[3], k[2]),
                ];
                c.extend(k[4..].iter().flat_map(|e| self.clause(*e)));
                r("while_stmt", c)
            }
            "for_statement" if k[0].kind() == "async" => {
                let f = self.for_stmt(&k[1..]);
                r("async_stmt", vec![self.t(k[0]), f])
            }
            "for_statement" => self.for_stmt(&k),
            "try_statement" => self.try_stmt(&k),
            "with_statement" if k[0].kind() == "async" => {
                let w = self.with_stmt(&k[1..]);
                r("async_stmt", vec![self.t(k[0]), w])
            }
            "with_statement" => self.with_stmt(&k),
            "function_definition" if k[0].kind() == "async" => {
                let f = self.funcdef(&k[1..]);
                r("async_stmt", vec![self.t(k[0]), f])
            }
            "function_definition" => self.funcdef(&k),
            "class_definition" => self.classdef(&k),
            "decorated_definition" => self.decorated(&k),
            "match_statement" => self.match_stmt(&k),
            other => r(&format!("?{other}"), vec![]),
        }
    }

    /// An `elif`, `else`, `except` or `finally` clause, flattened into its statement.
    fn clause(&mut self, n: Node) -> Vec<N> {
        let k = kids(n);
        match n.kind() {
            "elif_clause" => vec![
                self.t(k[0]),
                self.namedexpr_test(k[1]),
                self.t(k[2]),
                self.block(k[3], k[2]),
            ],
            "else_clause" | "finally_clause" => {
                vec![self.t(k[0]), self.t(k[1]), self.block(k[2], k[1])]
            }
            "except_clause" | "except_group_clause" => {
                let colon = k
                    .iter()
                    .position(|x| x.kind() == ":")
                    .expect("except colon");
                let mut head = Vec::new();
                for x in &k[..colon] {
                    match x.kind() {
                        "except" | "*" | "," | "as" => head.push(self.t(*x)),
                        "as_pattern" => {
                            let a = kids(*x);
                            head.push(self.test(a[0]));
                            head.push(self.t(a[1]));
                            head.push(self.name(unwrap(a[2])));
                        }
                        "identifier"
                            if head
                                .last()
                                .is_some_and(|h| matches!(h, N::Tok(t) if t.kind == "'as'")) =>
                        {
                            head.push(self.name(*x))
                        }
                        _ => head.push(self.test(*x)),
                    }
                }
                vec![
                    r("except_clause", head),
                    self.t(k[colon]),
                    self.block(k[colon + 1], k[colon]),
                ]
            }
            other => vec![r(&format!("?{other}"), vec![])],
        }
    }

    fn if_stmt(&mut self, k: &[Node]) -> N {
        let mut c = vec![
            self.t(k[0]),
            self.namedexpr_test(k[1]),
            self.t(k[2]),
            self.block(k[3], k[2]),
        ];
        c.extend(k[4..].iter().flat_map(|e| self.clause(*e)));
        r("if_stmt", c)
    }

    fn for_stmt(&mut self, k: &[Node]) -> N {
        let colon = k.iter().position(|x| x.kind() == ":").expect("for colon");
        let mut c = vec![
            self.t(k[0]),
            self.exprlist(&k[1..2]),
            self.t(k[2]),
            self.tse(&k[3..colon]),
        ];
        c.push(self.t(k[colon]));
        c.push(self.block(k[colon + 1], k[colon]));
        c.extend(k[colon + 2..].iter().flat_map(|e| self.clause(*e)));
        r("for_stmt", c)
    }

    fn try_stmt(&mut self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0]), self.t(k[1]), self.block(k[2], k[1])];
        c.extend(k[3..].iter().flat_map(|e| self.clause(*e)));
        r("try_stmt", c)
    }

    fn with_stmt(&mut self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0])];
        for x in kids(k[1]) {
            c.push(if x.kind() == "with_item" {
                self.with_item(x)
            } else {
                self.t(x)
            });
        }
        c.push(self.t(k[2]));
        c.push(self.block(k[3], k[2]));
        r("with_stmt", c)
    }

    fn with_item(&self, n: Node) -> N {
        let value = kids(n)[0];
        if value.kind() == "as_pattern" {
            let a = kids(value);
            return r(
                "with_item",
                vec![self.test(a[0]), self.t(a[1]), self.expr(unwrap(a[2]))],
            );
        }
        r("with_item", vec![self.test(value)])
    }

    fn funcdef(&mut self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0]), self.name(k[1])];
        let mut i = 2;
        if k[i].kind() == "type_parameter" {
            c.push(self.typeparams(k[i]));
            i += 1;
        }
        c.push(self.parameters(k[i]));
        i += 1;
        if k[i].kind() == "->" {
            c.push(self.t(k[i]));
            c.push(self.test(k[i + 1]));
            i += 2;
        }
        c.push(self.t(k[i]));
        c.push(self.block(k[i + 1], k[i]));
        r("funcdef", c)
    }

    fn classdef(&mut self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0]), self.name(k[1])];
        let mut i = 2;
        if k[i].kind() == "type_parameter" {
            c.push(self.typeparams(k[i]));
            i += 1;
        }
        if k[i].kind() == "argument_list" {
            let a = kids(k[i]);
            c.push(self.t(a[0]));
            if a.len() > 2 {
                c.push(self.arglist(&a[1..a.len() - 1]));
            }
            c.push(self.t(a[a.len() - 1]));
            i += 1;
        }
        c.push(self.t(k[i]));
        c.push(self.block(k[i + 1], k[i]));
        r("classdef", c)
    }

    fn decorated(&mut self, k: &[Node]) -> N {
        let mut decorators = Vec::new();
        for d in &k[..k.len() - 1] {
            let a = kids(*d);
            let at = self.t(a[0]);
            let expr = self.namedexpr_test(a[1]);
            decorators.push(r("decorator", vec![at, expr, self.take("NEWLINE")]));
        }
        let def = k[k.len() - 1];
        let dk = kids(def);
        let inner = match def.kind() {
            "class_definition" => self.classdef(&dk),
            _ if dk[0].kind() == "async" => {
                let f = self.funcdef(&dk[1..]);
                r("async_funcdef", vec![self.t(dk[0]), f])
            }
            _ => self.funcdef(&dk),
        };
        r("decorated", vec![r("decorators", decorators), inner])
    }

    /// A suite: simple statements on the colon's line, or NEWLINE INDENT stmt+ DEDENT.
    fn block(&mut self, block: Node, colon: Node) -> N {
        let body = kids(block);
        let groups = statements(&body);
        if body
            .first()
            .is_some_and(|s| s.start_position().row == colon.start_position().row)
        {
            return r("block", vec![self.simple_stmts(&groups[0])]);
        }
        let mut c = vec![self.take("NEWLINE"), self.take("INDENT")];
        for group in &groups {
            c.push(self.stmt(group));
        }
        c.push(self.take("DEDENT"));
        r("block", c)
    }

    fn match_stmt(&mut self, k: &[Node]) -> N {
        let colon = k.iter().position(|x| x.kind() == ":").expect("match colon");
        let mut c = vec![self.t(k[0]), self.subject(&k[1..colon]), self.t(k[colon])];
        c.push(self.take("NEWLINE"));
        c.push(self.take("INDENT"));
        for case in kids(k[colon + 1]) {
            c.push(self.case_block(case));
        }
        c.push(self.take("DEDENT"));
        r("match_stmt", c)
    }

    fn subject(&self, k: &[Node]) -> N {
        if k.len() == 1 {
            return r("subject_expr", vec![self.namedexpr_test(k[0])]);
        }
        let first = self.star_named(k[0]);
        let rest: Vec<N> = k[1..]
            .iter()
            .map(|x| {
                if x.kind() == "," {
                    self.t(*x)
                } else {
                    self.star_named(*x)
                }
            })
            .collect();
        let mut c = vec![first];
        let mut it = rest.into_iter();
        if let Some(comma) = it.next() {
            c.push(comma);
        }
        let tail: Vec<N> = it.collect();
        if !tail.is_empty() {
            c.push(r("star_named_expressions", tail));
        }
        r("subject_expr", c)
    }

    fn star_named(&self, n: Node) -> N {
        if n.kind() == "list_splat" {
            let a = kids(n);
            return r("star_named_expression", vec![self.t(a[0]), self.expr(a[1])]);
        }
        r("star_named_expression", vec![self.namedexpr_test(n)])
    }

    fn case_block(&mut self, case: Node) -> N {
        let k = kids(case);
        let colon = k.iter().position(|x| x.kind() == ":").expect("case colon");
        let mut c = vec![self.t(k[0])];
        let mut patterns: Vec<Node> = Vec::new();
        let mut guard = None;
        for x in &k[1..colon] {
            if x.kind() == "if_clause" {
                guard = Some(*x);
            } else {
                patterns.push(*x);
            }
        }
        c.push(self.patterns(&patterns));
        if let Some(g) = guard {
            let a = kids(g);
            c.push(r("guard", vec![self.t(a[0]), self.test(a[1])]));
        }
        c.push(self.t(k[colon]));
        c.push(self.block(k[colon + 1], k[colon]));
        r("case_block", c)
    }

    fn patterns(&self, k: &[Node]) -> N {
        if k.len() == 1 {
            return r("patterns", vec![self.pattern(k[0])]);
        }
        let mut items = Vec::new();
        for x in k {
            items.push(if x.kind() == "," {
                self.t(*x)
            } else {
                self.maybe_star(*x)
            });
        }
        let first = items.remove(0);
        let comma = items.remove(0);
        let mut open = vec![first, comma];
        if !items.is_empty() {
            open.push(r("maybe_sequence_pattern", items));
        }
        r("patterns", vec![r("open_sequence_pattern", open)])
    }

    fn pattern(&self, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        if inner.len() == 1 && inner[0].kind() == "as_pattern" {
            let a = kids(inner[0]);
            let target = r("pattern_capture_target", vec![self.name(unwrap(a[2]))]);
            return r(
                "pattern",
                vec![r(
                    "as_pattern",
                    vec![self.or_pattern(a[0]), self.t(a[1]), target],
                )],
            );
        }
        r("pattern", vec![self.or_pattern(n)])
    }

    fn or_pattern(&self, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        if inner.len() == 1 && inner[0].kind() == "union_pattern" {
            let parts = kids(inner[0])
                .into_iter()
                .map(|x| {
                    if x.kind() == "|" {
                        self.t(x)
                    } else {
                        self.closed(x)
                    }
                })
                .collect();
            return r("or_pattern", parts);
        }
        r("or_pattern", vec![self.closed(n)])
    }

    fn closed(&self, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        let x = inner[0];
        let body = match x.kind() {
            // ANTLR tries capture_pattern before wildcard_pattern, and `name` accepts '_'.
            "_" => r(
                "capture_pattern",
                vec![r("pattern_capture_target", vec![self.name(x)])],
            ),
            "dotted_name" if kids(x).len() == 1 => r(
                "capture_pattern",
                vec![r("pattern_capture_target", vec![self.name(kids(x)[0])])],
            ),
            "dotted_name" => r("value_pattern", vec![r("attr", self.names(&kids(x)))]),
            "list_pattern" | "tuple_pattern" => {
                let a = kids(x);
                let mut c = vec![self.t(a[0])];
                if a.len() > 2 {
                    let items = a[1..a.len() - 1]
                        .iter()
                        .map(|y| {
                            if y.kind() == "," {
                                self.t(*y)
                            } else {
                                self.maybe_star(*y)
                            }
                        })
                        .collect();
                    c.push(r("maybe_sequence_pattern", items));
                }
                c.push(self.t(a[a.len() - 1]));
                r("sequence_pattern", c)
            }
            "class_pattern" => self.class_pattern(x),
            "integer" | "float" => r("literal_pattern", vec![r("signed_number", vec![self.t(x)])]),
            "string" | "concatenated_string" => {
                let parts = if x.kind() == "string" {
                    vec![x]
                } else {
                    kids(x)
                };
                r(
                    "literal_pattern",
                    vec![r("strings", parts.iter().map(|p| self.t(*p)).collect())],
                )
            }
            "none" | "true" | "false" => r("literal_pattern", vec![self.t(x)]),
            other => r(&format!("?{other}"), vec![]),
        };
        r("closed_pattern", vec![body])
    }

    fn class_pattern(&self, n: Node) -> N {
        let a = kids(n);
        let ids = kids(a[0]);
        let head = if ids.len() == 1 {
            r("name_or_attr", vec![self.name(ids[0])])
        } else {
            r("name_or_attr", vec![r("attr", self.names(&ids))])
        };
        let mut c = vec![head, self.t(a[1])];
        let items = &a[2..a.len() - 1];
        let keyword = |x: &Node| {
            kids(*x)
                .first()
                .is_some_and(|y| y.kind() == "keyword_pattern")
        };
        let (mut pos, mut kw) = (Vec::new(), Vec::new());
        for (i, x) in items.iter().enumerate() {
            if x.kind() == "," {
                let next_kw = items.get(i + 1).is_some_and(keyword);
                let prev_kw = i > 0 && keyword(&items[i - 1]);
                match (prev_kw, items.get(i + 1)) {
                    (true, Some(_)) => kw.push(self.t(*x)),
                    (false, Some(_)) if !next_kw => pos.push(self.t(*x)),
                    _ => {
                        if !pos.is_empty() {
                            c.push(r("positional_patterns", std::mem::take(&mut pos)));
                        }
                        if !kw.is_empty() {
                            c.push(r("keyword_patterns", std::mem::take(&mut kw)));
                        }
                        c.push(self.t(*x));
                    }
                }
            } else if keyword(x) {
                let p = kids(kids(*x)[0]);
                kw.push(r(
                    "keyword_pattern",
                    vec![self.name(p[0]), self.t(p[1]), self.pattern(p[2])],
                ));
            } else {
                pos.push(self.pattern(*x));
            }
        }
        if !pos.is_empty() {
            c.push(r("positional_patterns", pos));
        }
        if !kw.is_empty() {
            c.push(r("keyword_patterns", kw));
        }
        c.push(self.t(a[a.len() - 1]));
        r("class_pattern", c)
    }

    fn maybe_star(&self, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        if inner[0].kind() == "splat_pattern" {
            let a = kids(inner[0]);
            let target = r("pattern_capture_target", vec![self.name(a[1])]);
            return r(
                "maybe_star_pattern",
                vec![r("star_pattern", vec![self.t(a[0]), target])],
            );
        }
        r("maybe_star_pattern", vec![self.pattern(n)])
    }

    // ----- parameters

    fn parameters(&self, n: Node) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        if a.len() > 2 {
            c.push(r("typedargslist", self.args(&a[1..a.len() - 1], "tfpdef")));
        }
        c.push(self.t(a[a.len() - 1]));
        r("parameters", c)
    }

    fn args(&self, items: &[Node], def: &str) -> Vec<N> {
        let mut out = Vec::new();
        for p in items {
            let a = kids(*p);
            match p.kind() {
                "," => out.push(self.t(*p)),
                "identifier" => out.push(r(def, vec![self.name(*p)])),
                "typed_parameter" => {
                    if a[0].kind() == "list_splat_pattern"
                        || a[0].kind() == "dictionary_splat_pattern"
                    {
                        let s = kids(a[0]);
                        out.push(self.t(s[0]));
                        out.push(r(
                            def,
                            vec![self.name(s[1]), self.t(a[1]), self.annotation(a[2])],
                        ));
                    } else {
                        out.push(r(
                            def,
                            vec![self.name(a[0]), self.t(a[1]), self.annotation(a[2])],
                        ));
                    }
                }
                "default_parameter" => {
                    out.push(r(def, vec![self.name(a[0])]));
                    out.push(self.t(a[1]));
                    out.push(self.test(a[2]));
                }
                "typed_default_parameter" => {
                    out.push(r(
                        def,
                        vec![self.name(a[0]), self.t(a[1]), self.annotation(a[2])],
                    ));
                    out.push(self.t(a[3]));
                    out.push(self.test(a[4]));
                }
                "list_splat_pattern" | "dictionary_splat_pattern" => {
                    out.push(self.t(a[0]));
                    out.push(r(def, vec![self.name(a[1])]));
                }
                "keyword_separator" | "positional_separator" => out.push(self.t(a[0])),
                other => out.push(r(&format!("?{other}"), vec![])),
            }
        }
        out
    }

    /// A parameter annotation: `test`, or `star_expr` for `*args: *Ts`.
    fn annotation(&self, n: Node) -> N {
        let inner = unwrap(n);
        if inner.kind() == "list_splat" || inner.kind() == "splat_type" {
            let a = kids(inner);
            return r("star_expr", vec![self.t(a[0]), self.expr(unwrap(a[1]))]);
        }
        if let Some(star) = self.splat_chain(inner) {
            return star;
        }
        self.test(n)
    }

    /// tree-sitter binds `*f(x)`, `*t[i]` and `*a.b` as a call, subscript or attribute of `*f`;
    /// Python and ANTLR bind the star last: star_expr['*' expr[atom_expr[f trailer...]]].
    fn splat_chain(&self, n: Node) -> Option<N> {
        let mut base = n;
        while matches!(base.kind(), "call" | "subscript" | "attribute") {
            base = kids(base)[0];
        }
        if base == n || base.kind() != "list_splat" {
            return None;
        }
        let star = kids(base);
        let atom_expr = self.atom_expr_from(n, Some(star[1]));
        Some(r(
            "star_expr",
            vec![self.t(star[0]), r("expr", vec![atom_expr])],
        ))
    }

    fn typeparams(&self, n: Node) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        for x in &a[1..a.len() - 1] {
            if x.kind() == "," {
                c.push(self.t(*x));
                continue;
            }
            let inner = unwrap(*x);
            c.push(match inner.kind() {
                "constrained_type" => {
                    let p = kids(inner);
                    r(
                        "typeparam",
                        vec![self.name(unwrap(p[0])), self.t(p[1]), self.test(p[2])],
                    )
                }
                "splat_type" => {
                    let p = kids(inner);
                    r("typeparam", vec![self.t(p[0]), self.name(p[1])])
                }
                _ => r("typeparam", vec![self.name(inner)]),
            });
        }
        c.push(self.t(a[a.len() - 1]));
        r("typeparams", c)
    }

    // ----- expressions

    fn yield_expr(&self, n: Node) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        if a.len() > 1 {
            if a[1].kind() == "from" {
                c.push(r("yield_arg", vec![self.t(a[1]), self.test(a[2])]));
            } else {
                c.push(r("yield_arg", vec![self.tse(&a[1..])]));
            }
        }
        r("yield_expr", c)
    }

    /// Elements of a comma list, whether given flat or as one expression_list/pattern_list.
    fn flat<'t>(k: &[Node<'t>]) -> Vec<Node<'t>> {
        if k.len() == 1 && matches!(k[0].kind(), "expression_list" | "pattern_list") {
            return kids(k[0]);
        }
        k.to_vec()
    }

    fn tse(&self, k: &[Node]) -> N {
        let items = Self::flat(k)
            .into_iter()
            .map(|x| match x.kind() {
                "," => self.t(x),
                "list_splat" | "list_splat_pattern" => self.star_expr(x),
                _ => self.test(x),
            })
            .collect();
        r("testlist_star_expr", items)
    }

    fn testlist(&self, k: &[Node]) -> N {
        let items = Self::flat(k)
            .into_iter()
            .map(|x| {
                if x.kind() == "," {
                    self.t(x)
                } else {
                    self.test(x)
                }
            })
            .collect();
        r("testlist", items)
    }

    fn exprlist(&self, k: &[Node]) -> N {
        let items = Self::flat(k)
            .into_iter()
            .map(|x| match x.kind() {
                "," => self.t(x),
                "list_splat" | "list_splat_pattern" => self.star_expr(x),
                _ => self.expr(x),
            })
            .collect();
        r("exprlist", items)
    }

    fn star_expr(&self, n: Node) -> N {
        let a = kids(n);
        r("star_expr", vec![self.t(a[0]), self.expr(a[1])])
    }

    fn namedexpr_test(&self, n: Node) -> N {
        let n = unwrap(n);
        if n.kind() == "named_expression" {
            let a = kids(n);
            return r(
                "namedexpr_test",
                vec![self.test(a[0]), self.t(a[1]), self.test(a[2])],
            );
        }
        r("namedexpr_test", vec![self.test(n)])
    }

    /// An element of testlist_comp, dictorsetmaker or subscript: namedexpr_test or star_expr.
    fn element(&self, n: Node) -> N {
        if let Some(star) = self.splat_chain(n) {
            return star;
        }
        if n.kind() == "list_splat" || n.kind() == "list_splat_pattern" {
            return self.star_expr(n);
        }
        self.namedexpr_test(n)
    }

    fn test(&self, n: Node) -> N {
        let n = unwrap(n);
        match n.kind() {
            "conditional_expression" => {
                let a = kids(n);
                r(
                    "test",
                    vec![
                        self.or_test(a[0]),
                        self.t(a[1]),
                        self.or_test(a[2]),
                        self.t(a[3]),
                        self.test(a[4]),
                    ],
                )
            }
            "lambda" => r("test", vec![self.lambdef(n, "lambdef", false)]),
            _ => r("test", vec![self.or_test(n)]),
        }
    }

    fn lambdef(&self, n: Node, kind: &str, nocond: bool) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        let mut i = 1;
        if a[i].kind() == "lambda_parameters" {
            c.push(r("varargslist", self.args(&kids(a[i]), "vfpdef")));
            i += 1;
        }
        c.push(self.t(a[i]));
        c.push(if nocond {
            self.test_nocond(a[i + 1])
        } else {
            self.test(a[i + 1])
        });
        r(kind, c)
    }

    fn test_nocond(&self, n: Node) -> N {
        if n.kind() == "lambda" {
            return r("test_nocond", vec![self.lambdef(n, "lambdef_nocond", true)]);
        }
        r("test_nocond", vec![self.or_test(n)])
    }

    /// Flattens a chain of one boolean operator: `a or b or c` is one node in ANTLR.
    fn chain<'t>(&self, n: Node<'t>, op: &str, out: &mut Vec<Node<'t>>) {
        if n.kind() == "boolean_operator" && self.src.text(kids(n)[1]) == op {
            let a = kids(n);
            self.chain(a[0], op, out);
            out.push(a[1]);
            self.chain(a[2], op, out);
        } else {
            out.push(n);
        }
    }

    fn or_test(&self, n: Node) -> N {
        let mut parts = Vec::new();
        self.chain(n, "or", &mut parts);
        let c = parts
            .into_iter()
            .map(|x| {
                if x.kind() == "or" {
                    self.t(x)
                } else {
                    self.and_test(x)
                }
            })
            .collect();
        r("or_test", c)
    }

    fn and_test(&self, n: Node) -> N {
        let mut parts = Vec::new();
        self.chain(n, "and", &mut parts);
        let c = parts
            .into_iter()
            .map(|x| {
                if x.kind() == "and" {
                    self.t(x)
                } else {
                    self.not_test(x)
                }
            })
            .collect();
        r("and_test", c)
    }

    fn not_test(&self, n: Node) -> N {
        if n.kind() == "not_operator" {
            let a = kids(n);
            return r("not_test", vec![self.t(a[0]), self.not_test(a[1])]);
        }
        r("not_test", vec![self.comparison(n)])
    }

    fn comparison(&self, n: Node) -> N {
        if n.kind() != "comparison_operator" {
            return r("comparison", vec![self.expr(n)]);
        }
        let c = kids(n)
            .into_iter()
            .map(|x| {
                if x.is_named() {
                    self.expr(x)
                } else {
                    r("comp_op", self.words(x))
                }
            })
            .collect();
        r("comparison", c)
    }

    fn expr(&self, n: Node) -> N {
        let n = unwrap(n);
        match n.kind() {
            "binary_operator" | "union_type" => {
                let a = kids(n);
                r("expr", vec![self.expr(a[0]), self.t(a[1]), self.expr(a[2])])
            }
            "unary_operator" => {
                let mut c = Vec::new();
                let mut current = n;
                while current.kind() == "unary_operator" {
                    let a = kids(current);
                    c.push(self.t(a[0]));
                    current = a[1];
                }
                c.push(self.expr(current));
                r("expr", c)
            }
            _ => r("expr", vec![self.atom_expr(n)]),
        }
    }

    fn atom_expr(&self, n: Node) -> N {
        self.atom_expr_from(n, None)
    }

    /// atom_expr of a call/attribute/subscript chain; `splat_base` replaces a misparsed `*base`.
    fn atom_expr_from(&self, n: Node, splat_base: Option<Node>) -> N {
        let mut trailers = Vec::new();
        let mut base = n;
        let mut prefix = Vec::new();
        if base.kind() == "await" {
            let a = kids(base);
            prefix.push(self.t(a[0]));
            base = a[1];
        }
        loop {
            let a = kids(base);
            match base.kind() {
                "attribute" => {
                    trailers.push(r("trailer", vec![self.t(a[1]), self.name(a[2])]));
                    base = a[0];
                }
                "call" => {
                    trailers.push(self.call_trailer(a[1]));
                    base = a[0];
                }
                "subscript" => {
                    trailers.push(self.subscript_trailer(&a[1..]));
                    base = a[0];
                }
                "generic_type" => {
                    let p = kids(a[1]);
                    trailers.push(self.subscript_trailer(&p));
                    base = a[0];
                }
                _ => break,
            }
        }
        trailers.reverse();
        let mut c = prefix;
        c.push(self.atom(splat_base.unwrap_or(base)));
        c.extend(trailers);
        r("atom_expr", c)
    }

    fn call_trailer(&self, args: Node) -> N {
        let a = kids(args);
        if args.kind() == "generator_expression" {
            let body = self.element(a[1]);
            let comp = self.comp_for(&a[2..a.len() - 1]);
            let arg = r("argument", vec![body, comp]);
            return r(
                "trailer",
                vec![
                    self.t(a[0]),
                    r("arglist", vec![arg]),
                    self.t(a[a.len() - 1]),
                ],
            );
        }
        let mut c = vec![self.t(a[0])];
        if a.len() > 2 {
            c.push(self.arglist(&a[1..a.len() - 1]));
        }
        c.push(self.t(a[a.len() - 1]));
        r("trailer", c)
    }

    /// The bracket tokens and items of a subscript, from '[' to ']'.
    fn subscript_trailer(&self, a: &[Node]) -> N {
        let items = a[1..a.len() - 1]
            .iter()
            .map(|x| match x.kind() {
                "," => self.t(*x),
                "slice" => r("subscript_", self.slice(*x)),
                _ => r("subscript_", vec![self.element(unwrap(*x))]),
            })
            .collect();
        r(
            "trailer",
            vec![
                self.t(a[0]),
                r("subscriptlist", items),
                self.t(a[a.len() - 1]),
            ],
        )
    }

    fn slice(&self, n: Node) -> Vec<N> {
        let a = kids(n);
        let mut out = Vec::new();
        let mut colons = 0;
        let mut sliceop: Vec<N> = Vec::new();
        for x in a {
            if x.kind() == ":" {
                colons += 1;
            }
            let item = if x.is_named() {
                self.test(x)
            } else {
                self.t(x)
            };
            if colons >= 2 {
                sliceop.push(item);
            } else {
                out.push(item);
            }
        }
        if !sliceop.is_empty() {
            out.push(r("sliceop", sliceop));
        }
        out
    }

    fn arglist(&self, items: &[Node]) -> N {
        let c = items
            .iter()
            .map(|x| {
                let a = kids(*x);
                match x.kind() {
                    "," => self.t(*x),
                    "keyword_argument" => r(
                        "argument",
                        vec![self.test(a[0]), self.t(a[1]), self.test(a[2])],
                    ),
                    "list_splat" | "dictionary_splat" => {
                        r("argument", vec![self.t(a[0]), self.test(a[1])])
                    }
                    _ => r("argument", vec![self.namedexpr_test(*x)]),
                }
            })
            .collect();
        r("arglist", c)
    }

    fn comp_for(&self, clauses: &[Node]) -> N {
        let a = kids(clauses[0]);
        let mut c = Vec::new();
        let mut i = 0;
        if a[0].kind() == "async" {
            c.push(self.t(a[0]));
            i = 1;
        }
        let in_at = a
            .iter()
            .position(|x| x.kind() == "in")
            .expect("comprehension in");
        c.push(self.t(a[i]));
        c.push(self.exprlist(&a[i + 1..in_at]));
        c.push(self.t(a[in_at]));
        c.push(self.or_test(a[in_at + 1]));
        if clauses.len() > 1 {
            c.push(self.comp_iter(&clauses[1..]));
        }
        r("comp_for", c)
    }

    fn comp_iter(&self, clauses: &[Node]) -> N {
        if clauses[0].kind() == "for_in_clause" {
            return r("comp_iter", vec![self.comp_for(clauses)]);
        }
        let a = kids(clauses[0]);
        let mut c = vec![self.t(a[0]), self.test_nocond(a[1])];
        if clauses.len() > 1 {
            c.push(self.comp_iter(&clauses[1..]));
        }
        r("comp_iter", vec![r("comp_if", c)])
    }

    fn atom(&self, n: Node) -> N {
        let a = kids(n);
        match n.kind() {
            "identifier" => r("atom", vec![self.name(n)]),
            "concatenated_string" => r("atom", a.iter().map(|s| self.t(*s)).collect()),
            "parenthesized_expression" if a[1].kind() == "yield" => r(
                "atom",
                vec![self.t(a[0]), self.yield_expr(a[1]), self.t(a[2])],
            ),
            "parenthesized_expression" => r(
                "atom",
                vec![
                    self.t(a[0]),
                    r("testlist_comp", vec![self.element(a[1])]),
                    self.t(a[2]),
                ],
            ),
            "tuple" | "list" | "tuple_pattern" | "list_pattern" => {
                let mut c = vec![self.t(a[0])];
                if a.len() > 2 {
                    let items = a[1..a.len() - 1]
                        .iter()
                        .map(|x| {
                            if x.kind() == "," {
                                self.t(*x)
                            } else {
                                self.element(*x)
                            }
                        })
                        .collect();
                    c.push(r("testlist_comp", items));
                }
                c.push(self.t(a[a.len() - 1]));
                r("atom", c)
            }
            "generator_expression" | "list_comprehension" => {
                let tc = r(
                    "testlist_comp",
                    vec![self.element(a[1]), self.comp_for(&a[2..a.len() - 1])],
                );
                r("atom", vec![self.t(a[0]), tc, self.t(a[a.len() - 1])])
            }
            "set" | "dictionary" => {
                let mut c = vec![self.t(a[0])];
                if a.len() > 2 {
                    let items = a[1..a.len() - 1]
                        .iter()
                        .flat_map(|x| self.maker_item(*x))
                        .collect();
                    c.push(r("dictorsetmaker", items));
                }
                c.push(self.t(a[a.len() - 1]));
                r("atom", c)
            }
            "set_comprehension" | "dictionary_comprehension" => {
                let mut items = self.maker_item(a[1]);
                items.push(self.comp_for(&a[2..a.len() - 1]));
                r(
                    "atom",
                    vec![
                        self.t(a[0]),
                        r("dictorsetmaker", items),
                        self.t(a[a.len() - 1]),
                    ],
                )
            }
            _ => r("atom", vec![self.t(n)]),
        }
    }

    fn maker_item(&self, n: Node) -> Vec<N> {
        let a = kids(n);
        match n.kind() {
            "," => vec![self.t(n)],
            "pair" => vec![self.test(a[0]), self.t(a[1]), self.test(a[2])],
            "dictionary_splat" => vec![self.t(a[0]), self.expr(a[1])],
            _ => vec![self.element(n)],
        }
    }
}

/// ANTLR lexes the soft keywords as their own tokens; `name` accepts them.
fn name_kind(text: &str) -> String {
    match text {
        "match" | "case" | "type" | "_" => format!("'{text}'"),
        _ => "NAME".into(),
    }
}

/// Groups the statements of a module or block: simple statements joined by ';' form one group.
fn statements<'t>(body: &[Node<'t>]) -> Vec<Vec<Node<'t>>> {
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
            groups.last_mut().expect("group").push(*node);
        } else {
            groups.push(vec![*node]);
        }
        joining = None;
    }
    groups
}
