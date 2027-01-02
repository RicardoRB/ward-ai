//! Types, generic parameters, bounds and where clauses.

use super::builder::{B, ch, field, named};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

// Types and bounds of objects.
impl B<'_, '_> {
    /// `type_`.
    pub(super) fn type_(&self, n: Node) -> J {
        match n.kind() {
            "bounded_type" => r(self.src, "type_", vec![self.bounded(n)]),
            "abstract_type"
                if field(n, "trait").is_some_and(|t| t.kind() == "bounded_type") =>
            {
                let bounds = field(n, "trait").map(|t| self.bounds_of(&self.flat_bounds(t)));
                let mut out = vec![self.tok_at(n.start_byte())];
                out.extend(bounds);
                r(self.src, "type_", vec![r(self.src, "implTraitType", out)])
            }
            _ => r(self.src, "type_", vec![self.tnb(n)]),
        }
    }

    /// `traitObjectType` of `A + B` or `dyn A + B`.
    fn bounded(&self, n: Node) -> J {
        let parts = self.flat_bounds(n);
        if parts.first().is_some_and(|p| Self::fn_with_return(*p)) {
            return self.tnb(parts[0]);
        }
        let mut out = Vec::new();
        let first = parts.first().map(Node::kind);
        if matches!(first, Some("dynamic_type" | "abstract_type")) {
            out.push(self.tok_at(n.start_byte()));
        }
        out.push(self.bounds_of(&parts));
        let kind = if first == Some("abstract_type") {
            "implTraitType"
        } else {
            "traitObjectType"
        };
        r(self.src, kind, out)
    }

    /// `traitObjectType` of bound nodes.
    pub(super) fn bounds_object(&self, parts: &[Node]) -> J {
        r(self.src, "traitObjectType", vec![self.bounds_of(parts)])
    }

    /// The bounds of a nested `bounded_type`, with a leading `dyn` or `impl` unwrapped.
    fn flat_bounds<'t>(&self, n: Node<'t>) -> Vec<Node<'t>> {
        let mut out = Vec::new();
        for c in named(n) {
            if c.kind() == "bounded_type" {
                out.extend(self.flat_bounds(c));
            } else {
                out.push(c);
            }
        }
        out
    }

    /// `typeParamBounds` of bound nodes; the `+` tokens come from between them.
    fn bounds_of(&self, parts: &[Node]) -> J {
        let mut out = Vec::new();
        for (k, p) in parts.iter().enumerate() {
            if k > 0 {
                out.push(self.tok(self.idx(p.start_byte()) - 1));
            }
            out.push(self.bound(*p));
            if Self::fn_with_return(*p) {
                return r(self.src, "typeParamBounds", out);
            }
        }
        if let Some(last) = parts.last()
            && self.kind_at(last.end_byte()) == "'+'" && self.trailing_plus(*last) {
                out.push(self.tok_at(last.end_byte()));
            }
        r(self.src, "typeParamBounds", out)
    }

    fn trailing_plus(&self, last: Node) -> bool {
        last.parent()
            .is_some_and(|p| p.end_byte() > last.end_byte())
    }

    /// Whether `n` is `Fn(..) -> R`, maybe under `dyn` or `impl`: ANTLR's return type is a
    /// `type_` that takes every bound after it.
    pub(super) fn fn_with_return(n: Node) -> bool {
        let f = match n.kind() {
            "dynamic_type" | "abstract_type" => field(n, "trait"),
            _ => Some(n),
        };
        f.is_some_and(|f| {
            f.kind() == "function_type"
                && field(f, "trait").is_some()
                && field(f, "return_type").is_some()
        })
    }

    /// The bounds after `Fn(..) -> R` that its return type takes: in a type, ANTLR has already
    /// read the outer type as one bound, so the return type takes the rest (in a bound list it
    /// does not).
    pub(super) fn absorbed<'t>(&self, f: Node<'t>) -> Vec<Node<'t>> {
        let mut cur = f;
        if let Some(p) = cur.parent().filter(|p| matches!(p.kind(), "dynamic_type" | "abstract_type")) {
            cur = p;
        }
        let Some(mut parent) = cur.parent() else {
            return Vec::new();
        };
        let siblings = match parent.kind() {
            "bounded_type" => {
                while let Some(up) = parent.parent().filter(|u| u.kind() == "bounded_type") {
                    parent = up;
                }
                self.flat_bounds(parent)
            }
            _ => return Vec::new(),
        };
        let at = siblings.iter().position(|s| s.id() == cur.id());
        at.map_or_else(Vec::new, |k| siblings[k + 1..].to_vec())
    }
}

// Bounds.
impl B<'_, '_> {
    /// `typeParamBound`.
    fn bound(&self, n: Node) -> J {
        let inner = match n.kind() {
            "lifetime" => self.lifetime(n.start_byte()),
            "use_bounds" => self.use_bound(n),
            "dynamic_type" | "abstract_type" => match field(n, "trait") {
                // `dyn 'a + T`: the text tree-sitter read has a type name where the lifetime is.
                Some(t) if self.is_lifetime(t.start_byte()) => self.lifetime(t.start_byte()),
                Some(t) => self.trait_bound(t),
                None => self.trait_bound(n),
            },
            _ => self.trait_bound(n),
        };
        r(self.src, "typeParamBound", vec![inner])
    }

    fn is_lifetime(&self, byte: usize) -> bool {
        let kind = self.kind_at(byte);
        kind.starts_with("''") || kind == "LIFETIME_OR_LABEL"
    }

    fn use_bound(&self, n: Node) -> J {
        let children = self
            .all(n)
            .into_iter()
            .enumerate()
            .map(|(k, t)| {
                let i = self.idx(n.start_byte()) + k;
                if self.kind(i).starts_with("''") || self.kind(i) == "LIFETIME_OR_LABEL" {
                    r(self.src, "lifetime", vec![t])
                } else if self.is_ident(i) {
                    r(self.src, "identifier", vec![t])
                } else {
                    t
                }
            })
            .collect();
        r(self.src, "useBound", children)
    }

    /// `traitBound`.
    pub(super) fn trait_bound(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut node = n;
        if n.kind() == "removed_trait_bound" {
            out.push(self.tok_at(n.start_byte()));
            node = named(n)[0];
        }
        if node.kind() == "higher_ranked_trait_bound" {
            if let Some(params) = field(node, "type_parameters") {
                out.push(self.for_lifetimes(params));
            }
            if let Some(ty) = field(node, "type") {
                node = ty;
            }
        }
        out.push(self.type_path(node));
        r(self.src, "traitBound", out)
    }

    /// `forLifetimes` of the `for<..>` whose parameters are `params`.
    pub(super) fn for_lifetimes(&self, params: Node) -> J {
        r(self.src,
            "forLifetimes",
            vec![
                self.tok(self.idx(params.start_byte()) - 1),
                self.generic_params(params),
            ],
        )
    }

    /// `typeNoBounds`.
    pub(super) fn tnb(&self, n: Node) -> J {
        let inner = match n.kind() {
            "dynamic_type" => {
                let mut out = vec![self.tok_at(n.start_byte())];
                if let Some(t) = field(n, "trait") {
                    out.push(self.trait_bound(t));
                }
                r(self.src, "traitObjectTypeOneBound", out)
            }
            "abstract_type" => {
                let mut out = vec![self.tok_at(n.start_byte())];
                if let Some(t) = field(n, "trait") {
                    out.push(self.trait_bound(t));
                }
                r(self.src, "implTraitTypeOneBound", out)
            }
            "reference_type" => self.reference_type(n),
            "pointer_type" => {
                let mut out = self.toks(n.start_byte(), n.start_byte() + 1);
                let ty = field(n, "type");
                if let Some(ty) = ty {
                    let i = self.idx(ty.start_byte());
                    out.push(self.tok(i - 1));
                    out.push(self.tnb(ty));
                }
                r(self.src, "rawPointerType", out)
            }
            "tuple_type" | "unit_type" => self.tuple_type(n),
            "array_type" => self.array_type(n),
            "never_type" => r(self.src, "neverType", self.all(n)),
            "function_type" if field(n, "trait").is_none() => self.bare_fn(n),
            "macro_invocation" => self.macro_invocation(n),
            "_" => r(self.src, "inferredType", self.all(n)),
            _ if self.kind_at(n.start_byte()) == "'_'" && n.end_byte() - n.start_byte() == 1 => {
                r(self.src, "inferredType", self.all(n))
            }
            _ => {
                let (qualified, path) = self.type_path_or_qualified(n);
                if qualified {
                    path
                } else {
                    r(self.src, "traitObjectTypeOneBound", vec![r(self.src, "traitBound", vec![path])])
                }
            }
        };
        r(self.src, "typeNoBounds", vec![inner])
    }
}

// Compound types.
impl B<'_, '_> {
    fn reference_type(&self, n: Node) -> J {
        let i = self.idx(n.start_byte());
        let node = if self.kind(i) == "'&&'" {
            field(n, "type").filter(|t| t.kind() == "reference_type").unwrap_or(n)
        } else {
            n
        };
        let mut out = vec![self.tok(i)];
        for c in ch(node) {
            match c.kind() {
                "&" => {}
                "lifetime" => out.push(self.lifetime(c.start_byte())),
                "mutable_specifier" => out.push(self.tok_at(c.start_byte())),
                _ => out.push(self.tnb(c)),
            }
        }
        r(self.src, "referenceType", out)
    }

    fn tuple_type(&self, n: Node) -> J {
        let kids = named(n);
        let trailing = kids
            .last()
            .is_some_and(|l| self.kind_at(l.end_byte()) == "','");
        if kids.len() == 1 && !trailing {
            let out = vec![
                self.tok_at(n.start_byte()),
                self.type_(kids[0]),
                self.tok(self.idx(n.end_byte()) - 1),
            ];
            return r(self.src, "parenthesizedType", out);
        }
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if c.is_named() {
                    self.type_(c)
                } else {
                    self.tok_at(c.start_byte())
                }
            })
            .collect();
        r(self.src, "tupleType", out)
    }

    fn array_type(&self, n: Node) -> J {
        let mut out = vec![self.tok_at(n.start_byte())];
        if let Some(el) = field(n, "element") {
            out.push(self.type_(el));
        }
        let kind = match field(n, "length") {
            Some(len) => {
                out.push(self.tok(self.idx(len.start_byte()) - 1));
                out.push(self.expr(len));
                "arrayType"
            }
            None => "sliceType",
        };
        out.push(self.tok(self.idx(n.end_byte()) - 1));
        r(self.src, kind, out)
    }

    /// `bareFunctionType`.
    fn bare_fn(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut quals = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "for_lifetimes" => out.push(self.for_lifetimes_node(c)),
                "function_modifiers" => quals.extend(self.modifiers(c)),
                "fn" => {
                    let quals = std::mem::take(&mut quals);
                    out.push(if quals.is_empty() {
                        self.empty("functionTypeQualifiers", c.start_byte())
                    } else {
                        r(self.src, "functionTypeQualifiers", quals)
                    });
                    out.push(self.tok_at(c.start_byte()));
                }
                "parameters" => out.extend(self.maybe_named(c)),
                _ => {}
            }
        }
        if let Some(ret) = field(n, "return_type") {
            let arrow = self.tok(self.idx(ret.start_byte()) - 1);
            out.push(r(self.src, "bareFunctionReturnType", vec![arrow, self.tnb(ret)]));
        }
        r(self.src, "bareFunctionType", out)
    }

    fn for_lifetimes_node(&self, n: Node) -> J {
        let mut lifetimes = vec![self.tok(self.idx(n.start_byte()) + 1)];
        for c in ch(n) {
            match c.kind() {
                "lifetime" => lifetimes.push(r(self.src,
                    "genericParam",
                    vec![r(self.src, "lifetimeParam", vec![self.tok_at(c.start_byte())])],
                )),
                "," => lifetimes.push(self.tok_at(c.start_byte())),
                _ => {}
            }
        }
        lifetimes.push(self.tok(self.idx(n.end_byte()) - 1));
        r(self.src,
            "forLifetimes",
            vec![self.tok_at(n.start_byte()), r(self.src, "genericParams", lifetimes)],
        )
    }

    /// `(`, `functionParametersMaybeNamedVariadic`, `)`.
    fn maybe_named(&self, params: Node) -> Vec<J> {
        let mut out = vec![self.tok_at(params.start_byte())];
        let mut list = Vec::new();
        let mut variadic = false;
        let mut attrs = Vec::new();
        for c in ch(params) {
            match c.kind() {
                "(" | ")" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                "variadic_parameter" => {
                    variadic = true;
                    list.append(&mut attrs);
                    list.extend(self.all(c));
                }
                _ => {
                    let mut param = std::mem::take(&mut attrs);
                    param.extend(self.maybe_named_param(c));
                    list.push(r(self.src, "maybeNamedParam", param));
                }
            }
        }
        if !list.is_empty() {
            let inner = if variadic {
                "maybeNamedFunctionParametersVariadic"
            } else {
                "maybeNamedFunctionParameters"
            };
            out.push(r(self.src, "functionParametersMaybeNamedVariadic", vec![r(self.src, inner, list)]));
        }
        out.push(self.tok(self.idx(params.end_byte()) - 1));
        out
    }

    fn maybe_named_param(&self, c: Node) -> Vec<J> {
        if c.kind() == "parameter" {
            let mut out = Vec::new();
            if let Some(p) = field(c, "pattern") {
                out.push(self.ident_at(p.start_byte()));
                out.push(self.tok_at(p.end_byte()));
            }
            if let Some(ty) = field(c, "type") {
                out.push(self.type_(ty));
            }
            out
        } else {
            vec![self.type_(c)]
        }
    }
}

// Generic parameters and where clauses.
impl B<'_, '_> {
    /// `genericParams` of `type_parameters`.
    pub(super) fn generic_params(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut attrs = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "<" | ">" | "," => out.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                _ => {
                    let mut param = std::mem::take(&mut attrs);
                    param.push(self.generic_param(c));
                    out.push(r(self.src, "genericParam", param));
                }
            }
        }
        r(self.src, "genericParams", out)
    }

    fn generic_param(&self, c: Node) -> J {
        match c.kind() {
            "lifetime_parameter" => {
                let mut out = vec![self.tok_at(c.start_byte())];
                if let Some(b) = field(c, "bounds") {
                    out.push(self.tok_at(b.start_byte()));
                    out.push(self.lifetime_bounds(b));
                }
                r(self.src, "lifetimeParam", out)
            }
            "const_parameter" => self.const_param(c),
            _ => {
                let mut out = vec![self.ident_at(c.start_byte())];
                if let Some(b) = field(c, "bounds") {
                    out.push(self.tok_at(b.start_byte()));
                    out.push(self.trait_bounds(b));
                }
                if let Some(d) = field(c, "default_type") {
                    out.push(self.tok(self.idx(d.start_byte()) - 1));
                    out.push(self.type_(d));
                }
                r(self.src, "typeParam", out)
            }
        }
    }

    fn const_param(&self, c: Node) -> J {
        let mut out = vec![
            self.tok_at(c.start_byte()),
            self.ident(self.idx(c.start_byte()) + 1),
        ];
        if let Some(ty) = field(c, "type") {
            out.push(self.tok(self.idx(ty.start_byte()) - 1));
            out.push(self.type_(ty));
        }
        if let Some(v) = field(c, "value") {
            out.push(self.tok(self.idx(v.start_byte()) - 1));
            if v.kind() == "identifier" {
                out.push(self.ident_at(v.start_byte()));
            } else {
                out.extend(self.const_arg(v));
            }
        }
        r(self.src, "constParam", out)
    }

    /// `typeParamBounds` of a `trait_bounds` node, without its leading `:`.
    pub(super) fn trait_bounds(&self, b: Node) -> J {
        let mut out = Vec::new();
        for c in ch(b) {
            match c.kind() {
                ":" => {}
                "+" => out.push(self.tok_at(c.start_byte())),
                _ => out.push(self.bound(c)),
            }
        }
        r(self.src, "typeParamBounds", out)
    }

    /// `lifetimeBounds` of a `trait_bounds` node, without its leading `:`.
    pub(super) fn lifetime_bounds(&self, b: Node) -> J {
        let mut out = Vec::new();
        for c in ch(b) {
            match c.kind() {
                ":" => {}
                "lifetime" => out.push(self.lifetime(c.start_byte())),
                _ => out.push(self.tok_at(c.start_byte())),
            }
        }
        r(self.src, "lifetimeBounds", out)
    }

    /// `whereClause`.
    pub(super) fn where_clause(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "where_predicate" => out.push(r(self.src, "whereClauseItem", vec![self.where_item(c)])),
                _ => out.push(self.tok_at(c.start_byte())),
            }
        }
        r(self.src, "whereClause", out)
    }

    fn where_item(&self, c: Node) -> J {
        let left = field(c, "left");
        let bounds = field(c, "bounds");
        if let Some(l) = left.filter(|l| l.kind() == "lifetime") {
            let mut out = vec![self.lifetime(l.start_byte())];
            if let Some(b) = bounds {
                out.push(self.tok_at(b.start_byte()));
                out.push(self.lifetime_bounds(b));
            }
            return r(self.src, "lifetimeWhereClauseItem", out);
        }
        let mut out = Vec::new();
        if let Some(mut l) = left {
            if l.kind() == "higher_ranked_trait_bound" {
                if let Some(params) = field(l, "type_parameters") {
                    out.push(self.for_lifetimes(params));
                }
                if let Some(ty) = field(l, "type") {
                    l = ty;
                }
            }
            out.push(self.type_(l));
        }
        if let Some(b) = bounds {
            out.push(self.tok_at(b.start_byte()));
            out.push(self.trait_bounds(b));
        }
        r(self.src, "typeBoundWhereClauseItem", out)
    }
}
