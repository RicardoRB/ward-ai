//! Expressions.

use super::builder::{B, absent, ch};
use super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn prim(&self, c: Vec<J>) -> J {
        r(self.src, "expression", vec![r(self.src, "primary", c)])
    }

    pub(super) fn literal(&self, n: Node) -> J {
        let inner = match n.kind() {
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal" => r(self.src, "integerLiteral", vec![self.t(n)]),
            "decimal_floating_point_literal" | "hex_floating_point_literal" => {
                r(self.src, "floatLiteral", vec![self.t(n)])
            }
            _ => self.t(n),
        };
        r(self.src, "literal", vec![inner])
    }

    pub(super) fn arguments(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        if k.len() > 2 {
            c.push(self.expression_list(&k[1..k.len() - 1]));
        }
        c.push(self.t(k[k.len() - 1]));
        r(self.src, "arguments", c)
    }

    pub(super) fn expression_list(&self, k: &[Node]) -> J {
        r(self.src,
            "expressionList",
            k.iter()
            .map(|&x| {
                if x.kind() == "," {
                    self.t(x)
                } else {
                    self.ex(x)
                }
            })
            .collect(),
        )
    }

    pub(super) fn ex(&self, n: Node) -> J {
        let k = ch(n);
        match n.kind() {
            "identifier" | "type_identifier" => self.prim(vec![self.ident(n)]),
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal"
            | "decimal_floating_point_literal"
            | "hex_floating_point_literal"
            | "true"
            | "false"
            | "character_literal"
            | "string_literal"
            | "null_literal" => self.prim(vec![self.literal(n)]),
            "this" | "super" => self.prim(vec![self.t(n)]),
            "parenthesized_expression" => {
                self.prim(vec![self.t(k[0]), self.ex(k[1]), self.t(k[2])])
            }
            "class_literal" => self.prim(vec![self.type_or_void(k[0]), self.t(k[1]), self.t(k[2])]),
            "binary_expression" => {
                let mut c = vec![self.ex(k[0])];
                c.extend(self.op(k[1]));
                c.push(self.ex(k[2]));
                r(self.src, "expression", c)
            }
            "assignment_expression" | "ternary_expression" => {
                let c = k
                    .iter()
                    .map(|&x| if x.is_named() { self.ex(x) } else { self.t(x) })
                    .collect();
                r(self.src, "expression", c)
            }
            "unary_expression" | "update_expression" => {
                let c = k
                    .iter()
                    .map(|&x| if x.is_named() { self.ex(x) } else { self.t(x) })
                    .collect();
                r(self.src, "expression", c)
            }
            "cast_expression" => self.cast_expression(&k),
            "instanceof_expression" => self.instanceof_expression(n, &k),
            "lambda_expression" => r(self.src, "expression", vec![self.lambda(n)]),
            "switch_expression" => r(self.src,
                "expression",
                vec![r(self.src, "switchExpression", self.switch_expression(n))],
            ),
            "field_access" => self.field_access(n),
            "array_access" => r(self.src,
                "expression",
                vec![self.ex(k[0]), self.t(k[1]), self.ex(k[2]), self.t(k[3])],
            ),
            "method_invocation" => self.method_invocation(n),
            "method_reference" => self.method_reference(n),
            "object_creation_expression" => self.object_creation(n),
            "array_creation_expression" => self.array_creation(n),
            "scoped_type_identifier" | "scoped_identifier" => {
                let last = k[k.len() - 1];
                let name = if matches!(self.src.text(last), "super" | "this") {
                    self.t(last)
                } else {
                    self.ident(last)
                };
                r(self.src, "expression", vec![self.ex(k[0]), self.t(k[1]), name])
            }
            _ => r(self.src, "expression", vec![self.raw(n)]),
        }
    }

    fn cast_expression(&self, k: &[Node]) -> J {
        let mut c = vec![self.t(k[0])];
        for (i, &x) in k.iter().enumerate().skip(1) {
            match x.kind() {
                "&" | ")" => c.push(self.t(x)),
                _ if i == k.len() - 1 => c.push(self.ex(x)),
                "annotated_type" if i == 1 => {
                    let parts = ch(x);
                    c.extend(parts[..parts.len() - 1].iter().map(|&a| self.annotation(a)));
                    c.push(self.type_type(parts[parts.len() - 1]));
                }
                _ => c.push(self.type_type(x)),
            }
        }
        r(self.src, "expression", c)
    }

    fn instanceof_expression(&self, n: Node, k: &[Node]) -> J {
        let mut c = vec![self.ex(k[0]), self.t(k[1])];
        let fin = k.iter().find(|x| x.kind() == "final").copied();
        if let Some(p) = n.child_by_field_name("pattern") {
            c.push(self.pattern(p));
        } else {
            let Some(ty) = n.child_by_field_name("right") else {
                return absent(self.src);
            };
            match n.child_by_field_name("name") {
                // `typeType` is the first alternative and its classType loop takes the name
                // as one more typeIdentifier, so ANTLR never reaches `pattern` here.
                Some(name)
                    if fin.is_none()
                    && matches!(
                        ty.kind(),
                        "type_identifier" | "scoped_type_identifier" | "generic_type"
                    )
                    && !matches!(
                        self.src.text(name),
                        "var" | "yield" | "record" | "permits" | "when"
                    ) =>
                {
                    let J::R(_, mut tt) = self.type_type(ty) else {
                        return absent(self.src);
                    };
                    if let Some(J::R(_, coit)) = tt.last_mut()
                        && let Some(J::R(_, ct)) = coit.last_mut()
                    {
                        ct.push(r(self.src, "typeIdentifier", vec![self.t(name)]));
                    }
                    c.push(r(self.src, "typeType", tt));
                }
                Some(name) => c.push(self.type_pattern(fin.map(|f| self.varmod(f)), ty, name)),
                None => c.push(self.type_type(ty)),
            }
        }
        r(self.src, "expression", c)
    }
}
