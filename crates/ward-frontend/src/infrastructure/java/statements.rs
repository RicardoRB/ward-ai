//! Statements.

use super::builder::{B, absent, ch, is_decl};
use super::node::{J, r};
use tree_sitter::Node;

// Blocks and statements.
impl B<'_, '_> {
    pub(super) fn block(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        c.extend(self.block_statements(&k[1..k.len() - 1]));
        c.push(self.t(k[k.len() - 1]));
        r(self.src, "block", c)
    }

    pub(super) fn block_statements(&self, k: &[Node]) -> Vec<J> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < k.len() {
            let s = k[i];
            // tree-sitter-java 0.23.5 reads `super(x);` after other statements (JEP 513) as an ERROR
            // holding `super` and a parenthesized expression statement.
            if s.kind() == "ERROR"
                && k.get(i + 1)
                    .is_some_and(|n| n.kind() == "expression_statement")
            {
                let ctor = ch(s);
                let next = ch(k[i + 1]);
                if ctor.len() == 1
                    && matches!(ctor[0].kind(), "super" | "this")
                    && next[0].kind() == "parenthesized_expression"
                {
                    let p = ch(next[0]);
                    let args = r(self.src,
                        "arguments",
                        vec![
                            self.t(p[0]),
                            r(self.src, "expressionList", vec![self.ex(p[1])]),
                            self.t(p[2]),
                        ],
                    );
                    let call = r(self.src,
                        "expression",
                        vec![r(self.src, "methodCall", vec![self.t(ctor[0]), args])],
                    );
                    out.push(r(self.src,
                        "blockStatement",
                        vec![r(self.src, "statement", vec![call, self.t(next[1])])],
                    ));
                    i += 2;
                    continue;
                }
            }
            // `switchExpression ';'?` takes the empty statement after it.
            if s.kind() == "switch_expression" && self.switch_as_expression(s) {
                let mut c = vec![r(self.src, "switchExpression", self.switch_expression(s))];
                if k.get(i + 1).is_some_and(|n| n.kind() == ";") {
                    c.push(self.t(k[i + 1]));
                    i += 1;
                }
                out.push(r(self.src, "blockStatement", vec![r(self.src, "statement", c)]));
            } else {
                out.push(self.block_statement(s));
            }
            i += 1;
        }
        out
    }

    pub(super) fn block_statement(&self, s: Node) -> J {
        match s.kind() {
            "local_variable_declaration" => {
                let (d, semi) = self.local_var(s);
                r(self.src, "blockStatement", vec![d, semi])
            }
            _ if is_decl(s) => {
                let mut c: Vec<J> = self.mods(s).into_iter().map(|m| self.coim(m)).collect();
                c.push(self.decl(s));
                r(self.src, "blockStatement", vec![r(self.src, "localTypeDeclaration", c)])
            }
            "explicit_constructor_invocation" => {
                r(self.src, "blockStatement", vec![self.constructor_call(s)])
            }
            _ => r(self.src, "blockStatement", vec![self.statement(s)]),
        }
    }

    pub(super) fn constructor_call(&self, s: Node) -> J {
        let k = ch(s);
        let Some(args) = s.child_by_field_name("arguments") else {
            return absent(self.src);
        };
        let semi = self.t(k[k.len() - 1]);
        let e = match s.child_by_field_name("object") {
            Some(obj) => {
                let Some(ctor) = s.child_by_field_name("constructor") else {
                    return absent(self.src);
                };
                let Some(dot) = k.iter().find(|x| x.kind() == ".").copied() else {
                    return absent(self.src);
                };
                // `methodCall` comes before `SUPER superSuffix` among the member alternatives.
                r(self.src,
                    "expression",
                    vec![
                        self.ex(obj),
                        self.t(dot),
                        r(self.src, "methodCall", vec![self.t(ctor), self.arguments(args)]),
                    ],
                )
            }
            None => {
                let Some(ctor) = s.child_by_field_name("constructor") else {
                    return absent(self.src);
                };
                r(self.src,
                    "expression",
                    vec![r(self.src, "methodCall", vec![self.t(ctor), self.arguments(args)])],
                )
            }
        };
        r(self.src, "statement", vec![e, semi])
    }

    /// `(` expression `)` of a parenthesized condition, as three children.
    pub(super) fn paren(&self, p: Node, c: &mut Vec<J>) {
        let k = ch(p);
        c.push(self.t(k[0]));
        c.push(self.ex(k[1]));
        c.push(self.t(k[2]));
    }

    pub(super) fn statement(&self, s: Node) -> J {
        let k = ch(s);
        let mut c = Vec::new();
        match s.kind() {
            "block" => c.push(self.block(s)),
            "expression_statement" => {
                c.push(self.ex(k[0]));
                c.push(self.t(k[1]));
            }
            "labeled_statement" => {
                c.push(self.ident(k[0]));
                c.push(self.t(k[1]));
                c.push(self.statement(k[2]));
            }
            "if_statement" | "while_statement" | "do_statement" | "synchronized_statement" => {
                self.conditional_statement(s, k, &mut c);
            }
            "for_statement" => self.for_statement(s, &mut c),
            "enhanced_for_statement" => self.enhanced_for(s, &mut c),
            ";" => c.push(self.t(s)),
            "assert_statement" | "break_statement" | "continue_statement" | "return_statement"
            | "yield_statement" | "throw_statement" => self.jump_statement(s, k, &mut c),
            "switch_expression" => {
                if self.switch_as_expression(s) {
                    c.push(r(self.src, "switchExpression", self.switch_expression(s)));
                } else {
                    self.switch_statement(s, &mut c);
                }
            }
            "try_statement" | "try_with_resources_statement" => self.try_statement_parts(k, &mut c),
            "local_variable_declaration" => {
                // A declaration where only a statement fits (an if branch): not valid Java.
                let (d, semi) = self.local_var(s);
                c.push(d);
                c.push(semi);
            }
            _ => c.push(self.raw(s)),
        }
        r(self.src, "statement", c)
    }
}

// Control flow.
impl B<'_, '_> {
    fn conditional_statement(&self, s: Node, k: Vec<Node>, c: &mut Vec<J>) {
        let last = k.len().saturating_sub(1);
        for (index, x) in k.into_iter().enumerate() {
            match x.kind() {
                "parenthesized_expression" => self.paren(x, c),
                // Only the `;` that ends a `do` loop is a token; elsewhere it is an empty body.
                ";" if s.kind() == "do_statement" && index == last => c.push(self.t(x)),
                "if" | "else" | "while" | "do" | "synchronized" => c.push(self.t(x)),
                "block" if s.kind() == "synchronized_statement" => c.push(self.block(x)),
                _ => c.push(self.statement(x)),
            }
        }
    }

    fn jump_statement(&self, s: Node, k: Vec<Node>, c: &mut Vec<J>) {
        for x in k {
            match x.kind() {
                "assert" | "break" | "continue" | "return" | "yield" | "throw" | ";" | ":" => c.push(self.t(x)),
                "identifier" if matches!(s.kind(), "break_statement" | "continue_statement") => c.push(self.ident(x)),
                _ => c.push(self.ex(x)),
            }
        }
    }

    fn try_statement_parts(&self, k: Vec<Node>, c: &mut Vec<J>) {
        for x in k {
            match x.kind() {
                "try" => c.push(self.t(x)),
                "block" => c.push(self.block(x)),
                "catch_clause" => c.push(self.catch_clause(x)),
                "finally_clause" => {
                    let f = ch(x);
                    c.push(r(self.src, "finallyBlock", vec![self.t(f[0]), self.block(f[1])]));
                }
                _ => c.push(self.resource_spec(x)),
            }
        }
    }

    pub(super) fn for_statement(&self, s: Node, c: &mut Vec<J>) {
        let k = ch(s);
        c.push(self.t(k[0]));
        c.push(self.t(k[1]));
        let mut fc = Vec::new();
        let mut i = 2;
        if k[i].kind() == "local_variable_declaration" {
            let (d, semi) = self.local_var(k[i]);
            fc.push(r(self.src, "forInit", vec![d]));
            fc.push(semi);
            i += 1;
        } else {
            let mut list = Vec::new();
            while k[i].kind() != ";" {
                list.push(if k[i].kind() == "," {
                    self.t(k[i])
                } else {
                    self.ex(k[i])
                });
                i += 1;
            }
            if !list.is_empty() {
                fc.push(r(self.src, "forInit", vec![r(self.src, "expressionList", list)]));
            }
            fc.push(self.t(k[i]));
            i += 1;
        }
        if k[i].kind() != ";" {
            fc.push(self.ex(k[i]));
            i += 1;
        }
        fc.push(self.t(k[i]));
        i += 1;
        let mut list = Vec::new();
        while k[i].kind() != ")" {
            list.push(if k[i].kind() == "," {
                self.t(k[i])
            } else {
                self.ex(k[i])
            });
            i += 1;
        }
        if !list.is_empty() {
            fc.push(r(self.src, "expressionList", list));
        }
        c.push(r(self.src, "forControl", fc));
        c.push(self.t(k[i]));
        c.push(self.statement(k[i + 1]));
    }

    pub(super) fn enhanced_for(&self, s: Node, c: &mut Vec<J>) {
        let k = ch(s);
        let Some(ty) = s.child_by_field_name("type") else {
            return;
        };
        let Some(value) = s.child_by_field_name("value") else {
            return;
        };
        let Some(body) = s.child_by_field_name("body") else {
            return;
        };
        c.push(self.t(k[0]));
        c.push(self.t(k[1]));
        let mut e: Vec<J> = self.mods(s).into_iter().map(|m| self.varmod(m)).collect();
        e.push(if self.src.text(ty) == "var" {
            self.t(ty)
        } else {
            self.type_type(ty)
        });
        let mut id = Vec::new();
        for x in &k {
            if x.start_byte() >= ty.end_byte() && x.end_byte() <= value.start_byte() {
                match x.kind() {
                    "dimensions" => self.dims(*x, &mut id),
                    ":" => {}
                    _ => id.push(self.ident(*x)),
                }
            }
        }
        e.push(r(self.src, "variableDeclaratorId", id));
        let Some(colon) = k.iter().find(|x| x.kind() == ":").copied() else {
            return;
        };
        e.push(self.t(colon));
        e.push(self.ex(value));
        c.push(r(self.src, "forControl", vec![r(self.src, "enhancedForControl", e)]));
        let Some(close) = k.iter().rev().find(|x| x.kind() == ")").copied() else {
            return;
        };
        c.push(self.t(close));
        c.push(self.statement(body));
    }
}

// Catch clauses and resources.
impl B<'_, '_> {
    pub(super) fn catch_clause(&self, x: Node) -> J {
        let mut c = Vec::new();
        for y in ch(x) {
            match y.kind() {
                "catch_formal_parameter" => {
                    c.extend(self.mods(y).into_iter().map(|m| self.varmod(m)));
                    for z in ch(y) {
                        match z.kind() {
                            "modifiers" => {}
                            "catch_type" => {
                                let types = ch(z)
                                    .into_iter()
                                    .map(|t| {
                                        if t.kind() == "|" {
                                            self.t(t)
                                        } else {
                                            self.qualified_name(t)
                                        }
                                    })
                                    .collect();
                                c.push(r(self.src, "catchType", types));
                            }
                            "dimensions" => self.dims(z, &mut c),
                            _ => c.push(self.ident(z)),
                        }
                    }
                }
                "block" => c.push(self.block(y)),
                _ => c.push(self.t(y)),
            }
        }
        r(self.src, "catchClause", c)
    }

    pub(super) fn resource_spec(&self, x: Node) -> J {
        let k = ch(x);
        let last_res = k.iter().rposition(|y| y.kind() == "resource").unwrap_or(0);
        let mut c = vec![self.t(k[0])];
        let mut res = Vec::new();
        for (i, &y) in k.iter().enumerate().take(k.len() - 1).skip(1) {
            match y.kind() {
                "resource" => res.push(self.resource(y)),
                ";" if i < last_res => res.push(self.t(y)),
                _ => {
                    c.push(r(self.src, "resources", std::mem::take(&mut res)));
                    c.push(self.t(y));
                }
            }
        }
        if !res.is_empty() {
            c.push(r(self.src, "resources", res));
        }
        c.push(self.t(k[k.len() - 1]));
        r(self.src, "resourceSpecification", c)
    }

    pub(super) fn resource(&self, y: Node) -> J {
        let Some(ty) = y.child_by_field_name("type") else {
            return r(self.src, "resource", vec![self.qualified_name(ch(y)[0])]);
        };
        let mut c: Vec<J> = self.mods(y).into_iter().map(|m| self.varmod(m)).collect();
        let var = self.src.text(ty) == "var";
        let Some(value) = y.child_by_field_name("value") else {
            return absent(self.src);
        };
        let mut id = Vec::new();
        for z in ch(y) {
            match z.kind() {
                "modifiers" => {}
                _ if z.id() == ty.id() => c.push(if var {
                    self.t(z)
                } else {
                    r(self.src, "classOrInterfaceType", vec![self.class_type(z)])
                }),
                "dimensions" => self.dims(z, &mut id),
                "=" => {
                    if var {
                        c.append(&mut id);
                    } else {
                        c.push(r(self.src, "variableDeclaratorId", std::mem::take(&mut id)));
                    }
                    c.push(self.t(z));
                }
                _ if z.id() == value.id() => c.push(self.ex(z)),
                _ => id.push(self.ident(z)),
            }
        }
        r(self.src, "resource", c)
    }
}
