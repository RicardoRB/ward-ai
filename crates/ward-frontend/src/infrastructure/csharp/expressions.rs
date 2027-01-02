//! Expressions: the precedence levels of `CSharpParser.g4`, operators, casts, assignments and
//! lambdas. Every expression is built at its own level and wrapped up to the level its parent
//! rule asks for.

use ward_frontend_core::infrastructure::source::Src;
use super::builder::{B, ch, field, is_tok, named, is_value};
use super::node::{J, r};
use tree_sitter::Node;

/// The expression levels, from the tightest to the loosest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Lv {
    Primary,
    Unary,
    Range,
    Shift,
    Operator,
    Conditional,
    NonAssign,
    Expr,
}

const LEVELS: [Lv; 8] = [
    Lv::Primary,
    Lv::Unary,
    Lv::Range,
    Lv::Shift,
    Lv::Operator,
    Lv::Conditional,
    Lv::NonAssign,
    Lv::Expr,
];

fn level_name(lv: Lv) -> &'static str {
    match lv {
        Lv::Primary => "primary_expression",
        Lv::Unary => "unary_expression",
        Lv::Range => "range_expression",
        Lv::Shift => "shift_expression",
        Lv::Operator => "operator_expression",
        Lv::Conditional => "conditional_expression",
        Lv::NonAssign => "non_assignment_expression",
        Lv::Expr => "expression",
    }
}

/// Wraps `j`, a node of level `from`, in the rules up to level `to`.
pub(super) fn wrap(src: &Src, j: J, from: Lv, to: Lv) -> J {
    LEVELS
        .iter()
        .filter(|&&lv| lv > from && lv <= to)
        .fold(j, |inner, &lv| r(src, level_name(lv), vec![inner]))
}

fn is_shift_op(op: &str) -> bool {
    matches!(op, "*" | "/" | "%" | "+" | "-" | "<<" | ">>" | ">>>")
}

// Expressions, operators and ranges.
impl B<'_, '_> {
    /// The expression `n` at level `want`.
    pub(super) fn expr_at(&self, n: Node, want: Lv) -> J {
        if matches!(want, Lv::NonAssign | Lv::Expr)
            && let Some(declaration) = self.pointer_declaration(n)
        {
            return wrap(self.src, declaration, Lv::NonAssign, want);
        }
        let (j, lv) = self.expr_raw(n);
        wrap(self.src, j, lv, want)
    }

    /// `a * b` with a type-like `a`: the grammar tries `declaration_expression` first and reads
    /// a pointer declaration.
    fn pointer_declaration(&self, n: Node) -> Option<J> {
        if n.kind() != "binary_expression" {
            return None;
        }
        let parts = ch(n);
        let pointer = parts[1].kind() == "*"
            && Self::is_type_like(parts[0])
            && parts[2].kind() == "identifier";
        if !pointer {
            return None;
        }
        let ty = r(self.src, "pointer_type", vec![self.type_name(parts[0]), self.t(parts[1])]);
        let local = r(self.src, "local_variable_type", vec![r(self.src, "type_", vec![ty])]);
        Some(r(self.src,
            "non_assignment_expression",
            vec![r(self.src, "declaration_expression", vec![local, self.ident(parts[2])])],
        ))
    }

    /// The expression `n` as a node of its own level.
    pub(super) fn expr_raw(&self, n: Node) -> (J, Lv) {
        if let Some(spliced) = self.spliced.borrow_mut().remove(&n.id()) {
            return spliced;
        }
        if let Some(unary) = self.unary_receiver(n) {
            return unary;
        }
        if let Some(test) = self.var_tuple_test(n) {
            return (test, Lv::Operator);
        }
        if (n.kind() == "is_pattern_expression" || super::primary::is_chain(n.kind()))
            && let Some(regrouped) = self.regroup(n)
        {
            return regrouped;
        }
        self.expr_raw_plain(n)
    }

    /// The expression `n` as a node of its own level, without regrouping it.
    pub(super) fn expr_raw_plain(&self, n: Node) -> (J, Lv) {
        match n.kind() {
            "binary_expression" => self.binary(n),
            "as_expression" | "is_expression" | "is_pattern_expression" => self.type_test(n),
            "conditional_expression" => (self.conditional(n), Lv::Conditional),
            "assignment_expression" => (self.assignment(n), Lv::Expr),
            "lambda_expression" => (
                r(self.src, "non_assignment_expression", vec![self.lambda(n)]),
                Lv::NonAssign,
            ),
            "query_expression" => (
                r(self.src, "non_assignment_expression", vec![self.query(n)]),
                Lv::NonAssign,
            ),
            "declaration_expression" => (
                r(self.src, "non_assignment_expression", vec![self.declaration_expression(n)]),
                Lv::NonAssign,
            ),
            "range_expression" => (self.range(n), Lv::Range),
            "cast_expression" if let Some(call) = self.cast_as_call(n) => (call, Lv::Primary),
            "prefix_unary_expression" | "await_expression" | "cast_expression" => {
                (r(self.src, "unary_expression", self.unary_children(n)), Lv::Unary)
            }
            "throw_expression" => {
                let parts = ch(n);
                (
                    r(self.src,
                        "operator_expression",
                        vec![self.t(parts[0]), self.expr_at(parts[1], Lv::Operator)],
                    ),
                    Lv::Operator,
                )
            }
            "switch_expression" => (self.switch_expression(n), Lv::Shift),
            "with_expression" => (self.with_expression(n), Lv::Shift),
            "ref_expression" => {
                let parts = ch(n);
                self.expr_raw(parts[parts.len() - 1])
            }
            _ => (self.primary(n), Lv::Primary),
        }
    }

    fn binary(&self, n: Node) -> (J, Lv) {
        if let Some(regrouped) = self.regroup(n) {
            return regrouped;
        }
        let left = field(n, "left").unwrap_or(n);
        let right = field(n, "right").unwrap_or(n);
        let op = field(n, "operator").unwrap_or(n);
        self.binary_of(self.expr_raw(left), op, self.expr_raw(right))
    }

    /// The binary operation `op` on two built operands.
    pub(super) fn binary_of(&self, left: (J, Lv), op: Node, right: (J, Lv)) -> (J, Lv) {
        let text = self.text(op);
        let op_j = match text {
            ">>" => r(self.src, "right_shift", self.split(op)),
            ">>>" => r(self.src, "right_shift_unsigned", self.split(op)),
            _ => self.t(op),
        };
        let lv = if is_shift_op(text) { Lv::Shift } else { Lv::Operator };
        let operands = [left, right].map(|(j, from)| wrap(self.src, j, from, lv));
        let [left, right] = operands;
        (r(self.src, level_name(lv), vec![left, op_j, right]), lv)
    }

    fn type_test(&self, n: Node) -> (J, Lv) {
        let parts = ch(n);
        let left = self.expr_at(parts[0], Lv::Operator);
        let op = self.t(parts[1]);
        let right = if is_tok(parts[1], "as") {
            self.ty(parts[2])
        } else if n.kind() == "is_expression" {
            self.type_as_pattern(parts[2])
        } else {
            self.pattern(parts[2])
        };
        (r(self.src, "operator_expression", vec![left, op, right]), Lv::Operator)
    }

    fn conditional(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.expr_at(parts[0], Lv::Operator)];
        for &c in &parts[1..] {
            if !is_value(c) {
                out.push(self.t(c));
            } else if c.kind() == "ref_expression" {
                let inner = ch(c);
                out.push(self.t(inner[0]));
                out.push(r(self.src, "variable_reference", vec![self.expr_at(inner[1], Lv::Expr)]));
            } else {
                out.push(self.expr_at(c, Lv::Expr));
            }
        }
        r(self.src, "conditional_expression", out)
    }

    fn assignment(&self, n: Node) -> J {
        let left = field(n, "left").unwrap_or(n);
        let right = field(n, "right").unwrap_or(n);
        let op = field(n, "operator").unwrap_or(n);
        let mut operator = match self.text(op) {
            ">>=" => vec![r(self.src, "right_shift_assignment", self.split(op))],
            ">>>=" => vec![r(self.src, "right_shift_unsigned_assignment", self.split(op))],
            _ => vec![self.t(op)],
        };
        let value = if right.kind() == "ref_expression" {
            let inner = ch(right);
            operator.push(self.t(inner[0]));
            self.expr_at(inner[1], Lv::Expr)
        } else {
            self.expr_at(right, Lv::Expr)
        };
        r(self.src,
            "expression",
            vec![
                self.expr_at(left, Lv::NonAssign),
                r(self.src, "assignment_operator", operator),
                value,
            ],
        )
    }

    fn range(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if is_value(c) {
                    self.expr_at(c, Lv::Unary)
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src, "range_expression", out)
    }
}

// Unary operators, casts and declaration expressions.
impl B<'_, '_> {
    /// The children of `unary_expression` for a prefix operator, `await` or a cast.
    pub(super) fn unary_children(&self, n: Node) -> Vec<J> {
        match n.kind() {
            "await_expression" => {
                let parts = ch(n);
                vec![r(self.src,
                    "await_expression",
                    vec![self.t(parts[0]), self.expr_at(parts[1], Lv::Unary)],
                )]
            }
            "cast_expression" => vec![self.cast(n)],
            _ => self.prefix(n),
        }
    }

    fn prefix(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let op = parts[0];
        let operand = self.expr_at(parts[1], Lv::Unary);
        match self.text(op) {
            "!" => vec![r(self.src, "logical_negation_operator", vec![self.t(op)]), operand],
            "++" => vec![r(self.src, "pre_increment_expression", vec![self.t(op), operand])],
            "--" => vec![r(self.src, "pre_decrement_expression", vec![self.t(op), operand])],
            "*" => vec![r(self.src, "pointer_indirection_expression", vec![self.t(op), operand])],
            "&" => vec![r(self.src, "addressof_expression", vec![self.t(op), operand])],
            _ => vec![self.t(op), operand],
        }
    }

    fn cast(&self, n: Node) -> J {
        let parts = ch(n);
        let ty = field(n, "type").unwrap_or(parts[1]);
        let value = field(n, "value").unwrap_or(parts[parts.len() - 1]);
        let open = self.t(parts[0]);
        let close = self.t(parts[parts.len() - 2]);
        if let Some(simple) = self.simple_cast_type(ty) {
            let mut out = vec![open];
            out.extend(simple);
            out.push(close);
            out.push(self.expr_at(value, Lv::Unary));
            return r(self.src, "cast_expression", out);
        }
        r(self.src,
            "cast_expression",
            vec![open, self.ty(ty), close, self.non_sign(value)],
        )
    }

    /// `simple_type nullable_type_annotation?` when the cast type is a numeric or `bool` type.
    fn simple_cast_type(&self, ty: Node) -> Option<Vec<J>> {
        let simple = |n: Node| {
            n.kind() == "predefined_type" && !matches!(self.text(n), "object" | "string" | "void")
        };
        if simple(ty) {
            return Some(vec![self.simple_type(ty)]);
        }
        if ty.kind() == "nullable_type" {
            let parts = ch(ty);
            if simple(parts[0]) {
                return Some(vec![
                    self.simple_type(parts[0]),
                    r(self.src, "nullable_type_annotation", vec![self.t(parts[1])]),
                ]);
            }
        }
        None
    }

    /// `non_sign_unary_expression`: the operand of a cast to a type that is not a simple type.
    fn non_sign(&self, n: Node) -> J {
        let (j, lv) = self.expr_raw(n);
        let children = match (lv, j) {
            (Lv::Unary, J::R(_, children)) => children,
            (Lv::Primary, j) => vec![j],
            (lv, j) => vec![wrap(self.src, j, lv, Lv::Primary)],
        };
        r(self.src, "non_sign_unary_expression", children)
    }

    fn declaration_expression(&self, n: Node) -> J {
        let ty = field(n, "type").unwrap_or(n);
        let name = field(n, "name").unwrap_or(n);
        r(self.src,
            "declaration_expression",
            vec![self.local_variable_type(ty), self.ident(name)],
        )
    }
}

// switch and with expressions.
impl B<'_, '_> {
    fn switch_expression(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.expr_at(parts[0], Lv::Shift)];
        let mut arms = Vec::new();
        for &c in &parts[1..] {
            match c.kind() {
                "switch_expression_arm" => arms.push(self.switch_arm(c)),
                "," => arms.push(self.t(c)),
                "}" => {
                    if !arms.is_empty() {
                        out.push(r(self.src, "switch_expression_arms", std::mem::take(&mut arms)));
                    }
                    out.push(self.t(c));
                }
                _ => out.push(self.t(c)),
            }
        }
        r(self.src, "shift_expression", out)
    }

    fn switch_arm(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.pattern(parts[0])];
        for &c in &parts[1..] {
            match c.kind() {
                "when_clause" => out.push(self.case_guard(c)),
                "=>" => out.push(self.t(c)),
                _ => out.push(r(self.src,
                    "switch_expression_arm_expression",
                    vec![self.expr_at(c, Lv::Expr)],
                )),
            }
        }
        r(self.src, "switch_expression_arm", out)
    }

    fn with_expression(&self, n: Node) -> J {
        let parts = ch(n);
        let init = parts[2..]
            .iter()
            .map(|&c| {
                if c.kind() == "with_initializer" {
                    self.member_initializer(c)
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src,
            "shift_expression",
            vec![
                self.expr_at(parts[0], Lv::Shift),
                self.t(parts[1]),
                r(self.src, "with_initializer", init),
            ],
        )
    }

    /// `member_initializer` of an assignment in an object or `with` initializer.
    pub(super) fn member_initializer(&self, n: Node) -> J {
        let parts = ch(n);
        let target = parts[0];
        let target_j = if target.kind() == "element_binding_expression" {
            r(self.src, "initializer_target", self.bracket_arguments(target))
        } else {
            r(self.src, "initializer_target", vec![self.ident(target)])
        };
        let value = parts[parts.len() - 1];
        let value_j = if value.kind() == "initializer_expression" {
            r(self.src, "initializer_value", vec![self.object_or_collection(value)])
        } else {
            r(self.src, "initializer_value", vec![self.expr_at(value, Lv::Expr)])
        };
        r(self.src, "member_initializer", vec![target_j, self.t(parts[1]), value_j])
    }

    /// `'[' argument_list ']'` of a bracketed argument list or element binding.
    pub(super) fn bracket_arguments(&self, n: Node) -> Vec<J> {
        let list = if n.kind() == "bracketed_argument_list" {
            n
        } else {
            named(n)
                .into_iter()
                .find(|c| c.kind() == "bracketed_argument_list")
                .unwrap_or(n)
        };
        self.arguments(list)
    }
}

// Lambdas.
impl B<'_, '_> {
    /// The `lambda_expression` rule.
    pub(super) fn lambda(&self, n: Node) -> J {
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        let params = field(n, "parameters");
        let ret = field(n, "type");
        let body = field(n, "body");
        for c in ch(n) {
            match c.kind() {
                "modifier" => out.push(r(self.src, "lambda_modifier", vec![self.t(leaf(c))])),
                "async" | "static" => out.push(r(self.src, "lambda_modifier", vec![self.t(c)])),
                "=>" => out.push(self.t(c)),
                _ if ret.is_some_and(|t| t.id() == c.id()) => out.push(self.return_type(c)),
                _ if params.is_some_and(|t| t.id() == c.id()) => {
                    out.push(self.lambda_signature(c, ret.is_some()));
                }
                _ if body.is_some_and(|t| t.id() == c.id()) => out.push(self.lambda_body(c)),
                _ => {}
            }
        }
        r(self.src, "lambda_expression", out)
    }

    fn lambda_signature(&self, n: Node, typed_return: bool) -> J {
        if matches!(n.kind(), "identifier" | "implicit_parameter") {
            return r(self.src,
                "anonymous_function_signature",
                vec![r(self.src,
                    "implicit_anonymous_function_signature",
                    vec![r(self.src, "implicit_anonymous_function_parameter", vec![self.ident(n)])],
                )],
            );
        }
        let explicit = typed_return
            || named(n).is_empty()
            || named(n).iter().any(|p| field(*p, "type").is_some() || p.child_count() > 1);
        let signature = if explicit {
            self.explicit_signature(n)
        } else {
            self.implicit_signature(n)
        };
        if typed_return {
            signature
        } else {
            r(self.src, "anonymous_function_signature", vec![signature])
        }
    }

    pub(super) fn explicit_signature(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut list = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "(" => out.push(self.t(c)),
                ")" => {
                    if !list.is_empty() {
                        out.push(r(self.src,
                            "explicit_anonymous_function_parameter_list",
                            std::mem::take(&mut list),
                        ));
                    }
                    out.push(self.t(c));
                }
                "," => list.push(self.t(c)),
                _ => list.push(match self.parameter(c) {
                    J::R(_, children) => r(self.src, "explicit_anonymous_function_parameter", children),
                    other => other,
                }),
            }
        }
        r(self.src, "explicit_anonymous_function_signature", out)
    }

    fn implicit_signature(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut list = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "(" => out.push(self.t(c)),
                ")" => {
                    if !list.is_empty() {
                        out.push(r(self.src,
                            "implicit_anonymous_function_parameter_list",
                            std::mem::take(&mut list),
                        ));
                    }
                    out.push(self.t(c));
                }
                "," => list.push(self.t(c)),
                _ => {
                    let name = field(c, "name").unwrap_or(c);
                    list.push(r(self.src, "implicit_anonymous_function_parameter", vec![self.ident(name)]));
                }
            }
        }
        r(self.src, "implicit_anonymous_function_signature", out)
    }

    fn lambda_body(&self, n: Node) -> J {
        let inner = match n.kind() {
            "block" => vec![self.block(n)],
            "ref_expression" => {
                let parts = ch(n);
                vec![
                    self.t(parts[0]),
                    r(self.src, "variable_reference", vec![self.expr_at(parts[1], Lv::Expr)]),
                ]
            }
            _ => vec![self.expr_at(n, Lv::Expr)],
        };
        r(self.src, "anonymous_function_body", inner)
    }
}

fn leaf(n: Node) -> Node {
    if n.kind() == "modifier" && n.child_count() > 0 {
        ch(n)[0]
    } else {
        n
    }
}
