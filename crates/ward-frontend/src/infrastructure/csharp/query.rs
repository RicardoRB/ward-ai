//! Query expressions: tree-sitter lists every clause under `query_expression`; the grammar nests
//! them in `query_body` and `query_continuation`.

use super::builder::{B, ch, field, is_value};
use super::expressions::Lv;
use super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn query(&self, n: Node) -> J {
        let parts = ch(n);
        let from = self.query_from(parts[0]);
        r(self.src, "query_expression", vec![from, self.query_body(&parts[1..])])
    }

    fn query_body(&self, parts: &[Node]) -> J {
        let mut out = Vec::new();
        let mut i = 0;
        while i < parts.len() {
            let c = parts[i];
            match c.kind() {
                "select_clause" | "group_clause" => {
                    out.push(r(self.src, "select_or_group_clause", vec![self.select_or_group(c)]));
                }
                "into" => {
                    let mut continuation = vec![self.t(c)];
                    if let Some(&name) = parts.get(i + 1) {
                        continuation.push(self.ident(name));
                    }
                    continuation.push(self.query_body(parts.get(i + 2..).unwrap_or(&[])));
                    out.push(r(self.src, "query_continuation", continuation));
                    break;
                }
                _ => out.push(r(self.src, "query_body_clause", vec![self.query_clause(c)])),
            }
            i += 1;
        }
        r(self.src, "query_body", out)
    }

    fn query_from(&self, n: Node) -> J {
        let name = field(n, "name");
        let ty = field(n, "type");
        let mut out = Vec::new();
        for c in ch(n) {
            if !is_value(c) {
                out.push(self.t(c));
            } else if name.is_some_and(|f| f.id() == c.id()) {
                out.push(self.ident(c));
            } else if ty.is_some_and(|f| f.id() == c.id()) {
                out.push(self.ty(c));
            } else {
                out.push(self.expr_at(c, Lv::Expr));
            }
        }
        r(self.src, "from_clause", out)
    }

    fn query_clause(&self, n: Node) -> J {
        match n.kind() {
            "from_clause" => self.query_from(n),
            "let_clause" => {
                let parts = ch(n);
                r(self.src,
                    "let_clause",
                    vec![
                        self.t(parts[0]),
                        self.ident(parts[1]),
                        self.t(parts[2]),
                        self.expr_at(parts[3], Lv::Expr),
                    ],
                )
            }
            "where_clause" => {
                let parts = ch(n);
                r(self.src,
                    "where_clause",
                    vec![
                        self.t(parts[0]),
                        r(self.src, "boolean_expression", vec![self.expr_at(parts[1], Lv::Expr)]),
                    ],
                )
            }
            "join_clause" => self.join(n),
            _ => self.orderby(n),
        }
    }

    fn join(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        let mut into = false;
        let mut seen_in = false;
        for (i, &c) in parts.iter().enumerate() {
            if !is_value(c) {
                into |= c.kind() == "into";
                seen_in |= c.kind() == "in";
                out.push(self.t(c));
            } else if c.kind() == "join_into_clause" {
                into = true;
                for p in ch(c) {
                    if is_value(p) {
                        out.push(self.ident(p));
                    } else {
                        out.push(self.t(p));
                    }
                }
            } else if !seen_in && parts.get(i + 1).is_some_and(|p| p.kind() == "in") {
                out.push(self.ident(c));
            } else if !seen_in {
                out.push(self.ty(c));
            } else if into && parts[i - 1].kind() == "into" {
                out.push(self.ident(c));
            } else {
                out.push(self.expr_at(c, Lv::Expr));
            }
        }
        r(self.src, if into { "join_into_clause" } else { "join_clause" }, out)
    }

    fn orderby(&self, n: Node) -> J {
        let parts = ch(n);
        let mut orderings = Vec::new();
        let mut current: Vec<J> = Vec::new();
        let mut prev: Option<Node> = None;
        for &c in &parts[1..] {
            match c.kind() {
                "," => {
                    orderings.push(r(self.src, "ordering", std::mem::take(&mut current)));
                    orderings.push(self.t(c));
                }
                "ascending" | "descending" => {
                    // `n descending` with a type-like `n` reads as a declaration expression.
                    let typed = current.len() == 1 && prev.is_some_and(Self::is_type_like);
                    if typed {
                        current = vec![self.direction_declaration(prev.unwrap_or(c), c)];
                    } else {
                        current.push(r(self.src, "ordering_direction", vec![self.t(c)]));
                    }
                }
                _ => current.push(self.expr_at(c, Lv::Expr)),
            }
            prev = Some(c);
        }
        if !current.is_empty() {
            orderings.push(r(self.src, "ordering", current));
        }
        r(self.src, "orderby_clause", vec![self.t(parts[0]), r(self.src, "orderings", orderings)])
    }

    fn direction_declaration(&self, ty: Node, direction: Node) -> J {
        let name = r(self.src, "identifier", vec![r(self.src, "contextual_keyword", vec![self.t(direction)])]);
        let declaration = r(self.src, "declaration_expression", vec![self.local_variable_type(ty), name]);
        r(self.src, "expression", vec![r(self.src, "non_assignment_expression", vec![declaration])])
    }

    fn select_or_group(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if is_value(c) {
                    self.expr_at(c, Lv::Expr)
                } else {
                    self.t(c)
                }
            })
            .collect();
        let kind = if n.kind() == "group_clause" { "group_clause" } else { "select_clause" };
        r(self.src, kind, out)
    }
}
