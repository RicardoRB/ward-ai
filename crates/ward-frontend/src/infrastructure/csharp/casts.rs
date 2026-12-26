//! `(T)(x)`: the grammar tries a primary expression before a cast, and reads a call of the
//! parenthesized name `T` when the operand starts with a parenthesis.

use super::builder::{B, ch, field, is_value, named};
use super::expressions::{Lv, wrap};
use super::node::{J, r};
use super::primary::unroll;
use tree_sitter::Node;

/// The children of a type argument list of two arguments: `<`, argument, `,`, argument and `>`.
const TWO_ARGUMENT_LIST_CHILDREN: usize = 5;

impl B<'_, '_> {
    /// The call a cast reads as, if it does.
    pub(super) fn cast_as_call(&self, n: Node) -> Option<J> {
        let ty = field(n, "type")?;
        let value = field(n, "value")?;
        let callee = self.type_as_expression(ty)?;
        let mut ops = Vec::new();
        let base = unroll(value, &mut ops);
        if !matches!(base.kind(), "parenthesized_expression" | "tuple_expression") {
            return None;
        }
        ops.reverse();
        let parts = ch(n);
        let parenthesized = r(self.src,
            "parenthesized_expression",
            vec![self.t(parts[0]), wrap(self.src, callee, Lv::Primary, Lv::Expr), self.t(parts[2])],
        );
        let mut call = vec![r(self.src, "primary_expression", vec![parenthesized])];
        call.extend(self.parenthesized_arguments(base));
        let head = r(self.src, "primary_expression", call);
        Some(self.chain_from(head, ops.into_iter().peekable()))
    }

    /// `(x is G<A, B> k)`: the grammar reads a tuple of `x is G < A` and `B > k`.
    pub(super) fn generic_test_as_tuple(&self, n: Node) -> Option<J> {
        let parts = ch(n);
        let test = parts.get(1).filter(|t| t.kind() == "is_pattern_expression")?;
        let pattern = field(*test, "pattern").filter(|p| p.kind() == "declaration_pattern")?;
        let ty = field(pattern, "type").filter(|t| t.kind() == "generic_name")?;
        let name = field(pattern, "name").filter(|t| t.kind() == "identifier")?;
        let [generic, arguments] = named(ty)[..] else {
            return None;
        };
        let args = ch(arguments);
        let simple = args.iter().filter(|a| is_value(**a)).all(|a| a.kind() == "identifier");
        if !simple || args.len() < TWO_ARGUMENT_LIST_CHILDREN {
            return None;
        }
        let inner = ch(*test);
        let is = r(self.src,
            "operator_expression",
            vec![self.expr_at(inner[0], Lv::Operator), self.t(inner[1]), self.type_as_pattern(generic)],
        );
        let element = |j: (J, Lv)| r(self.src, "tuple_element", vec![wrap(self.src, j.0, j.1, Lv::Expr)]);
        let last = args.len() - 2;
        let mut out = vec![self.t(parts[0])];
        out.push(element(self.binary_of((is, Lv::Operator), args[0], self.expr_raw(args[1]))));
        for &a in &args[2..last] {
            out.push(if is_value(a) { element(self.expr_raw(a)) } else { self.t(a) });
        }
        out.push(element(self.binary_of(self.expr_raw(args[last]), args[last + 1], self.expr_raw(name))));
        out.push(self.t(parts[2]));
        Some(r(self.src, "tuple_expression", out))
    }

    /// `'(' argument_list ')'` of a parenthesized expression or tuple.
    fn parenthesized_arguments(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        if n.kind() == "parenthesized_expression" {
            let value = r(self.src, "argument_value", vec![self.expr_at(parts[1], Lv::Expr)]);
            let list = r(self.src, "argument_list", vec![r(self.src, "argument", vec![value])]);
            return vec![self.t(parts[0]), list, self.t(parts[2])];
        }
        let list = parts[1..parts.len() - 1]
            .iter()
            .map(|&c| if is_value(c) { self.argument(c) } else { self.t(c) })
            .collect();
        vec![self.t(parts[0]), r(self.src, "argument_list", list), self.t(parts[parts.len() - 1])]
    }

    /// A type name as the primary expression it also reads as.
    fn type_as_expression(&self, n: Node) -> Option<J> {
        match n.kind() {
            "identifier" | "generic_name" => Some(self.primary(n)),
            "qualified_name" => {
                let parts = named(n);
                let receiver = if parts[0].kind() == "alias_qualified_name" {
                    self.qualified_alias_member(parts[0])
                } else {
                    self.type_as_expression(parts[0])?
                };
                let mut out = vec![receiver];
                out.push(self.t(ch(n)[1]));
                self.member_name_parts(parts[1], &mut out);
                Some(r(self.src, "primary_expression", out))
            }
            _ => None,
        }
    }
}
