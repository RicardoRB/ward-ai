//! Blocks, statements and the expressions with a block.

use super::builder::{B, ch, field, named, parts};
use super::expressions::block_like;
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::{Node, Parser};

const ITEMS: &[&str] = &[
    "function_item",
    "function_signature_item",
    "struct_item",
    "enum_item",
    "union_item",
    "const_item",
    "static_item",
    "trait_item",
    "impl_item",
    "mod_item",
    "use_declaration",
    "type_item",
    "macro_definition",
    "extern_crate_declaration",
    "foreign_mod_item",
];

// Blocks and control flow.
impl B<'_, '_> {
    /// `expressionWithBlock`.
    pub(super) fn with_block(&self, n: Node) -> J {
        let inner = match n.kind() {
            "block" => return self.labelled_block(n),
            "async_block" | "unsafe_block" | "const_block" => {
                let kind = match n.kind() {
                    "async_block" => "asyncBlockExpression",
                    "unsafe_block" => "unsafeBlockExpression",
                    _ => "constBlockExpression",
                };
                let body = named(n)
                    .into_iter()
                    .rfind(|c| c.kind() == "block")
                    .or_else(|| field(n, "body"));
                let mut out = Vec::new();
                if let Some(b) = body {
                    out.extend(self.toks(n.start_byte(), b.start_byte()));
                    out.push(self.block(b));
                }
                r(self.src, kind, out)
            }
            "if_expression" => self.if_expr(n),
            "match_expression" => self.match_expr(n),
            _ => self.loop_expr(n),
        };
        r(self.src, "expressionWithBlock", vec![inner])
    }

    fn labelled_block(&self, n: Node) -> J {
        let mut out = Vec::new();
        if let Some(label) = ch(n).into_iter().find(|c| c.kind() == "label") {
            out.push(self.loop_label(label));
        }
        out.push(self.block(n));
        r(self.src, "expressionWithBlock", out)
    }

    fn loop_label(&self, label: Node) -> J {
        let i = self.idx(label.start_byte());
        r(self.src, "loopLabel", vec![self.tok(i), self.tok(i + 1)])
    }

    fn loop_expr(&self, n: Node) -> J {
        let mut out = Vec::new();
        let label = ch(n).into_iter().find(|c| c.kind() == "label");
        let mut start = n.start_byte();
        if let Some(l) = label {
            out.push(self.loop_label(l));
            start = self.toks[self.idx(l.start_byte()) + 1].end;
        }
        let mut body = Vec::new();
        let mut at = start;
        let pattern = field(n, "pattern").map(|p| p.id());
        for c in parts(n) {
            if c.kind() == "label" {
                continue;
            }
            body.extend(self.toks(at, c.start_byte()));
            body.push(if Some(c.id()) == pattern {
                self.pattern(c)
            } else if c.kind() == "block" && field(n, "body").is_some_and(|b| b.id() == c.id()) {
                self.block(c)
            } else {
                self.expr(c)
            });
            at = c.end_byte();
        }
        let kind = match n.kind() {
            "loop_expression" => "infiniteLoopExpression",
            "while_expression" => "predicateLoopExpression",
            _ => "iteratorLoopExpression",
        };
        out.push(r(self.src, kind, body));
        r(self.src, "loopExpression", out)
    }

    fn if_expr(&self, n: Node) -> J {
        let mut out = vec![self.tok_at(n.start_byte())];
        if let Some(c) = field(n, "condition") {
            out.push(self.expr(c));
        }
        if let Some(b) = field(n, "consequence") {
            out.push(self.block(b));
        }
        if let Some(alt) = field(n, "alternative") {
            out.push(self.tok_at(alt.start_byte()));
            if let Some(x) = named(alt).into_iter().next() {
                out.push(if x.kind() == "block" {
                    self.block(x)
                } else {
                    self.if_expr(x)
                });
            }
        }
        r(self.src, "ifExpression", out)
    }

    fn match_expr(&self, n: Node) -> J {
        let mut out = vec![self.tok_at(n.start_byte())];
        if let Some(v) = field(n, "value") {
            out.push(self.expr(v));
        }
        if let Some(body) = field(n, "body") {
            out.push(self.tok_at(body.start_byte()));
            let mut arms = Vec::new();
            let kids = ch(body);
            let arm_nodes: Vec<Node> = kids.iter().copied().filter(|c| c.kind() == "match_arm").collect();
            for c in &kids {
                if c.kind() == "inner_attribute_item" {
                    out.push(self.inner_attr(*c));
                }
            }
            for (k, arm) in arm_nodes.iter().enumerate() {
                self.match_arm(*arm, k + 1 == arm_nodes.len(), &mut arms);
            }
            if !arms.is_empty() {
                out.push(r(self.src, "matchArms", arms));
            }
            out.push(self.tok(self.idx(body.end_byte()) - 1));
        }
        r(self.src, "matchExpression", out)
    }

    fn match_arm(&self, arm: Node, last: bool, out: &mut Vec<J>) {
        let mut head = Vec::new();
        for c in ch(arm) {
            if c.kind() == "attribute_item" {
                head.push(self.outer_attr(c));
            }
        }
        if let Some(p) = field(arm, "pattern") {
            let kids = parts(p);
            if let Some(pat) = kids.iter().find(|c| field(p, "condition").is_none_or(|g| g.id() != c.id())) {
                head.push(self.pattern(*pat));
            }
            if let Some(g) = field(p, "condition") {
                let guard = vec![self.tok(self.idx(g.start_byte()) - 1), self.expr(g)];
                head.push(r(self.src, "matchArmGuard", guard));
            }
        }
        out.push(r(self.src, "matchArm", head));
        let Some(v) = field(arm, "value") else {
            return;
        };
        out.push(self.tok(self.idx(v.start_byte()) - 1));
        let comma = self.kind_at(v.end_byte()) == "','" && self.toks[self.idx(v.end_byte())].start < arm.end_byte();
        if last {
            out.push(self.expr(v));
            if comma {
                out.push(self.tok_at(v.end_byte()));
            }
        } else if comma {
            out.push(r(self.src, "matchArmExpression", vec![self.expr(v), self.tok_at(v.end_byte())]));
        } else {
            out.push(r(self.src, "matchArmExpression", vec![self.with_block(v)]));
        }
    }
}

// Statements and block-like expressions.
impl B<'_, '_> {
    /// `blockExpression`.
    pub(super) fn block(&self, n: Node) -> J {
        let open = ch(n)
            .into_iter()
            .find(|c| c.kind() == "{")
            .map_or(n.start_byte(), |c| c.start_byte());
        let mut out = vec![self.tok_at(open)];
        let kids: Vec<Node> = ch(n)
            .into_iter()
            .filter(|c| c.start_byte() > open && !matches!(c.kind(), "}"))
            .collect();
        let mut statements = Vec::new();
        let mut attrs = Vec::new();
        let mut skip = false;
        for (k, c) in kids.iter().enumerate() {
            if std::mem::take(&mut skip) {
                continue;
            }
            let next_semi = kids
                .get(k + 1)
                .filter(|n| n.kind() == "empty_statement" && Self::open_block_like(*c));
            let last = k + 1 == kids.len() || next_semi.is_some() && k + 2 == kids.len();
            match c.kind() {
                "inner_attribute_item" => out.push(self.inner_attr(*c)),
                "attribute_item" => attrs.push(self.outer_attr(*c)),
                _ if let Some(mac) = self.leading_curly(*c) => {
                    statements.push(self.statement(std::mem::take(&mut attrs), mac, false));
                    statements.extend(self.after_macro(mac.end_byte(), c.end_byte(), last));
                }
                _ if self.curly_with_semi(*c) => {
                    let mac = named(*c)[0];
                    statements.push(self.statement(std::mem::take(&mut attrs), mac, false));
                    let semi = self.tok(self.idx(c.end_byte()) - 1);
                    statements.push(r(self.src, "statement", vec![semi]));
                }
                _ => {
                    let mut stmt = self.statement(std::mem::take(&mut attrs), *c, last || next_semi.is_some());
                    if let Some(semi) = next_semi {
                        Self::append_semi(&mut stmt, self.tok_at(semi.start_byte()));
                        skip = true;
                    }
                    statements.push(stmt);
                }
            }
        }
        if !statements.is_empty() {
            out.push(r(self.src, "statements", statements));
        }
        out.push(self.tok(self.idx(n.end_byte()) - 1));
        r(self.src, "blockExpression", out)
    }

    /// A `statement`, or the trailing `expression` of a block.
    fn statement(&self, attrs: Vec<J>, c: Node, last: bool) -> J {
        let kind = c.kind();
        if kind == "empty_statement" {
            return r(self.src, "statement", self.all(c));
        }
        if kind == "let_declaration" {
            let mut out = attrs;
            out.extend(self.let_statement(c));
            return r(self.src, "statement", vec![r(self.src, "letStatement", out)]);
        }
        if ITEMS.contains(&kind) || self.is_macro_item(c) {
            return r(self.src, "statement", self.item_list_one(attrs, c));
        }
        if kind == "expression_statement" {
            let inner = named(c)[0];
            let semi = (inner.end_byte() < c.end_byte()).then(|| self.tok(self.idx(c.end_byte()) - 1));
            let mut out = Vec::new();
            if block_like(inner) {
                out.push(self.with_block_attributed(attrs, inner));
            } else {
                out.push(self.attributed(attrs, inner));
            }
            out.extend(semi);
            return r(self.src, "statement", vec![r(self.src, "expressionStatement", out)]);
        }
        if block_like(c) && last {
            let inner = self.with_block_attributed(attrs, c);
            return r(self.src, "statement", vec![r(self.src, "expressionStatement", vec![inner])]);
        }
        self.attributed(attrs, c)
    }

    /// Whether `c` is an expression with a block and no `;` of its own.
    fn open_block_like(c: Node) -> bool {
        let inner = if c.kind() == "expression_statement" {
            named(c)[0]
        } else {
            c
        };
        block_like(inner) && inner.end_byte() == c.end_byte()
    }

    /// Adds `;` to the `expressionStatement` of a statement.
    fn append_semi(stmt: &mut J, semi: J) {
        if let J::R("statement", kids) = stmt
            && let Some(J::R("expressionStatement", inner)) = kids.first_mut() {
                inner.push(semi);
            }
    }

    fn with_block_attributed(&self, attrs: Vec<J>, n: Node) -> J {
        if attrs.is_empty() {
            self.with_block(n)
        } else {
            let mut out = attrs;
            out.push(self.with_block(n));
            r(self.src, "expressionWithBlock", out)
        }
    }

    /// The `m! { .. }` that starts a statement tree-sitter reads on as one expression (`m! {} (x).await;` as a call of
    /// the macro): rustc and ANTLR end the statement at `}`.
    fn leading_curly<'t>(&self, c: Node<'t>) -> Option<Node<'t>> {
        let mut node = c;
        while node.kind() != "macro_invocation" {
            node = node.child(0).filter(|first| first.start_byte() == c.start_byte())?;
        }
        (node.id() != c.id() && self.curly(node) && node.end_byte() < named(c).first()?.end_byte()).then_some(node)
    }
}

// Macro items, curly items and let statements.
impl B<'_, '_> {
    /// The statements of the text from `start` to `end`, parsed again on their own at their own offsets.
    fn after_macro(&self, start: usize, end: usize, last: bool) -> Vec<J> {
        const WRAP: &str = "fn f(){";
        if start < WRAP.len() {
            return Vec::new();
        }
        let text = format!("{WRAP}{}{}}}", " ".repeat(start - WRAP.len()), &self.src.text[start..end]);
        let mut parser = Parser::new();
        let Some(tree) = parser.set_language(&tree_sitter_rust::LANGUAGE.into()).ok().and_then(|()| parser.parse(&text, None)) else {
            return Vec::new();
        };
        let Some(block) = tree.root_node().named_child(0).and_then(|f| f.child_by_field_name("body")) else {
            return Vec::new();
        };
        let kids: Vec<Node> = named(block).into_iter().filter(|k| !k.kind().ends_with("comment")).collect();
        kids.iter().enumerate().map(|(k, c)| self.statement(Vec::new(), *c, last && k + 1 == kids.len())).collect()
    }

    /// Whether a block child is a macro call that ANTLR reads as an item.
    fn is_macro_item(&self, c: Node) -> bool {
        match c.kind() {
            "expression_statement" => {
                let inner = named(c)[0];
                inner.kind() == "macro_invocation" && inner.end_byte() < c.end_byte()
                    || inner.kind() == "macro_invocation" && self.curly(inner)
            }
            "macro_invocation" => self.curly(c),
            _ => false,
        }
    }

    /// `m! { .. };`: ANTLR ends the macro item at `}`, and `;` is a statement of its own.
    fn curly_with_semi(&self, c: Node) -> bool {
        c.kind() == "expression_statement"
            && named(c)[0].kind() == "macro_invocation"
            && self.curly(named(c)[0])
            && named(c)[0].end_byte() < c.end_byte()
    }

    pub(super) fn curly(&self, m: Node) -> bool {
        named(m)
            .into_iter()
            .find(|c| c.kind() == "token_tree")
            .is_some_and(|tt| self.kind_at(tt.start_byte()) == "'{'")
    }

    fn item_list_one(&self, attrs: Vec<J>, c: Node) -> Vec<J> {
        let mut list = self.item_list(&[c], "item");
        if let Some(J::R(_, children)) = list.first_mut() {
            let mut joined = attrs;
            joined.append(children);
            *children = joined;
        }
        list
    }

    fn let_statement(&self, c: Node) -> Vec<J> {
        let mut out = vec![self.tok_at(c.start_byte())];
        let mutable = ch(c).into_iter().find(|x| x.kind() == "mutable_specifier");
        let mut at = c.start_byte();
        if let Some(p) = field(c, "pattern") {
            out.push(self.pnta_with_mut(p, mutable));
            at = p.end_byte();
        }
        if let Some(t) = field(c, "type") {
            out.extend(self.toks(at, t.start_byte()));
            out.push(self.type_(t));
            at = t.end_byte();
        }
        if let Some(v) = field(c, "value") {
            out.extend(self.toks(at, v.start_byte()));
            out.push(self.expr(v));
            at = v.end_byte();
        }
        if let Some(alt) = field(c, "alternative") {
            out.extend(self.toks(at, alt.start_byte()));
            out.push(self.block(alt));
            at = alt.end_byte();
        }
        out.extend(self.toks(at, c.end_byte()));
        out
    }
}
