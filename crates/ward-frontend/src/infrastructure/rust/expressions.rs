//! Expressions: every labelled alternative of `expression` is an `expression` node.

use crate::infrastructure::source::Src;
use super::builder::{B, ch, field, named};
use crate::infrastructure::java::node::{J, r};
use tree_sitter::Node;

const LITERALS: &[&str] = &[
    "integer_literal",
    "float_literal",
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "boolean_literal",
];

const PATHS: &[&str] = &[
    "identifier",
    "scoped_identifier",
    "self",
    "super",
    "crate",
    "generic_function",
    "metavariable",
    "type_identifier",
    "scoped_type_identifier",
];

const BLOCK_LIKE: &[&str] = &[
    "block",
    "async_block",
    "unsafe_block",
    "const_block",
    "loop_expression",
    "while_expression",
    "for_expression",
    "if_expression",
    "match_expression",
];

fn e(src: &Src, children: Vec<J>) -> J {
    r(src, "expression", children)
}

fn wrap_leftmost(src: &Src, tree: &mut J, attrs: Vec<J>) {
    if let J::R("expression", kids) = tree
        && matches!(kids.first(), Some(J::R("expression", _))) {
            wrap_leftmost(src, &mut kids[0], attrs);
            return;
        }
    let inner = std::mem::replace(tree, J::R("expression", Vec::new()));
    let mut out = attrs;
    out.push(inner);
    *tree = e(src, out);
}

/// Whether `n` is an `expressionWithBlock`.
pub(super) fn block_like(n: Node) -> bool {
    BLOCK_LIKE.contains(&n.kind())
}

// Expressions and ranges.
impl B<'_, '_> {
    /// `expression`, with the hidden attributes right before it.
    pub(super) fn expr(&self, n: Node) -> J {
        let attrs = self.hidden_before(n.start_byte());
        let mut tree = self.expr_plain(n);
        if !attrs.is_empty() {
            wrap_leftmost(self.src, &mut tree, attrs);
        }
        tree
    }

    fn expr_plain(&self, n: Node) -> J {
        let k = n.kind();
        if LITERALS.contains(&k) {
            return e(self.src, vec![r(self.src, "literalExpression", self.all(n))]);
        }
        if self.kind_at(n.start_byte()) == "'_'" && n.end_byte() == n.start_byte() + 1 {
            return e(self.src, self.all(n));
        }
        if PATHS.contains(&k) && !self.is_method_turbofish(n) {
            return e(self.src, vec![self.path_expression(n)]);
        }
        if block_like(n) {
            return e(self.src, vec![self.with_block(n)]);
        }
        match k {
            "_" => e(self.src, self.all(n)),
            "call_expression" => self.call(n),
            "field_expression" => self.field_access(n),
            "await_expression" | "try_expression" => self.postfix(n),
            "index_expression" => self.index(n),
            "reference_expression" => self.borrow(n),
            "unary_expression" => self.prefix(n),
            "type_cast_expression" => self.cast(n),
            "binary_expression" => self.binary(n),
            "let_condition" => self.let_condition(n),
            "let_chain" => self.let_chain(n),
            "assignment_expression" if self.split_range(n) => {
                let right = field(n, "right").map(|v| self.expr(v));
                let mut out = vec![self.tok_at(n.start_byte())];
                out.extend(right);
                e(self.src, out)
            }
            "assignment_expression" => self.infix(n, None),
            "compound_assignment_expr" => self.infix(n, Some("compoundAssignOperator")),
            "range_expression" | "continue_expression" | "break_expression"
            | "return_expression" | "parenthesized_expression" | "unit_expression" => {
                self.mixed(n)
            }
            "tuple_expression" => self.tuple(n),
            "array_expression" => self.array(n),
            "struct_expression" => e(self.src, vec![r(self.src, "structExpression", vec![self.struct_expr(n)])]),
            "closure_expression" => e(self.src, vec![self.closure(n)]),
            "macro_invocation" => e(self.src, vec![self.macro_invocation(n)]),
            _ => e(self.src, self.all(n)),
        }
    }

    /// A range without an end: `a..` or `..`.
    fn open_range(&self, l: Node) -> bool {
        l.kind() == "range_expression"
            && named(l).iter().all(|c| c.start_byte() == l.start_byte())
            && self.kind(self.idx(l.end_byte()) - 1) == "'..'"
    }

    /// tree-sitter reads `..=x` as the assignment `.. = x`.
    fn split_range(&self, n: Node) -> bool {
        field(n, "left").is_some_and(|l| {
            l.kind() == "range_expression" && named(l).is_empty() && self.kind_at(l.start_byte()) == "'..='"
        })
    }

    fn is_method_turbofish(&self, n: Node) -> bool {
        n.kind() == "generic_function"
            && field(n, "function").is_some_and(|f| f.kind() == "field_expression")
    }

    /// Children in source order: named children as expressions, the rest as tokens.
    fn mixed(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut at = n.start_byte();
        for c in named(n).into_iter().filter(|c| c.kind() != "label") {
            out.extend(self.toks(at, c.start_byte()));
            out.push(self.expr(c));
            at = c.end_byte();
        }
        out.extend(self.toks(at, n.end_byte()));
        e(self.src, out)
    }
}

// Prefix, postfix and binary operators.
impl B<'_, '_> {
    fn postfix(&self, n: Node) -> J {
        let inner = named(n)[0];
        let mut out = vec![self.expr(inner)];
        out.extend(self.toks(inner.end_byte(), n.end_byte()));
        e(self.src, out)
    }

    fn prefix(&self, n: Node) -> J {
        let inner = named(n)[0];
        let mut out = self.toks(n.start_byte(), inner.start_byte());
        out.push(self.expr(inner));
        e(self.src, out)
    }

    fn index(&self, n: Node) -> J {
        let kids = named(n);
        let mut out = vec![self.expr(kids[0])];
        out.extend(self.toks(kids[0].end_byte(), kids[1].start_byte()));
        out.push(self.expr(kids[1]));
        out.extend(self.toks(kids[1].end_byte(), n.end_byte()));
        e(self.src, out)
    }

    fn borrow(&self, n: Node) -> J {
        let i = self.idx(n.start_byte());
        let node = if self.kind(i) == "'&&'" {
            field(n, "value").filter(|v| v.kind() == "reference_expression").unwrap_or(n)
        } else {
            n
        };
        let mut out = vec![self.tok(i)];
        if let Some(v) = field(node, "value") {
            let (from, to) = (self.idx(self.toks[i].end), self.idx(v.start_byte()));
            out.extend((from..to).map(|t| self.ident(t)));
            out.push(self.expr(v));
        }
        e(self.src, out)
    }

    fn cast(&self, n: Node) -> J {
        let mut out = Vec::new();
        if let (Some(v), Some(t)) = (field(n, "value"), field(n, "type")) {
            out.push(self.expr(v));
            out.extend(self.toks(v.end_byte(), t.start_byte()));
            out.push(self.tnb(t));
        }
        e(self.src, out)
    }

    fn binary(&self, n: Node) -> J {
        let (Some(l), Some(rt)) = (field(n, "left"), field(n, "right")) else {
            return e(self.src, self.all(n));
        };
        if let Some(innermost) = self.jump_before_prefix(n) {
            return self.jump_with_prefixed_value(n, innermost);
        }
        let op_kind = self.kind_at(l.end_byte()).to_string();
        if self.open_range(l) {
            // tree-sitter reads `a..*b` as `(a..) * b`; ANTLR's range takes the prefix operator.
            let ops = self.toks(l.end_byte(), rt.start_byte());
            let start = named(l).into_iter().next();
            let mut out: Vec<J> = start.map(|s| self.expr(s)).into_iter().collect();
            out.extend(self.toks(start.map_or(l.start_byte(), |s| s.end_byte()), l.end_byte()));
            let mut operand = ops;
            operand.push(self.expr(rt));
            out.push(e(self.src, operand));
            return e(self.src, out);
        }
        e(self.src, vec![self.expr(l), self.operator(l, rt, &op_kind), self.expr(rt)])
    }

    /// The operator between `l` and `rt`.
    fn operator(&self, l: Node, rt: Node, op_kind: &str) -> J {
        let ops = self.toks(l.end_byte(), rt.start_byte());
        match op_kind {
            "'<'" | "'>'" if ops.len() == 2 => r(self.src, if op_kind == "'<'" { "shl" } else { "shr" }, ops),
            "'=='" | "'!='" | "'<'" | "'>'" | "'<='" | "'>='" => r(self.src, "comparisonOperator", ops),
            _ => ops.into_iter().next().unwrap_or_else(|| self.tok_at(l.end_byte())),
        }
    }
}

// A `break` or `return` whose value starts with an operator, and the infix forms around it.
impl B<'_, '_> {
    /// The innermost binary expression of the chain `n` when it starts with a `break` or `return` that has no value and
    /// an operator that can also start one: tree-sitter reads `break -1` as `(break) - 1`, `break *x` as `(break) * x`
    /// and `break &x` as `(break) & x`, where the operator belongs to the value of the jump.
    fn jump_before_prefix<'a>(&self, n: Node<'a>) -> Option<Node<'a>> {
        let mut at = n;
        loop {
            let l = field(at, "left")?;
            if l.kind() == "binary_expression" {
                at = l;
                continue;
            }
            let jump = matches!(l.kind(), "break_expression" | "return_expression") && named(l).iter().all(|c| c.kind() == "label");
            return (jump && matches!(self.kind_at(l.end_byte()), "'-'" | "'*'" | "'&'")).then_some(at);
        }
    }

    /// The jump of the chain `n` with the value that the chain, read from its innermost operator as a prefix, makes.
    fn jump_with_prefixed_value(&self, n: Node, innermost: Node) -> J {
        let Some(jump) = field(innermost, "left") else {
            return e(self.src, self.all(n));
        };
        let mut out = self.toks(jump.start_byte(), jump.end_byte());
        out.push(self.prefixed_chain(n, innermost));
        e(self.src, out)
    }

    /// `n` with the left operand of `innermost` replaced by the prefix operator that follows it.
    fn prefixed_chain(&self, n: Node, innermost: Node) -> J {
        let (Some(l), Some(rt)) = (field(n, "left"), field(n, "right")) else {
            return e(self.src, self.all(n));
        };
        if n.id() == innermost.id() {
            let mut out = self.toks(l.end_byte(), rt.start_byte());
            out.push(self.expr(rt));
            return e(self.src, out);
        }
        let op_kind = self.kind_at(l.end_byte()).to_string();
        e(self.src, vec![self.prefixed_chain(l, innermost), self.operator(l, rt, &op_kind), self.expr(rt)])
    }

    fn infix(&self, n: Node, wrap: Option<&'static str>) -> J {
        let (Some(l), Some(rt)) = (field(n, "left"), field(n, "right")) else {
            return e(self.src, self.all(n));
        };
        let ops = self.toks(l.end_byte(), rt.start_byte());
        let op = match wrap {
            Some(kind) => r(self.src, kind, ops),
            None => ops.into_iter().next().unwrap_or_else(|| self.tok_at(l.end_byte())),
        };
        e(self.src, vec![self.expr(l), op, self.expr(rt)])
    }
}

// let conditions, calls and fields.
impl B<'_, '_> {
    fn let_condition(&self, n: Node) -> J {
        let mut out = vec![self.tok_at(n.start_byte())];
        if let (Some(p), Some(v)) = (field(n, "pattern"), field(n, "value")) {
            out.push(self.pattern(p));
            out.extend(self.toks(p.end_byte(), v.start_byte()));
            out.push(self.expr(v));
        }
        e(self.src, out)
    }

    /// A `let` chain, folded to the left as ANTLR's left-recursive `&&` is.
    fn let_chain(&self, n: Node) -> J {
        let parts: Vec<Node> = named(n);
        let mut acc = self.expr(parts[0]);
        for pair in parts.windows(2) {
            let op = self.toks(pair[0].end_byte(), pair[1].start_byte());
            let mut out = vec![acc];
            out.extend(op);
            out.push(self.expr(pair[1]));
            acc = e(self.src, out);
        }
        acc
    }

    fn call(&self, n: Node) -> J {
        let Some(f) = field(n, "function") else {
            return e(self.src, self.all(n));
        };
        if f.kind() == "break_expression" && named(f).iter().all(|c| c.kind() == "label")
            && let Some(args) = field(n, "arguments") {
                return self.break_grouped(f, args);
            }
        let mut out = match f.kind() {
            "field_expression" => self.method_head(f, None),
            "generic_function" if self.is_method_turbofish(f) => match field(f, "function") {
                Some(fe) => self.method_head(fe, field(f, "type_arguments")),
                None => vec![self.expr(f)],
            },
            _ => vec![self.expr(f)],
        };
        if let Some(args) = field(n, "arguments") {
            out.extend(self.arguments(args, "callParams"));
        }
        e(self.src, out)
    }

    /// `break (a, b)`, which tree-sitter reads as a call of `break`: the break of a grouped or tuple expression.
    fn break_grouped(&self, f: Node, args: Node) -> J {
        let mut out = self.toks(f.start_byte(), f.end_byte());
        let values: Vec<Node> = named(args).into_iter().filter(|c| !c.kind().ends_with("comment")).collect();
        let tuple = values.len() != 1 || ch(args).iter().any(|c| c.kind() == ",");
        let value = if tuple {
            e(self.src, self.arguments(args, "tupleElements"))
        } else {
            e(self.src, vec![self.tok_at(args.start_byte()), self.expr(values[0]), self.tok(self.idx(args.end_byte()) - 1)])
        };
        out.push(value);
        e(self.src, out)
    }

    /// The receiver, `.` and `pathExprSegment` of a method call.
    fn method_head(&self, fe: Node, targs: Option<Node>) -> Vec<J> {
        let mut out = Vec::new();
        if let (Some(v), Some(name)) = (field(fe, "value"), field(fe, "field")) {
            out.push(self.expr(v));
            out.extend(self.toks(v.end_byte(), name.start_byte()));
            let mut seg = vec![self.segment("pathIdentSegment", self.idx(name.start_byte()))];
            if let Some(t) = targs {
                seg.push(self.tok(self.idx(t.start_byte()) - 1));
                seg.push(self.generic_args(t));
            }
            out.push(r(self.src, "pathExprSegment", seg));
        }
        out
    }

    /// `(`, the list rule of `kind` when there are arguments, `)`.
    pub(super) fn arguments(&self, args: Node, kind: &'static str) -> Vec<J> {
        let mut list = Vec::new();
        let mut attrs = Vec::new();
        for c in ch(args) {
            match c.kind() {
                "(" | ")" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                _ => list.push(self.attributed(std::mem::take(&mut attrs), c)),
            }
        }
        let mut out = vec![self.tok_at(args.start_byte())];
        if !list.is_empty() {
            out.push(r(self.src, kind, list));
        }
        out.push(self.tok(self.idx(args.end_byte()) - 1));
        out
    }

    /// An expression with its outer attributes: ANTLR's attributed expression binds tightest,
    /// so the attributes go to the leftmost operand.
    pub(super) fn attributed(&self, attrs: Vec<J>, c: Node) -> J {
        let mut tree = self.expr(c);
        if !attrs.is_empty() {
            wrap_leftmost(self.src, &mut tree, attrs);
        }
        tree
    }

    fn field_access(&self, n: Node) -> J {
        let mut out = Vec::new();
        if let (Some(v), Some(name)) = (field(n, "value"), field(n, "field")) {
            out.push(self.expr(v));
            out.extend(self.toks(v.end_byte(), name.start_byte()));
            let i = self.idx(name.start_byte());
            out.push(if self.kind(i) == "INTEGER_LITERAL" {
                r(self.src, "tupleIndex", vec![self.tok(i)])
            } else {
                self.ident(i)
            });
        }
        e(self.src, out)
    }
}

// Tuples, arrays and struct expressions.
impl B<'_, '_> {
    fn tuple(&self, n: Node) -> J {
        let mut list = Vec::new();
        let mut attrs = Vec::new();
        let mut inner = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "(" | ")" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                "inner_attribute_item" => inner.push(self.inner_attr(c)),
                _ => list.push(self.attributed(std::mem::take(&mut attrs), c)),
            }
        }
        let mut out = vec![self.tok_at(n.start_byte())];
        out.extend(inner);
        out.push(r(self.src, "tupleElements", list));
        out.push(self.tok(self.idx(n.end_byte()) - 1));
        e(self.src, out)
    }

    fn array(&self, n: Node) -> J {
        let mut list = Vec::new();
        let mut attrs = Vec::new();
        let mut inner = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "[" | "]" => {}
                "," | ";" => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                "inner_attribute_item" => inner.push(self.inner_attr(c)),
                _ => list.push(self.attributed(std::mem::take(&mut attrs), c)),
            }
        }
        let mut out = vec![self.tok_at(n.start_byte())];
        out.extend(inner);
        if !list.is_empty() {
            out.push(r(self.src, "arrayElements", list));
        }
        out.push(self.tok(self.idx(n.end_byte()) - 1));
        e(self.src, out)
    }

    fn struct_expr(&self, n: Node) -> J {
        let mut out = Vec::new();
        if let Some(name) = field(n, "name") {
            out.push(self.path_expr(name));
        }
        if let Some(body) = field(n, "body") {
            out.push(self.tok_at(body.start_byte()));
            out.extend(self.struct_body(body));
            out.push(self.tok(self.idx(body.end_byte()) - 1));
        }
        r(self.src, "structExprStruct", out)
    }

    fn struct_body(&self, body: Node) -> Vec<J> {
        let mut fields = Vec::new();
        let mut attrs = Vec::new();
        let mut base_only = None;
        for c in ch(body) {
            match c.kind() {
                "{" | "}" => {}
                "," => fields.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                "base_field_initializer" => {
                    let base = r(self.src, "structBase", self.base(c));
                    if fields.is_empty() {
                        base_only = Some(base);
                    } else {
                        fields.push(base);
                    }
                }
                _ => {
                    let mut f = std::mem::take(&mut attrs);
                    f.extend(self.field_init(c));
                    fields.push(r(self.src, "structExprField", f));
                }
            }
        }
        match base_only {
            Some(base) => vec![base],
            None if fields.is_empty() => Vec::new(),
            None => vec![r(self.src, "structExprFields", fields)],
        }
    }

    fn base(&self, c: Node) -> Vec<J> {
        let inner = named(c)[0];
        let mut out = self.toks(c.start_byte(), inner.start_byte());
        out.push(self.expr(inner));
        out
    }

    fn field_init(&self, c: Node) -> Vec<J> {
        // tree-sitter puts the outer attributes of a field inside its initializer.
        let mut out: Vec<J> = named(c).into_iter().filter(|x| x.kind() == "attribute_item").map(|x| self.outer_attr(x)).collect();
        if c.kind() == "shorthand_field_initializer" {
            let id = named(c)
                .into_iter()
                .find(|x| x.kind() == "identifier")
                .map_or(c.start_byte(), |x| x.start_byte());
            out.push(self.ident_at(id));
            return out;
        }
        if let (Some(name), Some(v)) = (field(c, "field"), field(c, "value")) {
            let i = self.idx(name.start_byte());
            out.push(if self.kind(i) == "INTEGER_LITERAL" {
                r(self.src, "tupleIndex", vec![self.tok(i)])
            } else {
                self.ident(i)
            });
            out.extend(self.toks(name.end_byte(), v.start_byte()));
            out.push(self.expr(v));
        }
        out
    }
}

// Closures.
impl B<'_, '_> {
    fn closure(&self, n: Node) -> J {
        let mut out = Vec::new();
        let params = field(n, "parameters");
        let body = field(n, "body");
        let ret = field(n, "return_type");
        let head_end = params.map_or(n.start_byte(), |p| p.start_byte());
        out.extend(self.toks(n.start_byte(), head_end));
        if let Some(p) = params {
            out.extend(self.closure_params(p));
        }
        if let Some(t) = ret {
            out.push(self.tok(self.idx(t.start_byte()) - 1));
            out.push(self.tnb(t));
            if let Some(b) = body {
                out.push(self.block(b));
            }
        } else if let Some(b) = body {
            out.push(self.expr(b));
        }
        r(self.src, "closureExpression", out)
    }

    fn closure_params(&self, p: Node) -> Vec<J> {
        let mut list = Vec::new();
        let mut attrs = Vec::new();
        for c in ch(p) {
            match c.kind() {
                "|" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                _ => {
                    let mut param = self.hidden_before(c.start_byte());
                    param.append(&mut attrs);
                    param.extend(self.closure_param(c));
                    list.push(r(self.src, "closureParam", param));
                }
            }
        }
        let first = self.idx(p.start_byte());
        let last = self.idx(p.end_byte()) - 1;
        if self.kind(first) == "'||'" {
            return vec![self.tok(first)];
        }
        let mut out = vec![self.tok(first)];
        if !list.is_empty() {
            out.push(r(self.src, "closureParameters", list));
        }
        out.push(self.tok(last));
        out
    }

    fn closure_param(&self, c: Node) -> Vec<J> {
        if c.kind() != "parameter" {
            return vec![self.pnta(c)];
        }
        let mut out = Vec::new();
        let mutable = ch(c).into_iter().find(|x| x.kind() == "mutable_specifier");
        if let Some(pat) = field(c, "pattern") {
            out.push(self.pnta_with_mut(pat, mutable));
        }
        if let Some(t) = field(c, "type") {
            out.push(self.tok(self.idx(t.start_byte()) - 1));
            out.push(self.type_(t));
        }
        out
    }
}
