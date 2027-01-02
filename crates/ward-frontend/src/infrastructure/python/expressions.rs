//! Expressions: the precedence chain, trailers and atoms.

use super::builder::{B, index_of, kids, r, unwrap};
use ward_frontend_core::infrastructure::source::N;
use tree_sitter::Node;

// Expression lists and star expressions.
impl B<'_, '_> {
    pub(super) fn yield_expr(&self, n: Node) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        if a.len() > 1 {
            if a[1].kind() == "from" {
                c.push(r(self.src, "yield_arg", vec![self.t(a[1]), self.test(a[2])]));
            } else {
                c.push(r(self.src, "yield_arg", vec![self.tse(&a[1..])]));
            }
        }
        r(self.src, "yield_expr", c)
    }

    /// Elements of a comma list, whether given flat or as one expression_list/pattern_list.
    pub(super) fn flat<'t>(k: &[Node<'t>]) -> Vec<Node<'t>> {
        if k.len() == 1 && matches!(k[0].kind(), "expression_list" | "pattern_list") {
            return kids(k[0]);
        }
        k.to_vec()
    }

    pub(super) fn tse(&self, k: &[Node]) -> N {
        let items = Self::flat(k)
            .into_iter()
            .map(|x| match x.kind() {
                "," => self.t(x),
                "list_splat" | "list_splat_pattern" => self.star_expr(x),
                _ => self.test(x),
            })
            .collect();
        r(self.src, "testlist_star_expr", items)
    }

    pub(super) fn testlist(&self, k: &[Node]) -> N {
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
        r(self.src, "testlist", items)
    }

    pub(super) fn exprlist(&self, k: &[Node]) -> N {
        let items = Self::flat(k)
            .into_iter()
            .map(|x| match x.kind() {
                "," => self.t(x),
                "list_splat" | "list_splat_pattern" => self.star_expr(x),
                _ => self.expr(x),
            })
            .collect();
        r(self.src, "exprlist", items)
    }

    pub(super) fn star_expr(&self, n: Node) -> N {
        let a = kids(n);
        r(self.src, "star_expr", vec![self.t(a[0]), self.expr(a[1])])
    }

    pub(super) fn namedexpr_test(&self, n: Node) -> N {
        let n = unwrap(n);
        if n.kind() == "named_expression" {
            let a = kids(n);
            return r(self.src,
                "namedexpr_test",
                vec![self.test(a[0]), self.t(a[1]), self.test(a[2])],
            );
        }
        r(self.src, "namedexpr_test", vec![self.test(n)])
    }

    /// An element of testlist_comp, dictorsetmaker or subscript: namedexpr_test or star_expr.
    pub(super) fn element(&self, n: Node) -> N {
        if let Some(star) = self.splat_chain(n) {
            return star;
        }
        if n.kind() == "list_splat" || n.kind() == "list_splat_pattern" {
            return self.star_expr(n);
        }
        self.namedexpr_test(n)
    }
}

// Tests and operators.
impl B<'_, '_> {
    pub(super) fn test(&self, n: Node) -> N {
        let n = unwrap(n);
        match n.kind() {
            "conditional_expression" => {
                let a = kids(n);
                r(self.src,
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
            "lambda" => r(self.src, "test", vec![self.lambdef(n, "lambdef", false)]),
            _ => r(self.src, "test", vec![self.or_test(n)]),
        }
    }

    pub(super) fn lambdef(&self, n: Node, kind: &str, nocond: bool) -> N {
        let a = kids(n);
        let mut c = vec![self.t(a[0])];
        let mut i = 1;
        if a[i].kind() == "lambda_parameters" {
            c.push(r(self.src, "varargslist", self.args(&kids(a[i]), "vfpdef")));
            i += 1;
        }
        c.push(self.t(a[i]));
        c.push(if nocond {
            self.test_nocond(a[i + 1])
        } else {
            self.test(a[i + 1])
        });
        r(self.src, kind, c)
    }

    pub(super) fn test_nocond(&self, n: Node) -> N {
        if n.kind() == "lambda" {
            return r(self.src, "test_nocond", vec![self.lambdef(n, "lambdef_nocond", true)]);
        }
        r(self.src, "test_nocond", vec![self.or_test(n)])
    }

    /// Flattens a chain of one boolean operator: `a or b or c` is one node in ANTLR.
    pub(super) fn chain<'t>(&self, n: Node<'t>, op: &str, out: &mut Vec<Node<'t>>) {
        if n.kind() == "boolean_operator" && self.src.text(kids(n)[1]) == op {
            let a = kids(n);
            self.chain(a[0], op, out);
            out.push(a[1]);
            self.chain(a[2], op, out);
        } else {
            out.push(n);
        }
    }

    pub(super) fn or_test(&self, n: Node) -> N {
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
        r(self.src, "or_test", c)
    }

    pub(super) fn and_test(&self, n: Node) -> N {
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
        r(self.src, "and_test", c)
    }

    pub(super) fn not_test(&self, n: Node) -> N {
        if n.kind() == "not_operator" {
            let a = kids(n);
            return r(self.src, "not_test", vec![self.t(a[0]), self.not_test(a[1])]);
        }
        r(self.src, "not_test", vec![self.comparison(n)])
    }

    pub(super) fn comparison(&self, n: Node) -> N {
        if n.kind() != "comparison_operator" {
            return r(self.src, "comparison", vec![self.expr(n)]);
        }
        let c = kids(n)
            .into_iter()
            .map(|x| {
                if x.is_named() {
                    self.expr(x)
                } else {
                    r(self.src, "comp_op", self.words(x))
                }
            })
            .collect();
        r(self.src, "comparison", c)
    }

    pub(super) fn expr(&self, n: Node) -> N {
        let n = unwrap(n);
        match n.kind() {
            "binary_operator" | "union_type" => {
                let a = kids(n);
                r(self.src, "expr", vec![self.expr(a[0]), self.t(a[1]), self.expr(a[2])])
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
                r(self.src, "expr", c)
            }
            _ => r(self.src, "expr", vec![self.atom_expr(n)]),
        }
    }
}

// Atoms with trailers.
impl B<'_, '_> {
    pub(super) fn atom_expr(&self, n: Node) -> N {
        self.atom_expr_from(n, None)
    }

    /// atom_expr of a call/attribute/subscript chain; `splat_base` replaces a misparsed `*base`.
    pub(super) fn atom_expr_from(&self, n: Node, splat_base: Option<Node>) -> N {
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
                    trailers.push(r(self.src, "trailer", vec![self.t(a[1]), self.name(a[2])]));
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
        r(self.src, "atom_expr", c)
    }

    pub(super) fn call_trailer(&self, args: Node) -> N {
        let a = kids(args);
        if args.kind() == "generator_expression" {
            let body = self.element(a[1]);
            let comp = self.comp_for(&a[2..a.len() - 1]);
            let arg = r(self.src, "argument", vec![body, comp]);
            return r(self.src,
                "trailer",
                vec![
                    self.t(a[0]),
                    r(self.src, "arglist", vec![arg]),
                    self.t(a[a.len() - 1]),
                ],
            );
        }
        let mut c = vec![self.t(a[0])];
        if a.len() > 2 {
            c.push(self.arglist(&a[1..a.len() - 1]));
        }
        c.push(self.t(a[a.len() - 1]));
        r(self.src, "trailer", c)
    }

    /// The bracket tokens and items of a subscript, from '[' to ']'.
    pub(super) fn subscript_trailer(&self, a: &[Node]) -> N {
        let items = a[1..a.len() - 1]
            .iter()
            .map(|x| match x.kind() {
                "," => self.t(*x),
                "slice" => r(self.src, "subscript_", self.slice(*x)),
                _ => r(self.src, "subscript_", vec![self.element(unwrap(*x))]),
            })
            .collect();
        r(self.src,
            "trailer",
            vec![
                self.t(a[0]),
                r(self.src, "subscriptlist", items),
                self.t(a[a.len() - 1]),
            ],
        )
    }

    pub(super) fn slice(&self, n: Node) -> Vec<N> {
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
            out.push(r(self.src, "sliceop", sliceop));
        }
        out
    }

    pub(super) fn arglist(&self, items: &[Node]) -> N {
        let c = items
            .iter()
            .map(|x| {
                let a = kids(*x);
                match x.kind() {
                    "," => self.t(*x),
                    "keyword_argument" => r(self.src,
                        "argument",
                        vec![self.test(a[0]), self.t(a[1]), self.test(a[2])],
                    ),
                    "list_splat" | "dictionary_splat" => {
                        r(self.src, "argument", vec![self.t(a[0]), self.test(a[1])])
                    }
                    _ => r(self.src, "argument", vec![self.namedexpr_test(*x)]),
                }
            })
            .collect();
        r(self.src, "arglist", c)
    }
}

// Comprehensions and atoms.
impl B<'_, '_> {
    pub(super) fn comp_for(&self, clauses: &[Node]) -> N {
        let a = kids(clauses[0]);
        let mut c = Vec::new();
        let mut i = 0;
        if a[0].kind() == "async" {
            c.push(self.t(a[0]));
            i = 1;
        }
        let in_at = index_of(&a, "in");
        c.push(self.t(a[i]));
        c.push(self.exprlist(&a[i + 1..in_at]));
        c.push(self.t(a[in_at]));
        c.push(self.or_test(a[in_at + 1]));
        if clauses.len() > 1 {
            c.push(self.comp_iter(&clauses[1..]));
        }
        r(self.src, "comp_for", c)
    }

    pub(super) fn comp_iter(&self, clauses: &[Node]) -> N {
        if clauses[0].kind() == "for_in_clause" {
            return r(self.src, "comp_iter", vec![self.comp_for(clauses)]);
        }
        let a = kids(clauses[0]);
        let mut c = vec![self.t(a[0]), self.test_nocond(a[1])];
        if clauses.len() > 1 {
            c.push(self.comp_iter(&clauses[1..]));
        }
        r(self.src, "comp_iter", vec![r(self.src, "comp_if", c)])
    }

    pub(super) fn atom(&self, n: Node) -> N {
        let a = kids(n);
        match n.kind() {
            "identifier" => r(self.src, "atom", vec![self.name(n)]),
            "concatenated_string" => r(self.src, "atom", a.iter().map(|s| self.t(*s)).collect()),
            "parenthesized_expression" if a[1].kind() == "yield" => r(self.src,
                "atom",
                vec![self.t(a[0]), self.yield_expr(a[1]), self.t(a[2])],
            ),
            "parenthesized_expression" => r(self.src,
                "atom",
                vec![
                    self.t(a[0]),
                    r(self.src, "testlist_comp", vec![self.element(a[1])]),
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
                    c.push(r(self.src, "testlist_comp", items));
                }
                c.push(self.t(a[a.len() - 1]));
                r(self.src, "atom", c)
            }
            "generator_expression" | "list_comprehension" => {
                let tc = r(self.src,
                    "testlist_comp",
                    vec![self.element(a[1]), self.comp_for(&a[2..a.len() - 1])],
                );
                r(self.src, "atom", vec![self.t(a[0]), tc, self.t(a[a.len() - 1])])
            }
            "set" | "dictionary" => {
                let mut c = vec![self.t(a[0])];
                if a.len() > 2 {
                    let items = a[1..a.len() - 1]
                        .iter()
                        .flat_map(|x| self.maker_item(*x))
                        .collect();
                    c.push(r(self.src, "dictorsetmaker", items));
                }
                c.push(self.t(a[a.len() - 1]));
                r(self.src, "atom", c)
            }
            "set_comprehension" | "dictionary_comprehension" => {
                let mut items = self.maker_item(a[1]);
                items.push(self.comp_for(&a[2..a.len() - 1]));
                r(self.src,
                    "atom",
                    vec![
                        self.t(a[0]),
                        r(self.src, "dictorsetmaker", items),
                        self.t(a[a.len() - 1]),
                    ],
                )
            }
            _ => r(self.src, "atom", vec![self.t(n)]),
        }
    }

    pub(super) fn maker_item(&self, n: Node) -> Vec<N> {
        let a = kids(n);
        match n.kind() {
            "," => vec![self.t(n)],
            "pair" => vec![self.test(a[0]), self.t(a[1]), self.test(a[2])],
            "dictionary_splat" => vec![self.t(a[0]), self.expr(a[1])],
            _ => vec![self.element(n)],
        }
    }
}
