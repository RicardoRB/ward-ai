//! Match statements, patterns, parameters and annotations.

use super::builder::{B, index_of, kids, r, unwrap};
use ward_frontend_core::infrastructure::source::{N, Src};
use tree_sitter::Node;

/// The parts of a mapping pattern entry: the key, the `:` and the pattern.
const KEY_VALUE_PATTERN_PARTS: usize = 3;

// match statements.
impl B<'_, '_> {
    pub(super) fn match_stmt(&mut self, k: &[Node]) -> N {
        let colon = index_of(k, ":");
        let mut c = vec![self.t(k[0]), self.subject(&k[1..colon]), self.t(k[colon])];
        c.push(self.take("NEWLINE"));
        c.push(self.take("INDENT"));
        for case in kids(k[colon + 1]) {
            c.push(self.case_block(case));
        }
        c.push(self.take("DEDENT"));
        r(self.src, "match_stmt", c)
    }

    pub(super) fn subject(&self, k: &[Node]) -> N {
        if k.len() == 1 {
            return r(self.src, "subject_expr", vec![self.namedexpr_test(k[0])]);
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
            c.push(r(self.src, "star_named_expressions", tail));
        }
        r(self.src, "subject_expr", c)
    }

    pub(super) fn star_named(&self, n: Node) -> N {
        if n.kind() == "list_splat" {
            let a = kids(n);
            return r(self.src, "star_named_expression", vec![self.t(a[0]), self.expr(a[1])]);
        }
        r(self.src, "star_named_expression", vec![self.namedexpr_test(n)])
    }

    pub(super) fn case_block(&mut self, case: Node) -> N {
        let k = kids(case);
        let colon = index_of(&k, ":");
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
            c.push(r(self.src, "guard", vec![self.t(a[0]), self.test(a[1])]));
        }
        c.push(self.t(k[colon]));
        c.push(self.block(k[colon + 1], k[colon]));
        r(self.src, "case_block", c)
    }
}

// Patterns and alternatives.
impl B<'_, '_> {
    pub(super) fn patterns(&self, k: &[Node]) -> N {
        if k.len() == 1 {
            return r(self.src, "patterns", vec![self.pattern(k[0])]);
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
            open.push(r(self.src, "maybe_sequence_pattern", items));
        }
        r(self.src, "patterns", vec![r(self.src, "open_sequence_pattern", open)])
    }

    pub(super) fn pattern(&self, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        if inner.len() == 1 && inner[0].kind() == "as_pattern" {
            let a = kids(inner[0]);
            let target = r(self.src, "pattern_capture_target", vec![self.name(unwrap(a[2]))]);
            return r(self.src,
                "pattern",
                vec![r(self.src,
                    "as_pattern",
                    vec![self.or_pattern(a[0]), self.t(a[1]), target],
                )],
            );
        }
        r(self.src, "pattern", vec![self.or_pattern(n)])
    }

    pub(super) fn or_pattern(&self, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        if inner.len() == 1 && inner[0].kind() == "union_pattern" {
            return r(self.src, "or_pattern", self.alternatives(&kids(inner[0])));
        }
        if inner.len() == 2 && inner[0].kind() == "-" {
            return r(self.src, "or_pattern", self.alternatives(&inner));
        }
        r(self.src, "or_pattern", vec![self.closed(n)])
    }

    /// A `[...]` or `(...)` pattern. A parenthesized pattern without a comma is a group, and
    /// the items of a tuple start with an `open_sequence_pattern`.
    fn sequence(&self, x: Node, tuple: bool) -> N {
        let a = kids(x);
        let items = &a[1..a.len() - 1];
        let (open, close) = (self.t(a[0]), self.t(a[a.len() - 1]));
        if tuple && !items.is_empty() && items.iter().all(|y| y.kind() != ",") {
            return r(self.src, "group_pattern", vec![open, self.pattern(items[0]), close]);
        }
        let mut body = Vec::new();
        if !items.is_empty() {
            body.push(if tuple {
                self.open_sequence(items)
            } else {
                self.maybe_sequence(items)
            });
        }
        body.insert(0, open);
        body.push(close);
        r(self.src, "sequence_pattern", body)
    }

    fn open_sequence(&self, items: &[Node]) -> N {
        let mut parts = vec![self.maybe_star(items[0]), self.t(items[1])];
        if items.len() > 2 {
            parts.push(self.maybe_sequence(&items[2..]));
        }
        r(self.src, "open_sequence_pattern", parts)
    }

    fn maybe_sequence(&self, items: &[Node]) -> N {
        let parts = items
            .iter()
            .map(|y| {
                if y.kind() == "," {
                    self.t(*y)
                } else {
                    self.maybe_star(*y)
                }
            })
            .collect();
        r(self.src, "maybe_sequence_pattern", parts)
    }

    /// The alternatives of a union: a `-` belongs to the number that follows it.
    fn alternatives(&self, items: &[Node]) -> Vec<N> {
        let mut parts = Vec::new();
        let mut sign = None;
        for x in items {
            match x.kind() {
                "|" => parts.push(self.t(*x)),
                "-" => sign = Some(*x),
                _ => parts.push(self.closed_with(sign.take(), *x)),
            }
        }
        parts
    }

    /// `1 + 2j`, `-1.5 - 2j`: a real part, a sign and an imaginary part.
    fn complex_number(&self, x: Node) -> N {
        let a = kids(x);
        let at = (1..a.len())
            .find(|&i| matches!(a[i].kind(), "+" | "-") && a[i - 1].kind() != "-")
            .unwrap_or(a.len() - 1);
        let real = a[..at]
            .iter()
            .map(|y| {
                if y.kind() == "-" {
                    self.t(*y)
                } else {
                    r(self.src, "real_number", vec![self.t(*y)])
                }
            })
            .collect();
        r(self.src,
            "complex_number",
            vec![
                r(self.src, "signed_real_number", real),
                self.t(a[at]),
                r(self.src, "imaginary_number", vec![self.t(a[at + 1])]),
            ],
        )
    }

    pub(super) fn closed(&self, n: Node) -> N {
        self.closed_with(None, n)
    }

    fn closed_with(&self, sign: Option<Node>, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        let x = inner[0];
        let body = match x.kind() {
            // ANTLR tries capture_pattern before wildcard_pattern, and `name` accepts '_'.
            "_" => r(self.src,
                "capture_pattern",
                vec![r(self.src, "pattern_capture_target", vec![self.name(x)])],
            ),
            "dotted_name" if kids(x).len() == 1 => r(self.src,
                "capture_pattern",
                vec![r(self.src, "pattern_capture_target", vec![self.name(kids(x)[0])])],
            ),
            "dotted_name" => r(self.src, "value_pattern", vec![r(self.src, "attr", self.names(&kids(x)))]),
            "list_pattern" => self.sequence(x, false),
            "tuple_pattern" => self.sequence(x, true),
            "class_pattern" => self.class_pattern(x),
            "dict_pattern" => self.mapping_pattern(x),
            "integer" | "float" => {
                let number = sign.iter().map(|m| self.t(*m)).chain([self.t(x)]).collect();
                r(self.src, "literal_pattern", vec![r(self.src, "signed_number", number)])
            }
            "complex_pattern" => r(self.src, "literal_pattern", vec![self.complex_number(x)]),
            "string" | "concatenated_string" => {
                let parts = if x.kind() == "string" {
                    vec![x]
                } else {
                    kids(x)
                };
                r(self.src,
                    "literal_pattern",
                    vec![r(self.src, "strings", parts.iter().map(|p| self.t(*p)).collect())],
                )
            }
            "none" | "true" | "false" => r(self.src, "literal_pattern", vec![self.t(x)]),
            other => r(self.src, &format!("?{other}"), vec![]),
        };
        r(self.src, "closed_pattern", vec![body])
    }
}

// Mapping and class patterns.
impl B<'_, '_> {
    /// `{key: value, **rest}`: the key-value pairs form `items_pattern`; commas that follow the
    /// last pair stay outside it, as in the ANTLR grammar.
    fn mapping_pattern(&self, x: Node) -> N {
        let a = kids(x);
        let mut items: Vec<N> = Vec::new();
        let mut out: Vec<N> = Vec::new();
        let mut comma: Option<N> = None;
        let mut i = 1;
        while i + 1 < a.len() {
            match a[i].kind() {
                "," => {
                    comma = Some(self.t(a[i]));
                    i += 1;
                }
                "splat_pattern" => {
                    out.extend(comma.take());
                    out.push(self.double_star(a[i]));
                    i += 1;
                }
                _ => {
                    items.extend(comma.take());
                    items.push(r(self.src,
                        "key_value_pattern",
                        vec![
                            self.mapping_key(a[i]),
                            self.t(a[i + 1]),
                            self.pattern(a[i + 2]),
                        ],
                    ));
                    i += KEY_VALUE_PATTERN_PARTS;
                }
            }
        }
        out.extend(comma.take());
        let mut c = vec![self.t(a[0])];
        if !items.is_empty() {
            c.push(r(self.src, "items_pattern", items));
        }
        c.extend(out);
        c.push(self.t(a[a.len() - 1]));
        r(self.src, "mapping_pattern", c)
    }

    fn double_star(&self, n: Node) -> N {
        let a = kids(n);
        r(self.src,
            "double_star_pattern",
            vec![
                self.t(a[0]),
                r(self.src, "pattern_capture_target", vec![self.name(a[1])]),
            ],
        )
    }

    fn mapping_key(&self, n: Node) -> N {
        match n.kind() {
            "dotted_name" => r(self.src, "attr", self.names(&kids(n))),
            "string" | "concatenated_string" => {
                let parts = if n.kind() == "string" {
                    vec![n]
                } else {
                    kids(n)
                };
                r(self.src,
                    "literal_expr",
                    vec![r(self.src, "strings", parts.iter().map(|p| self.t(*p)).collect())],
                )
            }
            "integer" | "float" => r(self.src, "literal_expr", vec![r(self.src, "signed_number", vec![self.t(n)])]),
            _ => r(self.src, "literal_expr", vec![self.t(n)]),
        }
    }

    pub(super) fn class_pattern(&self, n: Node) -> N {
        let a = kids(n);
        let ids = kids(a[0]);
        let head = if ids.len() == 1 {
            r(self.src, "name_or_attr", vec![self.name(ids[0])])
        } else {
            r(self.src, "name_or_attr", vec![r(self.src, "attr", self.names(&ids))])
        };
        let mut c = vec![head, self.t(a[1])];
        let items = &a[2..a.len() - 1];
        let (mut pos, mut kw) = (Vec::new(), Vec::new());
        for (i, x) in items.iter().enumerate() {
            if x.kind() == "," {
                self.class_comma(items, i, (&mut pos, &mut kw), &mut c);
            } else if is_keyword_item(x) {
                let p = kids(kids(*x)[0]);
                kw.push(r(self.src,
                    "keyword_pattern",
                    vec![self.name(p[0]), self.t(p[1]), self.pattern(p[2])],
                ));
            } else {
                pos.push(self.pattern(*x));
            }
        }
        flush_class_items(self.src, (&mut pos, &mut kw), &mut c);
        c.push(self.t(a[a.len() - 1]));
        r(self.src, "class_pattern", c)
    }

    /// The comma at `items[i]` of a class pattern: it stays inside the list it separates, or ends
    /// the lists before it.
    fn class_comma(&self, items: &[Node], i: usize, lists: (&mut Vec<N>, &mut Vec<N>), c: &mut Vec<N>) {
        let (pos, kw) = lists;
        let next = items.get(i + 1);
        let next_kw = next.is_some_and(is_keyword_item);
        let prev_kw = i > 0 && is_keyword_item(&items[i - 1]);
        match (prev_kw, next) {
            (true, Some(_)) => kw.push(self.t(items[i])),
            (false, Some(_)) if !next_kw => pos.push(self.t(items[i])),
            _ => {
                flush_class_items(self.src, (pos, kw), c);
                c.push(self.t(items[i]));
            }
        }
    }

    pub(super) fn maybe_star(&self, n: Node) -> N {
        let inner = if n.kind() == "case_pattern" {
            kids(n)
        } else {
            vec![n]
        };
        if inner[0].kind() == "splat_pattern" {
            let a = kids(inner[0]);
            let target = r(self.src, "pattern_capture_target", vec![self.name(a[1])]);
            return r(self.src,
                "maybe_star_pattern",
                vec![r(self.src, "star_pattern", vec![self.t(a[0]), target])],
            );
        }
        r(self.src, "maybe_star_pattern", vec![self.pattern(n)])
    }
}

// Parameters and annotations.
impl B<'_, '_> {
    // ----- parameters

    pub(super) fn parameters(&self, n: Node) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        if a.len() > 2 {
            c.push(r(self.src, "typedargslist", self.args(&a[1..a.len() - 1], "tfpdef")));
        }
        c.push(self.t(a[a.len() - 1]));
        r(self.src, "parameters", c)
    }

    pub(super) fn args(&self, items: &[Node], def: &str) -> Vec<N> {
        let mut out = Vec::new();
        for p in items {
            let a = kids(*p);
            match p.kind() {
                "," => out.push(self.t(*p)),
                "identifier" => out.push(r(self.src, def, vec![self.name(*p)])),
                "typed_parameter" => {
                    if a[0].kind() == "list_splat_pattern"
                        || a[0].kind() == "dictionary_splat_pattern"
                    {
                        let s = kids(a[0]);
                        out.push(self.t(s[0]));
                        out.push(r(self.src,
                            def,
                            vec![self.name(s[1]), self.t(a[1]), self.annotation(a[2])],
                        ));
                    } else {
                        out.push(r(self.src,
                            def,
                            vec![self.name(a[0]), self.t(a[1]), self.annotation(a[2])],
                        ));
                    }
                }
                "default_parameter" => {
                    out.push(r(self.src, def, vec![self.name(a[0])]));
                    out.push(self.t(a[1]));
                    out.push(self.test(a[2]));
                }
                "typed_default_parameter" => {
                    out.push(r(self.src,
                        def,
                        vec![self.name(a[0]), self.t(a[1]), self.annotation(a[2])],
                    ));
                    out.push(self.t(a[3]));
                    out.push(self.test(a[4]));
                }
                "list_splat_pattern" | "dictionary_splat_pattern" => {
                    out.push(self.t(a[0]));
                    out.push(r(self.src, def, vec![self.name(a[1])]));
                }
                "keyword_separator" | "positional_separator" => out.push(self.t(a[0])),
                other => out.push(r(self.src, &format!("?{other}"), vec![])),
            }
        }
        out
    }

    /// A parameter annotation: `test`, or `star_expr` for `*args: *Ts`.
    pub(super) fn annotation(&self, n: Node) -> N {
        let inner = unwrap(n);
        if inner.kind() == "list_splat" || inner.kind() == "splat_type" {
            let a = kids(inner);
            return r(self.src, "star_expr", vec![self.t(a[0]), self.expr(unwrap(a[1]))]);
        }
        if let Some(star) = self.splat_chain(inner) {
            return star;
        }
        self.test(n)
    }

    /// tree-sitter binds `*f(x)`, `*t[i]` and `*a.b` as a call, subscript or attribute of `*f`;
    /// Python and ANTLR bind the star last: star_expr['*' expr[atom_expr[f trailer...]]].
    pub(super) fn splat_chain(&self, n: Node) -> Option<N> {
        let mut base = n;
        while matches!(base.kind(), "call" | "subscript" | "attribute") {
            base = kids(base)[0];
        }
        if base == n || base.kind() != "list_splat" {
            return None;
        }
        let star = kids(base);
        let atom_expr = self.atom_expr_from(n, Some(star[1]));
        Some(r(self.src,
            "star_expr",
            vec![self.t(star[0]), r(self.src, "expr", vec![atom_expr])],
        ))
    }

    pub(super) fn typeparams(&self, n: Node) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        let mut equals = None;
        for x in &a[1..a.len() - 1] {
            if x.kind() == "," {
                if self.src.text(*x) == "=" {
                    equals = Some(*x);
                } else {
                    c.push(self.t(*x));
                }
                continue;
            }
            if let Some(equals) = equals.take() {
                self.add_default(c.last_mut(), equals, *x);
                continue;
            }
            let inner = unwrap(*x);
            c.push(match inner.kind() {
                "constrained_type" => {
                    let p = kids(inner);
                    r(self.src,
                        "typeparam",
                        vec![self.name(unwrap(p[0])), self.t(p[1]), self.test(p[2])],
                    )
                }
                "splat_type" => {
                    let p = kids(inner);
                    r(self.src, "typeparam", vec![self.t(p[0]), self.name(p[1])])
                }
                _ => r(self.src, "typeparam", vec![self.name(inner)]),
            });
        }
        c.push(self.t(a[a.len() - 1]));
        r(self.src, "typeparams", c)
    }

    /// Appends `= [*] test` to the type parameter before it.
    fn add_default(&self, parameter: Option<&mut N>, equals: Node, value: Node) {
        let Some(N::Rule(_, children)) = parameter else {
            return;
        };
        children.push(self.t(equals));
        if let Some(star) = self.unpacking(equals.end_byte(), value.start_byte()) {
            children.push(N::Tok(self.src.tok("'*'", star, star + 1)));
        }
        children.push(self.test(value));
    }

    /// The place of the `*` between `from` and `to`, past blanks and comments; the masked text
    /// that was parsed has a space there.
    fn unpacking(&self, from: usize, to: usize) -> Option<usize> {
        let mut rest = &self.src.text[from..to];
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '\\');
            if !rest.starts_with('#') {
                return rest.starts_with('*').then(|| to - rest.len());
            }
            rest = rest.trim_start_matches(|c| c != '\n');
        }
    }

    // ----- expressions
}

fn is_keyword_item(x: &Node) -> bool {
    kids(*x).first().is_some_and(|y| y.kind() == "keyword_pattern")
}

/// Closes the pending positional and keyword lists of a class pattern as nodes of their own.
fn flush_class_items(src: &Src, lists: (&mut Vec<N>, &mut Vec<N>), c: &mut Vec<N>) {
    let (pos, kw) = lists;
    if !pos.is_empty() {
        c.push(r(src, "positional_patterns", std::mem::take(pos)));
    }
    if !kw.is_empty() {
        c.push(r(src, "keyword_patterns", std::mem::take(kw)));
    }
}
