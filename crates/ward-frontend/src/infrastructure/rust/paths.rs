//! Paths and generic arguments, read token by token so the segments and `::` tokens are those of
//! `RustParser.g4`; nested generic arguments, qualified types and `Fn(..)` inputs come from the
//! tree-sitter node that starts at their token.

use super::builder::{B, ch, field, named};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

#[derive(PartialEq, Clone, Copy)]
enum Arg {
    Lifetime,
    Type,
    Binding,
    Const,
}

// Path expressions and type paths.
impl B<'_, '_> {
    /// `pathInExpression`, or `qualifiedPathInExpression` when `n` starts with `<T as X>`.
    pub(super) fn path_expr(&self, n: Node) -> J {
        if let Some(q) = Self::sub(n, n.start_byte(), "bracketed_type") {
            let mut out = vec![self.qualified_type(q)];
            out.extend(self.segments(n, q.end_byte(), n.end_byte(), false));
            return r(self.src, "qualifiedPathInExpression", out);
        }
        r(self.src,
            "pathInExpression",
            self.segments(n, n.start_byte(), n.end_byte(), false),
        )
    }

    /// `pathExpression` of a path node.
    pub(super) fn path_expression(&self, n: Node) -> J {
        r(self.src, "pathExpression", vec![self.path_expr(n)])
    }

    /// `typePath`, or `qualifiedPathInType` when `n` starts with `<T as X>`.
    pub(super) fn type_path_or_qualified(&self, n: Node) -> (bool, J) {
        if let Some(q) = Self::sub(n, n.start_byte(), "bracketed_type") {
            let mut out = vec![self.qualified_type(q)];
            out.extend(self.segments(n, q.end_byte(), n.end_byte(), true));
            return (true, r(self.src, "qualifiedPathInType", out));
        }
        (false, self.type_path(n))
    }

    pub(super) fn type_path(&self, n: Node) -> J {
        r(self.src,
            "typePath",
            self.segments(n, n.start_byte(), n.end_byte(), true),
        )
    }

    /// The segments and `::` tokens of bytes `s..e` of the path `n`.
    fn segments(&self, n: Node, s: usize, e: usize, typed: bool) -> Vec<J> {
        let mut out = Vec::new();
        let (mut i, end) = (self.idx(s), self.idx(e));
        while i < end {
            if self.kind(i) == "'::'" {
                out.push(self.tok(i));
                i += 1;
                continue;
            }
            let (segment, next) = if typed {
                self.type_segment(n, i, end)
            } else {
                self.expr_segment(n, i, end)
            };
            out.push(segment);
            i = next;
        }
        out
    }

    fn expr_segment(&self, n: Node, i: usize, end: usize) -> (J, usize) {
        let mut seg = vec![self.segment("pathIdentSegment", i)];
        let mut next = i + 1;
        if next + 1 < end && self.kind(next) == "'::'" && self.kind(next + 1) == "'<'"
            && let Some(args) = Self::sub(n, self.toks[next + 1].start, "type_arguments") {
                seg.push(self.tok(next));
                seg.push(self.generic_args(args));
                next = self.idx(args.end_byte());
            }
        (r(self.src, "pathExprSegment", seg), next)
    }

    fn type_segment(&self, n: Node, i: usize, end: usize) -> (J, usize) {
        let mut seg = vec![self.segment("pathIdentSegment", i)];
        let mut next = i + 1;
        let sep = next < end && self.kind(next) == "'::'";
        let open = if sep { next + 1 } else { next };
        if open < end && matches!(self.kind(open), "'<'" | "'('") {
            let byte = self.toks[open].start;
            let part = if self.kind(open) == "'<'" {
                Self::sub(n, byte, "type_arguments").map(|a| (self.generic_args(a), a))
            } else {
                Self::sub(n, byte, "parameters").map(|p| (self.type_path_fn(p), p))
            };
            if let Some((rule, node)) = part {
                if sep {
                    seg.push(self.tok(next));
                }
                seg.push(rule);
                next = self.idx(self.fn_end(node));
            }
        }
        (r(self.src, "typePathSegment", seg), next)
    }

    /// The end of `Fn(..)` with its return type, or of generic arguments.
    fn fn_end(&self, node: Node) -> usize {
        node.parent()
            .filter(|p| p.kind() == "function_type")
            .and_then(|p| field(p, "return_type"))
            .map_or(node.end_byte(), |t| t.end_byte())
    }

    /// `typePathFn` of the parameters of `Fn(..)`.
    fn type_path_fn(&self, params: Node) -> J {
        let mut out = vec![self.tok_at(params.start_byte())];
        let inputs: Vec<Node> = named(params);
        if !inputs.is_empty() {
            let mut list = Vec::new();
            for c in ch(params) {
                match c.kind() {
                    "(" | ")" => {}
                    "," => list.push(self.tok_at(c.start_byte())),
                    _ => list.push(self.type_(c)),
                }
            }
            out.push(r(self.src, "typePathInputs", list));
        }
        out.push(self.tok_at(params.end_byte() - 1));
        let f = params.parent();
        if let (Some(f), Some(ret)) = (f, f.and_then(|p| field(p, "return_type"))) {
            out.push(self.tok(self.idx(ret.start_byte()) - 1));
            let rest = self.absorbed(f);
            if rest.is_empty() {
                out.push(self.type_(ret));
            } else {
                let mut parts = vec![ret];
                parts.extend(rest);
                out.push(r(self.src, "type_", vec![self.bounds_object(&parts)]));
            }
        }
        r(self.src, "typePathFn", out)
    }
}

// Qualified types and generic arguments.
impl B<'_, '_> {
    /// `qualifiedPathType` of a `bracketed_type`.
    fn qualified_type(&self, q: Node) -> J {
        let mut out = vec![self.tok_at(q.start_byte())];
        let inner = named(q)[0];
        if inner.kind() == "qualified_type" {
            let (ty, alias) = (field(inner, "type"), field(inner, "alias"));
            if let (Some(ty), Some(alias)) = (ty, alias) {
                out.push(self.type_(ty));
                out.push(self.tok(self.idx(alias.start_byte()) - 1));
                out.push(self.type_path(alias));
            }
        } else {
            out.push(self.type_(inner));
        }
        out.push(self.tok_at(q.end_byte() - 1));
        r(self.src, "qualifiedPathType", out)
    }

    fn arg_kind(n: Node) -> Arg {
        match n.kind() {
            "lifetime" => Arg::Lifetime,
            "type_binding" => Arg::Binding,
            "block" | "integer_literal" | "float_literal" | "string_literal" | "char_literal"
            | "boolean_literal" | "raw_string_literal" | "negative_literal" | "unary_expression" => {
                Arg::Const
            }
            _ => Arg::Type,
        }
    }

    /// `genericArgs` of `type_arguments`, with the alternative ANTLR picks. tree-sitter gives an
    /// associated type bound (`Item: Copy`) as a type followed by its `trait_bounds`; they are one
    /// binding.
    pub(super) fn generic_args(&self, n: Node) -> J {
        let kids = ch(n);
        let open = self.tok_at(n.start_byte());
        let close = self.tok(self.idx(n.end_byte()) - 1);
        let mut args: Vec<(Node, Option<Node>)> = Vec::new();
        for c in kids.iter().copied().filter(|c| !matches!(c.kind(), "<" | ">" | ",")) {
            match args.last_mut() {
                Some((_, bounds @ None)) if c.kind() == "trait_bounds" => *bounds = Some(c),
                _ => args.push((c, None)),
            }
        }
        if args.is_empty() {
            return r(self.src, "genericArgs", vec![open, close]);
        }
        let kinds: Vec<Arg> = args
            .iter()
            .map(|(a, bounds)| if bounds.is_some() { Arg::Binding } else { Self::arg_kind(*a) })
            .collect();
        let mut out = vec![open];
        if let Some(groups) = Self::grouped(&kinds) {
            self.push_groups(&args, &groups, &mut out);
        } else {
            for (k, a) in args.iter().enumerate() {
                if k > 0 {
                    out.push(self.tok(self.idx(a.0.start_byte()) - 1));
                }
                out.push(r(self.src, "genericArg", vec![self.generic_arg(*a, kinds[k])]));
            }
        }
        let (last, bounds) = args[args.len() - 1];
        let end = bounds.unwrap_or(last).end_byte();
        if self.kind_at(end) == "','" {
            out.push(self.tok_at(end));
        }
        out.push(close);
        r(self.src, "genericArgs", out)
    }

    /// The groups of alternative 2 or 3 (`'a, T, Item = X`), or `None` for alternative 4.
    fn grouped(kinds: &[Arg]) -> Option<Vec<(Arg, usize)>> {
        let mut groups: Vec<(Arg, usize)> = Vec::new();
        for &k in kinds {
            match groups.last_mut() {
                Some((g, n)) if *g == k => *n += 1,
                _ => groups.push((k, 1)),
            }
        }
        let order: Vec<Arg> = groups.iter().map(|g| g.0).collect();
        let ok = matches!(
            order.as_slice(),
            [Arg::Lifetime]
                | [Arg::Lifetime, Arg::Type]
                | [Arg::Lifetime, Arg::Binding]
                | [Arg::Lifetime, Arg::Type, Arg::Binding]
                | [Arg::Type]
                | [Arg::Type, Arg::Binding]
        );
        ok.then_some(groups)
    }

    fn push_groups(&self, args: &[(Node, Option<Node>)], groups: &[(Arg, usize)], out: &mut Vec<J>) {
        let mut at = 0;
        for (g, &(kind, count)) in groups.iter().enumerate() {
            if g > 0 {
                out.push(self.tok(self.idx(args[at].0.start_byte()) - 1));
            }
            let mut list = Vec::new();
            for (k, a) in args[at..at + count].iter().enumerate() {
                if k > 0 {
                    list.push(self.tok(self.idx(a.0.start_byte()) - 1));
                }
                list.push(self.generic_arg(*a, kind));
            }
            let name = match kind {
                Arg::Lifetime => "genericArgsLifetimes",
                Arg::Type => "genericArgsTypes",
                _ => "genericArgsBindings",
            };
            out.push(r(self.src, name, list));
            at += count;
        }
    }

    fn generic_arg(&self, (a, bounds): (Node, Option<Node>), kind: Arg) -> J {
        match kind {
            Arg::Lifetime => self.lifetime(a.start_byte()),
            Arg::Binding => self.binding(a, bounds),
            Arg::Const => r(self.src, "genericArgsConst", self.const_arg(a)),
            Arg::Type => self.type_(a),
        }
    }

    fn binding(&self, a: Node, bounds: Option<Node>) -> J {
        let mut out = vec![self.ident_at(a.start_byte())];
        if let Some(bounds) = bounds {
            out.push(self.tok_at(bounds.start_byte()));
            out.push(self.trait_bounds(bounds));
        } else if let Some(ty) = field(a, "type") {
            out.push(self.tok(self.idx(ty.start_byte()) - 1));
            out.push(self.type_(ty));
        }
        r(self.src, "genericArgsBinding", out)
    }

    /// The children of `genericArgsConst` or of a const parameter default.
    pub(super) fn const_arg(&self, a: Node) -> Vec<J> {
        match a.kind() {
            "block" => vec![self.block(a)],
            "identifier" => vec![self.segment("simplePathSegment", self.idx(a.start_byte()))],
            _ => {
                let mut toks = self.all(a);
                let last = toks.pop().unwrap_or_else(|| self.tok_at(a.start_byte()));
                toks.push(r(self.src, "literalExpression", vec![last]));
                toks
            }
        }
    }
}
