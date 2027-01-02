//! Patterns.

use ward_frontend_core::infrastructure::source::Src;
use super::builder::{B, ch, field, named, parts};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

const LITERALS: &[&str] = &[
    "integer_literal",
    "float_literal",
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "boolean_literal",
    "negative_literal",
];

// Patterns and their wrappers.
impl B<'_, '_> {
    /// `pattern`: alternatives split on `|`.
    pub(super) fn pattern(&self, n: Node) -> J {
        let mut out = Vec::new();
        self.alternatives(n, &mut out);
        r(self.src, "pattern", out)
    }

    fn alternatives(&self, n: Node, out: &mut Vec<J>) {
        if n.kind() != "or_pattern" {
            out.push(self.pnta(n));
            return;
        }
        for c in ch(n) {
            if c.is_named() {
                self.alternatives(c, out);
            } else {
                out.push(self.tok_at(c.start_byte()));
            }
        }
    }

    /// `patternNoTopAlt`.
    pub(super) fn pnta(&self, n: Node) -> J {
        self.pnta_with_mut(n, None)
    }

    /// `patternNoTopAlt` whose `mut` sits outside the tree-sitter pattern (`let mut x`).
    pub(super) fn pnta_with_mut(&self, n: Node, mutable: Option<Node>) -> J {
        let inner = if n.kind() == "range_pattern" {
            self.range_pattern(n)
        } else {
            self.pwr_with_mut(n, mutable)
        };
        r(self.src, "patternNoTopAlt", vec![inner])
    }

    /// `pattern` of a parameter whose `mut` is outside the pattern node.
    pub(super) fn pattern_with_mut(&self, n: Node, mutable: Option<Node>) -> J {
        if mutable.is_none() {
            return self.pattern(n);
        }
        r(self.src, "pattern", vec![self.pnta_with_mut(n, mutable)])
    }

    fn pwr(&self, n: Node) -> J {
        self.pwr_with_mut(n, None)
    }

    /// `patternWithoutRange`.
    fn pwr_with_mut(&self, n: Node, mutable: Option<Node>) -> J {
        let k = n.kind();
        let inner = if LITERALS.contains(&k) {
            r(self.src, "literalPattern", self.all(n))
        } else {
            match k {
                "identifier" | "mut_pattern" | "ref_pattern" | "captured_pattern" => {
                    let mut out: Vec<J> = mutable
                        .map(|m| self.tok_at(m.start_byte()))
                        .into_iter()
                        .collect();
                    out.extend(self.identifier_pattern(n));
                    r(self.src, "identifierPattern", out)
                }
                "_" => r(self.src, "wildcardPattern", self.all(n)),
                "remaining_field_pattern" => r(self.src, "restPattern", self.all(n)),
                "reference_pattern" => self.reference_pattern(n),
                "struct_pattern" => self.struct_pattern(n),
                "tuple_struct_pattern" => self.tuple_struct_pattern(n),
                "tuple_pattern" => self.tuple_pattern(n),
                "slice_pattern" => self.slice_pattern(n),
                "macro_invocation" => self.macro_invocation(n),
                _ => r(self.src, "pathPattern", vec![self.path_expr(n)]),
            }
        };
        r(self.src, "patternWithoutRange", vec![inner])
    }

    /// The children of `identifierPattern`.
    fn identifier_pattern(&self, n: Node) -> Vec<J> {
        match n.kind() {
            "identifier" => vec![self.ident_at(n.start_byte())],
            "mut_pattern" | "ref_pattern" => {
                let inner = named(n)
                    .into_iter()
                    .rfind(|c| c.kind() != "mutable_specifier");
                let mut out = self.toks(n.start_byte(), inner.map_or(n.end_byte(), |i| i.start_byte()));
                if let Some(i) = inner {
                    out.extend(self.identifier_pattern(i));
                }
                out
            }
            "captured_pattern" => {
                let kids = named(n);
                let mut out = self.identifier_pattern(kids[0]);
                // `_` is an unnamed child, so `name @ _` has no second named child.
                let rest = kids.get(1).copied().or_else(|| ch(n).into_iter().find(|c| c.kind() == "_"));
                if let Some(rest) = rest {
                    out.extend(self.toks(kids[0].end_byte(), rest.start_byte()));
                    out.push(self.pattern(rest));
                }
                out
            }
            _ => vec![self.ident_at(n.start_byte())],
        }
    }

    fn reference_pattern(&self, n: Node) -> J {
        let i = self.idx(n.start_byte());
        let node = if self.kind(i) == "'&&'" {
            named(n).into_iter().find(|c| c.kind() == "reference_pattern").unwrap_or(n)
        } else {
            n
        };
        let mut out = vec![self.tok(i)];
        // `_` is an unnamed child of a reference pattern.
        for c in ch(node).into_iter().filter(|c| c.is_named() || c.kind() == "_") {
            if c.kind() == "mutable_specifier" {
                out.push(self.tok_at(c.start_byte()));
            } else {
                out.push(self.pwr(c));
            }
        }
        r(self.src, "referencePattern", out)
    }
}

// Range, struct and tuple patterns.
impl B<'_, '_> {
    fn range_pattern(&self, n: Node) -> J {
        let (left, right) = (field(n, "left"), field(n, "right"));
        let mut out = Vec::new();
        let mut at = n.start_byte();
        if let Some(l) = left {
            out.push(self.range_bound(l));
            at = l.end_byte();
        }
        match right {
            Some(rt) => {
                out.extend(self.toks(at, rt.start_byte()));
                out.push(self.range_bound(rt));
            }
            None => out.extend(self.toks(at, n.end_byte())),
        }
        r(self.src, "rangePattern", out)
    }

    fn range_bound(&self, b: Node) -> J {
        let inner = if LITERALS.contains(&b.kind()) {
            self.all(b)
        } else {
            vec![r(self.src, "pathPattern", vec![self.path_expr(b)])]
        };
        r(self.src, "rangePatternBound", inner)
    }

    fn struct_pattern(&self, n: Node) -> J {
        let mut out = Vec::new();
        let ty = field(n, "type");
        if let Some(t) = ty {
            out.push(self.path_expr(t));
        }
        let mut fields = Vec::new();
        let mut elements = Vec::new();
        let mut attrs = Vec::new();
        for c in ch(n) {
            if ty.is_some_and(|t| t.id() == c.id()) {
                continue;
            }
            match c.kind() {
                "{" => out.push(self.tok_at(c.start_byte())),
                "}" => {}
                "," => fields.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                "remaining_field_pattern" => {
                    if let Some(J::T(_)) = fields.last() {
                        let comma = fields.pop();
                        Self::flush(self.src, &mut fields, &mut elements);
                        elements.extend(comma);
                    }
                    let mut etc = self.hidden_before(c.start_byte());
                    etc.append(&mut attrs);
                    etc.extend(self.all(c));
                    elements.push(r(self.src, "structPatternEtCetera", etc));
                }
                _ => {
                    let mut f = self.hidden_before(c.start_byte());
                    f.append(&mut attrs);
                    f.extend(self.field_pattern(c));
                    fields.push(r(self.src, "structPatternField", f));
                }
            }
        }
        if !fields.is_empty() {
            let trailing = matches!(fields.last(), Some(J::T(_))).then(|| fields.pop());
            Self::flush(self.src, &mut fields, &mut elements);
            elements.extend(trailing.flatten());
        }
        if !elements.is_empty() {
            out.push(r(self.src, "structPatternElements", elements));
        }
        out.push(self.tok(self.idx(n.end_byte()) - 1));
        r(self.src, "structPattern", out)
    }

    fn flush(src: &Src, fields: &mut Vec<J>, elements: &mut Vec<J>) {
        if !fields.is_empty() {
            elements.push(r(src, "structPatternFields", std::mem::take(fields)));
        }
    }

    fn field_pattern(&self, c: Node) -> Vec<J> {
        let mut out = Vec::new();
        let pattern = field(c, "pattern");
        let name = field(c, "name");
        if let (Some(name), Some(p)) = (name, pattern) {
            let i = self.idx(name.start_byte());
            out.push(if self.kind(i) == "INTEGER_LITERAL" {
                r(self.src, "tupleIndex", vec![self.tok(i)])
            } else {
                self.ident(i)
            });
            out.extend(self.toks(name.end_byte(), p.start_byte()));
            out.push(self.pattern(p));
            return out;
        }
        let name_start = name.map_or(c.end_byte(), |n| n.start_byte());
        out.extend(self.toks(c.start_byte(), name_start));
        out.push(self.ident_at(name_start));
        out
    }

    fn tuple_struct_pattern(&self, n: Node) -> J {
        let mut out = Vec::new();
        let ty = field(n, "type");
        let mut at = n.start_byte();
        if let Some(t) = ty {
            out.push(self.path_expr(t));
            at = t.end_byte();
        }
        let items: Vec<Node> = parts(n)
            .into_iter()
            .filter(|c| ty.is_none_or(|t| t.id() != c.id()))
            .collect();
        out.push(self.tok_at(at));
        if !items.is_empty() {
            out.push(r(self.src, "tupleStructItems", self.pattern_list(n, &items)));
        }
        out.push(self.tok(self.idx(n.end_byte()) - 1));
        r(self.src, "tupleStructPattern", out)
    }

    /// Patterns with the commas between and after them.
    fn pattern_list(&self, n: Node, items: &[Node]) -> Vec<J> {
        let mut out = Vec::new();
        for (k, p) in items.iter().enumerate() {
            if k > 0 {
                out.extend(self.toks(items[k - 1].end_byte(), p.start_byte()));
            }
            out.push(self.pattern(*p));
        }
        if let Some(last) = items.last() {
            let close = self.toks[self.idx(n.end_byte()) - 1].start;
            out.extend(self.toks(last.end_byte(), close));
        }
        out
    }

    fn tuple_pattern(&self, n: Node) -> J {
        let items = parts(n);
        let open = self.tok_at(n.start_byte());
        let close = self.tok(self.idx(n.end_byte()) - 1);
        if items.is_empty() {
            return r(self.src, "tuplePattern", vec![open, close]);
        }
        let trailing = self.kind_at(items[items.len() - 1].end_byte()) == "','";
        if items.len() == 1 && !trailing {
            if items[0].kind() == "remaining_field_pattern" {
                let rest = r(self.src, "restPattern", self.all(items[0]));
                return r(self.src, "tuplePattern", vec![open, r(self.src, "tuplePatternItems", vec![rest]), close]);
            }
            return r(self.src, "groupedPattern", vec![open, self.pattern(items[0]), close]);
        }
        let list = self.pattern_list(n, &items);
        r(self.src, "tuplePattern", vec![open, r(self.src, "tuplePatternItems", list), close])
    }

    fn slice_pattern(&self, n: Node) -> J {
        let items = parts(n);
        let mut out = vec![self.tok_at(n.start_byte())];
        if !items.is_empty() {
            out.push(r(self.src, "slicePatternItems", self.pattern_list(n, &items)));
        }
        out.push(self.tok(self.idx(n.end_byte()) - 1));
        r(self.src, "slicePattern", out)
    }
}
