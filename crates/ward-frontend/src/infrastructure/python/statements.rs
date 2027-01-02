//! Statements: simple and compound.

use super::builder::{B, SIMPLE, index_of, kids, r, statements, unwrap};
use ward_frontend_core::infrastructure::source::N;
use tree_sitter::Node;

/// Where the assigned value sits after the colon of an annotated assignment: `: type = value`.
const ANNASSIGN_VALUE_AT: usize = 3;
/// The parts of `from module import` before the imported names.
const IMPORT_FROM_HEAD: usize = 3;
/// The parts of `if test : block` and `while test : block` before their further clauses.
const CONDITIONAL_HEAD_PARTS: usize = 4;
/// The parts of `try : block` before its clauses.
const TRY_HEAD_PARTS: usize = 3;
/// The parts of `pattern as name`.
const AS_PATTERN_PARTS: usize = 3;

// Files and simple statements.
impl B<'_, '_> {
    pub(super) fn file_input(&mut self, module: Node) -> N {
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
        r(self.src, "file_input", children)
    }

    pub(super) fn stmt(&mut self, group: &[Node]) -> N {
        if SIMPLE.contains(&group[0].kind()) {
            return r(self.src, "stmt", vec![self.simple_stmts(group)]);
        }
        r(self.src,
            "stmt",
            vec![r(self.src, "compound_stmt", vec![self.compound(group[0])])],
        )
    }

    pub(super) fn simple_stmts(&mut self, group: &[Node]) -> N {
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
        r(self.src, "simple_stmts", children)
    }

    pub(super) fn simple_stmt(&mut self, n: Node) -> N {
        let k = kids(n);
        let inner = match n.kind() {
            "expression_statement" if k.len() == 1 && k[0].kind() == "yield" => r(self.src,
                "flow_stmt",
                vec![r(self.src, "yield_stmt", vec![self.yield_expr(k[0])])],
            ),
            "expression_statement" => self.expr_stmt(&k),
            "return_statement" => {
                let mut c = vec![self.t(k[0])];
                if k.len() > 1 {
                    c.push(self.tse(&k[1..]));
                }
                r(self.src, "flow_stmt", vec![r(self.src, "return_stmt", c)])
            }
            "pass_statement" => r(self.src, "pass_stmt", vec![self.t(k[0])]),
            "break_statement" => r(self.src, "flow_stmt", vec![r(self.src, "break_stmt", vec![self.t(k[0])])]),
            "continue_statement" => r(self.src, "flow_stmt", vec![r(self.src, "continue_stmt", vec![self.t(k[0])])]),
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
                r(self.src, "flow_stmt", vec![r(self.src, "raise_stmt", c)])
            }
            "import_statement" => r(self.src, "import_stmt", vec![self.import_name(&k)]),
            "import_from_statement" | "future_import_statement" => {
                r(self.src, "import_stmt", vec![self.import_from(&k)])
            }
            "global_statement" => r(self.src, "global_stmt", self.names(&k)),
            "nonlocal_statement" => r(self.src, "nonlocal_stmt", self.names(&k)),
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
                r(self.src, "assert_stmt", c)
            }
            "delete_statement" => r(self.src, "del_stmt", vec![self.t(k[0]), self.exprlist(&k[1..])]),
            "type_alias_statement" => self.type_stmt(&k),
            // tree-sitter keeps the Python 2 `print >> f, x`; Python3Parser.g4 reads it as a tuple
            // whose first item shifts the name `print`.
            "print_statement" if k.get(1).is_some_and(|x| x.kind() == "chevron") => {
                let chevron = kids(k[1]);
                let word = N::Tok(
                    self.src
                        .tok("NAME", k[0].start_byte(), k[0].end_byte()),
                );
                let print = r(self.src,
                    "expr",
                    vec![r(self.src, "atom_expr", vec![r(self.src, "atom", vec![r(self.src, "name", vec![word])])])],
                );
                let first = r(self.src,
                    "expr",
                    vec![print, self.t(chevron[0]), self.expr(chevron[1])],
                );
                let first = r(self.src,
                    "test",
                    vec![r(self.src,
                        "or_test",
                        vec![r(self.src,
                            "and_test",
                            vec![r(self.src, "not_test", vec![r(self.src, "comparison", vec![first])])],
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
                r(self.src, "expr_stmt", vec![r(self.src, "testlist_star_expr", c)])
            }
            other => r(self.src, &format!("?{other}"), vec![]),
        };
        r(self.src, "simple_stmt", vec![inner])
    }

    pub(super) fn names(&self, k: &[Node]) -> Vec<N> {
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

    pub(super) fn expr_stmt(&mut self, k: &[Node]) -> N {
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
            return r(self.src,
                "expr_stmt",
                vec![self.tse(&a[..1]), r(self.src, "augassign", vec![self.t(a[1])]), right],
            );
        }
        r(self.src, "expr_stmt", vec![self.tse(k)])
    }

    pub(super) fn assignment(&mut self, n: Node) -> N {
        let mut children = Vec::new();
        let mut current = n;
        loop {
            let a = kids(current);
            children.push(self.tse(&a[..1]));
            if let Some(colon) = a.iter().position(|x| x.kind() == ":") {
                let mut ann = vec![self.t(a[colon]), self.test(a[colon + 1])];
                if a.len() > colon + ANNASSIGN_VALUE_AT {
                    ann.push(self.t(a[colon + 2]));
                    ann.push(self.test(a[colon + ANNASSIGN_VALUE_AT]));
                }
                children.push(r(self.src, "annassign", ann));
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
        r(self.src, "expr_stmt", children)
    }
}

// Imports and type statements.
impl B<'_, '_> {
    pub(super) fn import_name(&self, k: &[Node]) -> N {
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
        r(self.src,
            "import_name",
            vec![self.t(k[0]), r(self.src, "dotted_as_names", items)],
        )
    }

    pub(super) fn dotted_as_name(&self, n: Node) -> N {
        if n.kind() == "aliased_import" {
            let a = kids(n);
            return r(self.src,
                "dotted_as_name",
                vec![self.dotted_name(a[0]), self.t(a[1]), self.name(a[2])],
            );
        }
        r(self.src, "dotted_as_name", vec![self.dotted_name(n)])
    }

    pub(super) fn dotted_name(&self, n: Node) -> N {
        if n.child_count() == 0 {
            // `from __future__ import ...`: tree-sitter makes `__future__` a keyword token.
            let tok = self.src.tok("NAME", n.start_byte(), n.end_byte());
            return r(self.src, "dotted_name", vec![r(self.src, "name", vec![N::Tok(tok)])]);
        }
        r(self.src, "dotted_name", self.names(&kids(n)))
    }

    pub(super) fn import_from(&self, k: &[Node]) -> N {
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
        let rest = &k[IMPORT_FROM_HEAD..];
        if rest.len() == 1 && rest[0].kind() == "wildcard_import" {
            c.push(self.t(kids(rest[0])[0]));
            return r(self.src, "import_from", c);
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
                    r(self.src,
                        "import_as_name",
                        vec![self.name(kids(a[0])[0]), self.t(a[1]), self.name(a[2])],
                    )
                }
                _ => r(self.src, "import_as_name", vec![self.name(kids(*x)[0])]),
            })
            .collect();
        c.extend(open.map(|o| self.t(o)));
        c.push(r(self.src, "import_as_names", names));
        c.extend(close.map(|o| self.t(o)));
        r(self.src, "import_from", c)
    }

    /// Relative-import dots: ANTLR lexes three dots in a row as one '...' token.
    pub(super) fn dots(&self, prefix: Node) -> Vec<N> {
        let (start, end) = (prefix.start_byte(), prefix.end_byte());
        let text = &self.src.text[start..end];
        let mut out = Vec::new();
        let mut i = 0;
        while i < text.len() {
            if text[i..].starts_with("...") {
                out.push(N::Tok(self.src.tok(
                    "'...'",
                    start + i,
                    start + i + "...".len(),
                )));
                i += "...".len();
            } else if text[i..].starts_with('.') {
                out.push(N::Tok(self.src.tok("'.'", start + i, start + i + 1)));
                i += 1;
            } else {
                i += 1;
            }
        }
        out
    }

    pub(super) fn type_stmt(&self, k: &[Node]) -> N {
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
        r(self.src, "type_stmt", c)
    }
}

// Compound statements.
impl B<'_, '_> {
    pub(super) fn compound(&mut self, n: Node) -> N {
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
                c.extend(k[CONDITIONAL_HEAD_PARTS..].iter().flat_map(|e| self.clause(*e)));
                r(self.src, "while_stmt", c)
            }
            "for_statement" if k[0].kind() == "async" => {
                let f = self.for_stmt(&k[1..]);
                r(self.src, "async_stmt", vec![self.t(k[0]), f])
            }
            "for_statement" => self.for_stmt(&k),
            "try_statement" => self.try_stmt(&k),
            "with_statement" if k[0].kind() == "async" => {
                let w = self.with_stmt(&k[1..]);
                r(self.src, "async_stmt", vec![self.t(k[0]), w])
            }
            "with_statement" => self.with_stmt(&k),
            "function_definition" if k[0].kind() == "async" => {
                let f = self.funcdef(&k[1..]);
                r(self.src, "async_stmt", vec![self.t(k[0]), f])
            }
            "function_definition" => self.funcdef(&k),
            "class_definition" => self.classdef(&k),
            "decorated_definition" => self.decorated(&k),
            "match_statement" => self.match_stmt(&k),
            other => r(self.src, &format!("?{other}"), vec![]),
        }
    }

    /// An `elif`, `else`, `except` or `finally` clause, flattened into its statement.
    pub(super) fn clause(&mut self, n: Node) -> Vec<N> {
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
                let colon = index_of(&k, ":");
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
                    r(self.src, "except_clause", head),
                    self.t(k[colon]),
                    self.block(k[colon + 1], k[colon]),
                ]
            }
            other => vec![r(self.src, &format!("?{other}"), vec![])],
        }
    }

    pub(super) fn if_stmt(&mut self, k: &[Node]) -> N {
        let mut c = vec![
            self.t(k[0]),
            self.namedexpr_test(k[1]),
            self.t(k[2]),
            self.block(k[3], k[2]),
        ];
        c.extend(k[CONDITIONAL_HEAD_PARTS..].iter().flat_map(|e| self.clause(*e)));
        r(self.src, "if_stmt", c)
    }

    pub(super) fn for_stmt(&mut self, k: &[Node]) -> N {
        let colon = index_of(k, ":");
        let mut c = vec![
            self.t(k[0]),
            self.exprlist(&k[1..2]),
            self.t(k[2]),
            self.tse(&k[3..colon]),
        ];
        c.push(self.t(k[colon]));
        c.push(self.block(k[colon + 1], k[colon]));
        c.extend(k[colon + 2..].iter().flat_map(|e| self.clause(*e)));
        r(self.src, "for_stmt", c)
    }

    pub(super) fn try_stmt(&mut self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0]), self.t(k[1]), self.block(k[2], k[1])];
        c.extend(k[TRY_HEAD_PARTS..].iter().flat_map(|e| self.clause(*e)));
        r(self.src, "try_stmt", c)
    }
}

// with statements and definitions.
impl B<'_, '_> {
    pub(super) fn with_stmt(&mut self, k: &[Node]) -> N {
        let mut c = vec![self.t(k[0])];
        for x in kids(k[1]) {
            match parenthesized_item(x) {
                Some(parts) => c.extend(self.parenthesized_with_items(&parts)),
                None if x.kind() == "with_item" => c.push(self.with_item(x)),
                None => c.push(self.t(x)),
            }
        }
        c.push(self.t(k[2]));
        c.push(self.block(k[3], k[2]));
        r(self.src, "with_stmt", c)
    }

    /// The tokens and items of a parenthesized `with` that tree-sitter reads as one parenthesized
    /// expression or tuple of `as` patterns, as the grammar's multi-item form gives them.
    fn parenthesized_with_items(&self, parts: &[Node]) -> Vec<N> {
        parts
            .iter()
            .map(|part| {
                if part.kind() == "as_pattern" {
                    let a = kids(*part);
                    r(
                        self.src,
                        "with_item",
                        vec![self.test(a[0]), self.t(a[1]), self.expr(unwrap(a[2]))],
                    )
                } else {
                    self.t(*part)
                }
            })
            .collect()
    }

    pub(super) fn with_item(&self, n: Node) -> N {
        let value = kids(n)[0];
        if value.kind() == "as_pattern" {
            let a = kids(value);
            return r(self.src,
                "with_item",
                vec![self.test(a[0]), self.t(a[1]), self.expr(unwrap(a[2]))],
            );
        }
        r(self.src, "with_item", vec![self.test(value)])
    }

    pub(super) fn funcdef(&mut self, k: &[Node]) -> N {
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
        r(self.src, "funcdef", c)
    }

    pub(super) fn classdef(&mut self, k: &[Node]) -> N {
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
        r(self.src, "classdef", c)
    }

    pub(super) fn decorated(&mut self, k: &[Node]) -> N {
        let mut decorators = Vec::new();
        for d in &k[..k.len() - 1] {
            let a = kids(*d);
            let at = self.t(a[0]);
            let expr = self.namedexpr_test(a[1]);
            decorators.push(r(self.src, "decorator", vec![at, expr, self.take("NEWLINE")]));
        }
        let def = k[k.len() - 1];
        let dk = kids(def);
        let inner = match def.kind() {
            "class_definition" => self.classdef(&dk),
            _ if dk[0].kind() == "async" => {
                let f = self.funcdef(&dk[1..]);
                r(self.src, "async_funcdef", vec![self.t(dk[0]), f])
            }
            _ => self.funcdef(&dk),
        };
        r(self.src, "decorated", vec![r(self.src, "decorators", decorators), inner])
    }

    /// A suite: simple statements on the colon's line, or NEWLINE INDENT stmt+ DEDENT.
    pub(super) fn block(&mut self, block: Node, colon: Node) -> N {
        let body = kids(block);
        let groups = statements(&body);
        if body
            .first()
            .is_some_and(|s| s.start_position().row == colon.start_position().row)
        {
            return r(self.src, "block", vec![self.simple_stmts(&groups[0])]);
        }
        let mut c = vec![self.take("NEWLINE"), self.take("INDENT")];
        for group in &groups {
            c.push(self.stmt(group));
        }
        c.push(self.take("DEDENT"));
        r(self.src, "block", c)
    }
}

/// The `(`, the `as` patterns, the commas and the `)` of a `with` item that tree-sitter reads as
/// one parenthesized expression (`with (open() as handle):`) or a tuple (`with (a as x,):`), when
/// every element is an `as` pattern: that is a parenthesized clause of items, not a value.
fn parenthesized_item(item: Node) -> Option<Vec<Node>> {
    if item.kind() != "with_item" {
        return None;
    }
    let value = *kids(item).first()?;
    if !matches!(value.kind(), "parenthesized_expression" | "tuple") {
        return None;
    }
    let parts = kids(value);
    let patterns = parts.iter().filter(|part| part.kind() == "as_pattern");
    let others = parts
        .iter()
        .filter(|part| !matches!(part.kind(), "as_pattern" | "(" | ")" | ","));
    let shaped = patterns.clone().all(|pattern| kids(*pattern).len() == AS_PATTERN_PARTS);
    (patterns.count() > 0 && others.count() == 0 && shaped).then_some(parts)
}
