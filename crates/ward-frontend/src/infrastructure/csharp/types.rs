//! Types and names: `type_`, `non_array_type`, `type_name` and `namespace_or_type_name`.

use super::builder::{B, ch, named};
use super::newer::with_tuple_type;
use super::node::{J, r};
use tree_sitter::Node;

/// The parts of a member access: the receiver, the `.` and the name.
const MEMBER_ACCESS_PARTS: usize = 3;

// Type syntax.
impl B<'_, '_> {
    /// The `type_` rule.
    pub(super) fn ty(&self, n: Node) -> J {
        if n.kind() == "ref_type" {
            return self.ty(super::builder::field(n, "type").unwrap_or(n));
        }
        if n.kind() == "pointer_type" {
            return r(self.src, "type_", vec![self.pointer_type(n)]);
        }
        let mut out = Vec::new();
        self.type_parts(n, &mut out);
        r(self.src, "type_", out)
    }

    /// The children of `type_`: the element type, then `?` and rank specifiers in source order.
    fn type_parts(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            "nullable_type" => {
                let parts = ch(n);
                self.type_parts(parts[0], out);
                out.push(r(self.src, "nullable_type_annotation", vec![self.t(parts[1])]));
            }
            "array_type" => {
                let parts = named(n);
                self.type_parts(parts[0], out);
                out.push(self.rank_specifier(parts[1]));
            }
            _ => out.push(self.non_array_type(n)),
        }
    }

    pub(super) fn rank_specifier(&self, n: Node) -> J {
        r(self.src, "rank_specifier", ch(n).into_iter().map(|c| self.t(c)).collect())
    }

    pub(super) fn non_array_type(&self, n: Node) -> J {
        let inner = match n.kind() {
            "predefined_type" => match self.text(n) {
                "object" | "string" => self.t(n),
                _ => self.simple_type(n),
            },
            "tuple_type" => self.tuple_type(n),
            "identifier" if self.text(n).starts_with('(') => self.named_tuple(n),
            _ => self.type_name(n),
        };
        r(self.src, "non_array_type", vec![inner])
    }

    /// `simple_type` of a predefined numeric or `bool` type.
    pub(super) fn simple_type(&self, n: Node) -> J {
        let token = self.t(n);
        let inner = match self.text(n) {
            "bool" => token,
            "decimal" => r(self.src, "numeric_type", vec![token]),
            "float" | "double" => r(self.src,
                "numeric_type",
                vec![r(self.src, "floating_point_type", vec![token])],
            ),
            _ => r(self.src, "numeric_type", vec![r(self.src, "integral_type", vec![token])]),
        };
        r(self.src, "simple_type", vec![inner])
    }

    fn tuple_type(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if c.kind() == "tuple_element" {
                    let parts = named(c);
                    let mut element = vec![self.ty(parts[0])];
                    if let Some(&name) = parts.get(1) {
                        element.push(self.ident(name));
                    }
                    r(self.src, "tuple_type_element", element)
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src, "tuple_type", out)
    }

    /// A tuple type that was parsed as a name (see `newer::rewrite`), which ends before the next
    /// token.
    fn named_tuple(&self, n: Node) -> J {
        let next = self.leaves.partition_point(|&(start, _)| start < n.end_byte());
        let end = self.leaves.get(next).map_or(n.end_byte(), |&(start, _)| start);
        with_tuple_type(self.src.text, n.start_byte(), end, |tuple| self.tuple_type(tuple))
            .unwrap_or_else(|| self.type_name(n))
    }

    fn pointer_type(&self, n: Node) -> J {
        let mut stars = Vec::new();
        let mut base = n;
        while base.kind() == "pointer_type" {
            let parts = ch(base);
            stars.push(self.t(parts[1]));
            base = parts[0];
        }
        let mut out = vec![match (base.kind(), self.text(base)) {
            ("predefined_type", "void") => self.t(base),
            ("predefined_type", "object" | "string") => self.type_name(base),
            ("predefined_type", _) => self.simple_type(base),
            _ => self.type_name(base),
        }];
        stars.reverse();
        out.extend(stars);
        r(self.src, "pointer_type", out)
    }
}

// Type names and type arguments.
impl B<'_, '_> {
    /// Whether an expression node also reads as a type name.
    pub(super) fn is_type_like(n: Node) -> bool {
        match n.kind() {
            "identifier" | "generic_name" | "qualified_name" | "alias_qualified_name" => true,
            "member_access_expression" => {
                let parts = ch(n);
                parts.len() == MEMBER_ACCESS_PARTS
                    && Self::is_type_like(parts[0])
                    && matches!(parts[2].kind(), "identifier" | "generic_name")
            }
            _ => false,
        }
    }

    /// `return_type`: `void` or a type.
    pub(super) fn return_type(&self, n: Node) -> J {
        if n.kind() == "ref_type" {
            return self.return_type(super::builder::field(n, "type").unwrap_or(n));
        }
        if n.kind() == "predefined_type" && self.text(n) == "void" {
            r(self.src, "return_type", vec![self.t(n)])
        } else {
            r(self.src, "return_type", vec![self.ty(n)])
        }
    }

    pub(super) fn type_name(&self, n: Node) -> J {
        r(self.src, "type_name", vec![self.namespace_or_type_name(n)])
    }

    pub(super) fn namespace_or_type_name(&self, n: Node) -> J {
        let mut out = Vec::new();
        self.name_segments(n, &mut out);
        r(self.src, "namespace_or_type_name", out)
    }

    /// The segments of a dotted name: `identifier type_argument_list?` separated by `.`, with an
    /// alias-qualified first segment as `qualified_alias_member`.
    pub(super) fn name_segments(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            "qualified_name" => {
                for c in ch(n) {
                    if c.kind() == "." {
                        out.push(self.t(c));
                    } else {
                        self.name_segments(c, out);
                    }
                }
            }
            "generic_name" => {
                let parts = named(n);
                out.push(self.ident(parts[0]));
                out.push(self.type_argument_list(parts[1]));
            }
            "alias_qualified_name" => out.push(self.qualified_alias_member(n)),
            // An expression the grammar reads as a type: `a.b` in a pattern or declaration.
            "member_access_expression" => {
                let parts = ch(n);
                self.name_segments(parts[0], out);
                out.push(self.t(parts[1]));
                self.name_segments(parts[2], out);
            }
            _ => out.push(self.ident(n)),
        }
    }

    pub(super) fn qualified_alias_member(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "::" => out.push(self.t(c)),
                "generic_name" => {
                    let parts = named(c);
                    out.push(self.ident(parts[0]));
                    out.push(self.type_argument_list(parts[1]));
                }
                _ => out.push(self.ident(c)),
            }
        }
        r(self.src, "qualified_alias_member", out)
    }

    pub(super) fn type_argument_list(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| match c.kind() {
                "<" | ">" | "," => self.t(c),
                _ => r(self.src, "type_argument", vec![self.ty(c)]),
            })
            .collect();
        r(self.src, "type_argument_list", out)
    }
}
