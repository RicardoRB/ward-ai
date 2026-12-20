//! Expressions. The grammars write `singleExpression` as one left-recursive rule whose operator
//! precedence is the order of its alternatives, which is not always the precedence of the
//! language (`a = b = c` is `(a = b) = c`, `a ?? b << c` is `(a ?? b) << c`). The tree-sitter tree
//! is flattened into operands and operators and parsed again by ANTLR's precedence climbing.

use crate::infrastructure::source::Src;
use super::builder::{B, Dialect, ch, field};
use super::node::{J, r};
use super::tagged_template::with_type_arguments;
use std::collections::VecDeque;
use tree_sitter::Node;

/// The alternative of each `Op` in the TypeScript grammar, in the order of its variants.
const TS_ALTERNATIVES: [u32; 39] = [
    3, // MemberIndex
    4, // OptionalChain
    5, // MemberDot
    7, // NonNull
    8, // Instantiation
    12, // Arguments
    13, // PostIncrement
    14, // PostDecrease
    15, // Delete
    16, // Void
    17, // Typeof
    18, // PreIncrement
    19, // PreDecrease
    20, // UnaryPlus
    21, // UnaryMinus
    22, // BitNot
    23, // Not
    24, // Await
    25, // Power
    26, // Multiplicative
    27, // Additive
    28, // Coalesce
    29, // BitShift
    30, // CastAs
    31, // Satisfies
    32, // Relational
    33, // Instanceof
    34, // In
    35, // Equality
    36, // BitAnd
    37, // BitXOr
    38, // BitOr
    39, // LogicalAnd
    40, // LogicalOr
    41, // Ternary
    42, // Assignment
    43, // AssignmentOperator
    44, // TemplateString
    99, // GenericTypes
];

/// The same in the JavaScript grammar.
const JS_ALTERNATIVES: [u32; 39] = [
    3, // MemberIndex
    4, // OptionalChain
    4, // MemberDot
    4, // NonNull
    4, // Instantiation
    8, // Arguments
    11, // PostIncrement
    12, // PostDecrease
    13, // Delete
    14, // Void
    15, // Typeof
    16, // PreIncrement
    17, // PreDecrease
    18, // UnaryPlus
    19, // UnaryMinus
    20, // BitNot
    21, // Not
    22, // Await
    23, // Power
    24, // Multiplicative
    25, // Additive
    26, // Coalesce
    27, // BitShift
    28, // CastAs
    28, // Satisfies
    28, // Relational
    29, // Instanceof
    30, // In
    31, // Equality
    32, // BitAnd
    33, // BitXOr
    34, // BitOr
    35, // LogicalAnd
    36, // LogicalOr
    37, // Ternary
    38, // Assignment
    39, // AssignmentOperator
    41, // TemplateString
    99, // GenericTypes
];

/// An alternative of `singleExpression` that has an operator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Op {
    MemberIndex,
    OptionalChain,
    MemberDot,
    NonNull,
    Instantiation,
    Arguments,
    PostIncrement,
    PostDecrease,
    Delete,
    Void,
    Typeof,
    PreIncrement,
    PreDecrease,
    UnaryPlus,
    UnaryMinus,
    BitNot,
    Not,
    Await,
    Power,
    Multiplicative,
    Additive,
    Coalesce,
    BitShift,
    CastAs,
    Satisfies,
    Relational,
    Instanceof,
    In,
    Equality,
    BitAnd,
    BitXOr,
    BitOr,
    LogicalAnd,
    LogicalOr,
    Ternary,
    Assignment,
    AssignmentOperator,
    TemplateString,
    /// `<T>expression`: the type arguments read the whole rest as an expression sequence.
    GenericTypes,
}

impl Op {
    /// The 1-based position of the alternative in `singleExpression`: earlier binds tighter.
    fn alternative(self, dialect: Dialect) -> u32 {
        match dialect {
            Dialect::TypeScript => TS_ALTERNATIVES[self as usize],
            Dialect::JavaScript => JS_ALTERNATIVES[self as usize],
        }
    }

    fn prec(self, dialect: Dialect) -> u32 {
        100 - self.alternative(dialect)
    }

    const fn right_assoc(self) -> bool {
        matches!(self, Op::Power | Op::Assignment | Op::AssignmentOperator)
    }
}

/// One element of a flattened expression.
pub(super) enum Item {
    /// A complete `singleExpression` that no operator reaches into.
    Atom(J),
    /// A prefix operator with its tokens.
    Prefix(Op, Vec<J>),
    /// A postfix operator with the nodes after the operand.
    Post(Op, Vec<J>),
    /// A binary operator with the nodes between the operands.
    Bin(Op, Vec<J>),
    /// `new C(args)` whose constructor is not a plain name: the constructor reads as far as it can
    /// while the last arguments of the chain stay for `new`.
    New(Vec<J>, Vec<Item>),
    /// `new C` without arguments: the constructor reads the whole rest.
    NewBare(Vec<J>, Vec<Item>),
}

fn single(src: &Src, children: Vec<J>) -> J {
    r(src, "singleExpression", children)
}

// Expressions, sequences and precedence climbing.
impl B<'_, '_> {
    /// A full `singleExpression`.
    pub(super) fn expr(&self, n: Node) -> J {
        let mut items = VecDeque::new();
        self.flat(n, &mut items);
        self.climb(&mut items, 0)
    }

    /// `expressionSequence`.
    pub(super) fn seq(&self, n: Node) -> J {
        let mut parts = Vec::new();
        self.seq_parts(n, &mut parts);
        r(self.src, "expressionSequence", parts)
    }

    fn seq_parts(&self, n: Node, out: &mut Vec<J>) {
        if n.kind() == "sequence_expression" {
            for c in ch(n) {
                if c.kind() == "," {
                    out.push(self.lit(c));
                } else {
                    self.seq_parts(c, out);
                }
            }
        } else {
            out.push(self.expr(n));
        }
    }

    /// Parses a flattened expression whole.
    pub(super) fn climb_all(&self, items: &mut VecDeque<Item>) -> J {
        self.climb(items, 0)
    }

    fn climb(&self, items: &mut VecDeque<Item>, min: u32) -> J {
        let d = self.dialect;
        let mut left = match items.pop_front() {
            Some(Item::Atom(j)) => j,
            Some(Item::Prefix(op, mut tokens)) => {
                if op == Op::GenericTypes {
                    let rest = self.climb(items, 0);
                    tokens.push(r(self.src, "expressionSequence", vec![rest]));
                    single(self.src, tokens)
                } else {
                    tokens.push(self.climb(items, op.prec(d)));
                    single(self.src, tokens)
                }
            }
            Some(Item::New(head, inner)) => self.new_chain(head, inner, items),
            Some(Item::NewBare(mut head, inner)) => {
                let mut all: VecDeque<Item> = inner.into_iter().collect();
                all.extend(items.drain(..));
                head.push(self.climb(&mut all, 0));
                single(self.src, head)
            }
            _ => return r(self.src, "singleExpression", Vec::new()),
        };
        loop {
            let (op, binary) = match items.front() {
                Some(Item::Post(op, _)) => (*op, false),
                Some(Item::Bin(op, _)) => (*op, true),
                _ => break,
            };
            if op.prec(d) < min {
                break;
            }
            let mut children = vec![left];
            match items.pop_front() {
                Some(Item::Post(_, tokens)) => children.extend(tokens),
                Some(Item::Bin(_, tokens)) => {
                    children.extend(tokens);
                    let next = if op.right_assoc() {
                        op.prec(d)
                    } else {
                        op.prec(d) + 1
                    };
                    children.push(self.climb(items, next));
                }
                _ => {}
            }
            let _ = binary;
            left = single(self.src, children);
        }
        left
    }

    /// `new C ... (args)`: the constructor takes every item up to the last arguments of the rest.
    fn new_chain(&self, mut head: Vec<J>, inner: Vec<Item>, items: &mut VecDeque<Item>) -> J {
        let mut all: VecDeque<Item> = inner.into_iter().collect();
        all.extend(items.drain(..));
        let last = all
            .iter()
            .rposition(|item| matches!(item, Item::Post(Op::Arguments, _)))
            .unwrap_or(all.len());
        let mut tail = all.split_off(last);
        let args = match tail.pop_front() {
            Some(Item::Post(_, tokens)) => tokens,
            _ => Vec::new(),
        };
        // Type arguments right before the arguments belong to `new`.
        let type_args = match all.pop_back() {
            Some(Item::Post(Op::Instantiation, tokens)) if all.front().is_some() => tokens,
            Some(other) => {
                all.push_back(other);
                Vec::new()
            }
            None => Vec::new(),
        };
        head.push(self.climb(&mut all, 0));
        head.extend(type_args);
        head.extend(args);
        *items = tail;
        single(self.src, head)
    }

    pub(super) fn flat(&self, n: Node, out: &mut VecDeque<Item>) {
        match n.kind() {
            "parenthesized_expression" => out.push_back(Item::Atom(self.paren(n))),
            "binary_expression" => self.flat_binary(n, out),
            "assignment_expression" | "augmented_assignment_expression" => {
                self.flat_assignment(n, out);
            }
            "ternary_expression" => self.flat_ternary(n, out),
            "unary_expression" => self.flat_unary(n, out),
            "update_expression" => self.flat_update(n, out),
            "await_expression" => self.flat_await(n, out),
            "member_expression" => self.flat_member(n, out),
            "subscript_expression" => self.flat_subscript(n, out),
            "call_expression" => self.flat_call(n, out),
            "non_null_expression" => self.flat_non_null(n, out),
            "instantiation_expression" => self.flat_instantiation(n, out),
            "as_expression" => self.flat_as(n, out),
            "satisfies_expression" => self.flat_satisfies(n, out),
            "type_assertion" => self.flat_type_assertion(n, out),
            "new_expression" => self.flat_new(n, out),
            _ => out.push_back(Item::Atom(self.atom(n))),
        }
    }

    /// The `eos` that ends a statement nested in an expression: it takes a `;` right after it.
    fn expression_eos(&self, n: Node) -> J {
        let i = self.leaves.partition_point(|&(s, _)| s < n.end_byte());
        match self.leaves.get(i) {
            Some(&(s, e)) if &self.src.text[s..e] == ";" => {
                self.consumed.borrow_mut().insert(s);
                r(self.src, "eos", vec![self.tk("';'", s, e)])
            }
            _ => self.eos_at(n.end_byte()),
        }
    }
}

// Operand forms.
impl B<'_, '_> {
    fn flat_ternary(&self, n: Node, out: &mut VecDeque<Item>) {
        self.flat_operand(field(n, "condition"), out);
        let mut tokens = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "?" | ":" => tokens.push(self.lit(c)),
                _ if field(n, "consequence") == Some(c) => tokens.push(self.expr(c)),
                _ => {}
            }
        }
        out.push_back(Item::Bin(Op::Ternary, tokens));
        self.flat_operand(field(n, "alternative"), out);
    }

    fn flat_unary(&self, n: Node, out: &mut VecDeque<Item>) {
        let operator = field(n, "operator");
        let op = match operator.map(|o| self.src.text(o)) {
            Some("!") => Op::Not,
            Some("~") => Op::BitNot,
            Some("-") => Op::UnaryMinus,
            Some("+") => Op::UnaryPlus,
            Some("typeof") => Op::Typeof,
            Some("void") => Op::Void,
            _ => Op::Delete,
        };
        let tokens = operator.map(|o| vec![self.lit(o)]).unwrap_or_default();
        out.push_back(Item::Prefix(op, tokens));
        self.flat_operand(field(n, "argument"), out);
    }

    fn flat_await(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        out.push_back(Item::Prefix(Op::Await, vec![self.lit(parts[0])]));
        if let Some(arg) = parts.get(1) {
            self.flat(*arg, out);
        }
    }

    fn flat_non_null(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        self.flat(parts[0], out);
        out.push_back(Item::Post(Op::NonNull, vec![self.lit(parts[1])]));
    }

    fn flat_instantiation(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        self.flat(parts[0], out);
        if let Some(args) = field(n, "type_arguments").or_else(|| parts.get(1).copied()) {
            self.push_type_arguments(args, out);
        }
    }

    fn flat_as(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        self.flat(parts[0], out);
        let target = parts[2];
        let inner = if target.kind() == "const" {
            self.lit(target)
        } else {
            self.type_(target)
        };
        out.push_back(Item::Post(
            Op::CastAs,
            vec![self.lit(parts[1]), r(self.src, "asExpression", vec![inner])],
        ));
    }

    fn flat_satisfies(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        self.flat(parts[0], out);
        out.push_back(Item::Post(
            Op::Satisfies,
            vec![r(self.src,
                "satisfiesClause",
                vec![self.lit(parts[1]), self.type_(parts[2])],
            )],
        ));
    }

    fn flat_type_assertion(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        out.push_back(Item::Prefix(
            Op::GenericTypes,
            vec![self.type_arguments(parts[0])],
        ));
        self.flat(parts[1], out);
    }

    /// `<T>` after an expression: the `typeGeneric` of a `.name` before it, else an instantiation.
    fn push_type_arguments(&self, targs: Node, out: &mut VecDeque<Item>) {
        if let Some(Item::Post(Op::MemberDot, tokens)) = out.back_mut() {
            tokens.push(self.type_generic(targs));
        } else {
            out.push_back(Item::Post(
                Op::Instantiation,
                vec![self.type_arguments(targs)],
            ));
        }
    }

    fn flat_operand(&self, n: Option<Node>, out: &mut VecDeque<Item>) {
        if let Some(n) = n {
            self.flat(n, out);
        }
    }
}

// Binary operators, assignment and member access.
impl B<'_, '_> {
    fn flat_binary(&self, n: Node, out: &mut VecDeque<Item>) {
        let operator = field(n, "operator");
        self.flat_operand(field(n, "left"), out);
        if let Some(o) = operator {
            let op = match self.src.text(o) {
                "**" => Op::Power,
                "*" | "/" | "%" => Op::Multiplicative,
                "+" | "-" => Op::Additive,
                "??" => Op::Coalesce,
                "<<" | ">>" | ">>>" => Op::BitShift,
                "<" | ">" | "<=" | ">=" => Op::Relational,
                "instanceof" => Op::Instanceof,
                "in" => Op::In,
                "==" | "!=" | "===" | "!==" => Op::Equality,
                "&" => Op::BitAnd,
                "^" => Op::BitXOr,
                "|" => Op::BitOr,
                "&&" => Op::LogicalAnd,
                _ => Op::LogicalOr,
            };
            out.push_back(Item::Bin(op, self.op_tokens(o)));
        }
        self.flat_operand(field(n, "right"), out);
    }

    fn flat_assignment(&self, n: Node, out: &mut VecDeque<Item>) {
        if let Some(left) = field(n, "left") {
            self.flat_target(left, out);
        }
        let operator = ch(n)
            .into_iter()
            .find(|c| !c.is_named() && c.kind().ends_with('='));
        if let Some(o) = operator {
            if self.src.text(o) == "=" {
                out.push_back(Item::Bin(Op::Assignment, vec![self.lit(o)]));
            } else {
                out.push_back(Item::Bin(
                    Op::AssignmentOperator,
                    vec![r(self.src, "assignmentOperator", vec![self.lit(o)])],
                ));
            }
        }
        self.flat_operand(field(n, "right"), out);
    }

    /// The left side of an assignment: a pattern reads as the literal it looks like.
    fn flat_target(&self, n: Node, out: &mut VecDeque<Item>) {
        match n.kind() {
            "array_pattern" => out.push_back(Item::Atom(single(self.src, vec![self.array_literal(n)]))),
            "object_pattern" => out.push_back(Item::Atom(single(self.src, vec![self.object_literal(n)]))),
            _ => self.flat(n, out),
        }
    }

    fn flat_update(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        let operator = field(n, "operator").unwrap_or(parts[0]);
        let increment = self.src.text(operator) == "++";
        if operator.start_byte() == n.start_byte() {
            let op = if increment {
                Op::PreIncrement
            } else {
                Op::PreDecrease
            };
            out.push_back(Item::Prefix(op, vec![self.lit(operator)]));
            self.flat_operand(field(n, "argument"), out);
        } else {
            self.flat_operand(field(n, "argument"), out);
            let op = if increment {
                Op::PostIncrement
            } else {
                Op::PostDecrease
            };
            out.push_back(Item::Post(op, vec![self.lit(operator)]));
        }
    }

    fn flat_member(&self, n: Node, out: &mut VecDeque<Item>) {
        let Some(object) = field(n, "object") else {
            return;
        };
        let property = field(n, "property");
        let optional = field(n, "optional_chain");
        // `a!.b` is one member access with the `!` in it.
        let mut bang = None;
        if object.kind() == "non_null_expression" && optional.is_none() {
            let parts = ch(object);
            self.flat(parts[0], out);
            bang = Some(parts[1]);
        } else {
            self.flat(object, out);
        }
        let Some(property) = property else {
            return;
        };
        if let Some(chain) = optional {
            // `a?.b`: the grammar's first member alternative, `singleExpression '?.' '#'?
            // identifierName`.
            let mut tokens = vec![self.tk("'?.'", chain.start_byte(), chain.end_byte())];
            tokens.extend(self.member_name(property));
            out.push_back(Item::Post(Op::OptionalChain, tokens));
            return;
        }
        let mut tokens = Vec::new();
        if let Some(b) = bang {
            tokens.push(self.lit(b));
        }
        if let Some(dot) = ch(n).into_iter().find(|c| c.kind() == ".") {
            tokens.push(self.lit(dot));
        }
        tokens.extend(self.member_name(property));
        out.push_back(Item::Post(Op::MemberDot, tokens));
    }

    /// `'#'? identifierName` of a member access.
    fn member_name(&self, property: Node) -> Vec<J> {
        if property.kind() == "private_property_identifier" {
            let s = property.start_byte();
            vec![
                self.tk("'#'", s, s + 1),
                self.identifier_name_at(s + 1, property.end_byte()),
            ]
        } else {
            vec![self.identifier_name(property)]
        }
    }

    /// `privateIdentifier`: `'#' identifierName`.
    pub(super) fn private_identifier(&self, n: Node) -> J {
        let s = n.start_byte();
        r(self.src,
            "privateIdentifier",
            vec![
                self.tk("'#'", s, s + 1),
                self.identifier_name_at(s + 1, n.end_byte()),
            ],
        )
    }

    fn flat_subscript(&self, n: Node, out: &mut VecDeque<Item>) {
        let Some(object) = field(n, "object") else {
            return;
        };
        self.flat(object, out);
        let optional = field(n, "optional_chain");
        let index = field(n, "index");
        let mut tokens = Vec::new();
        if let Some(chain) = optional {
            tokens.push(self.tk("'?.'", chain.start_byte(), chain.end_byte()));
        }
        for c in ch(n) {
            match c.kind() {
                "[" | "]" => tokens.push(self.lit(c)),
                _ if Some(c) == index => tokens.push(self.seq(c)),
                _ => {}
            }
        }
        out.push_back(Item::Post(Op::MemberIndex, tokens));
    }

    fn flat_call(&self, n: Node, out: &mut VecDeque<Item>) {
        let Some(function) = field(n, "function") else {
            return;
        };
        let arguments = field(n, "arguments");
        if function.kind() == "import" && self.dialect == Dialect::JavaScript {
            // `import(x)`: the ImportExpression of the JavaScript grammar.
            let mut children = vec![self.lit(function)];
            if let Some(args) = arguments {
                for c in ch(args) {
                    if c.kind() == "(" || c.kind() == ")" {
                        children.push(self.lit(c));
                    } else if c.is_named() {
                        children.push(self.expr(c));
                    }
                }
            }
            out.push_back(Item::Atom(single(self.src, children)));
            return;
        }
        if self.is_await_call(function, n, arguments) {
            return self.flat_await_call(function, arguments, out);
        }
        self.flat(function, out);
        if let Some(targs) = field(n, "type_arguments") {
            self.push_type_arguments(targs, out);
        }
        let Some(args) = arguments else {
            return;
        };
        if args.kind() == "template_string" {
            self.push_hidden_type_arguments(function, args, out);
            out.push_back(Item::Post(Op::TemplateString, vec![self.template(args)]));
            return;
        }
        let chain =
            field(n, "optional_chain").or_else(|| ch(n).into_iter().find(|c| c.kind() == "?."));
        let mut tokens = Vec::new();
        if let (Some(chain), Dialect::JavaScript) = (chain, self.dialect) {
            tokens.push(self.lit(chain));
            tokens.push(self.arguments(args, None));
        } else {
            tokens.push(self.arguments(args, chain));
        }
        out.push_back(Item::Post(Op::Arguments, tokens));
    }

    /// `await (x)`: tree-sitter reads the call of a function named `await`, the grammar reads
    /// the operand of an `await`.
    fn is_await_call(&self, function: Node, call: Node, arguments: Option<Node>) -> bool {
        function.kind() == "identifier"
            && self.src.text(function) == "await"
            && field(call, "type_arguments").is_none()
            && field(call, "optional_chain").is_none()
            && arguments.is_some_and(|a| a.kind() == "arguments")
    }
}

// Calls, arguments and atoms.
impl B<'_, '_> {
    /// The `await` and its parenthesized operand; the member and call suffixes that follow bind
    /// tighter than the `await`, as in `await (a ? b : c).first()`.
    fn flat_await_call(&self, function: Node, arguments: Option<Node>, out: &mut VecDeque<Item>) {
        out.push_back(Item::Prefix(Op::Await, vec![self.lit(function)]));
        let Some(args) = arguments else {
            return;
        };
        let mut children = Vec::new();
        let mut parts = Vec::new();
        for c in ch(args) {
            match c.kind() {
                "(" => children.push(self.lit(c)),
                ")" => {
                    children.push(r(self.src, "expressionSequence", std::mem::take(&mut parts)));
                    children.push(self.lit(c));
                }
                "," => parts.push(self.lit(c)),
                _ => parts.push(self.expr(c)),
            }
        }
        out.push_back(Item::Atom(single(self.src, children)));
    }

    /// The type arguments that the parse text hid between a tag and its template, as for a call.
    fn push_hidden_type_arguments(&self, function: Node, template: Node, out: &mut VecDeque<Item>) {
        let text = self.src.text;
        let gap = &text[function.end_byte()..template.start_byte()];
        let lead = gap.len() - gap.trim_start().len();
        let (head, tail) = (gap.trim_start(), gap.trim_end());
        if !head.starts_with('<') || !tail.ends_with('>') {
            return;
        }
        let lt = function.end_byte() + lead;
        let gt = function.end_byte() + tail.len() - 1;
        with_type_arguments(text, lt, gt, |node| self.push_type_arguments(node, out));
    }

    /// `arguments`: TypeScript keeps the `?.` of an optional call inside it.
    pub(super) fn arguments(&self, n: Node, chain: Option<Node>) -> J {
        let mut children = Vec::new();
        if let Some(c) = chain {
            children.push(self.lit(c));
        }
        let parts = ch(n);
        let mut list = Vec::new();
        let mut items = 0;
        for c in &parts {
            match c.kind() {
                "(" => children.push(self.lit(*c)),
                ")" => {
                    // A trailing comma stays outside `argumentList` in TypeScript.
                    let trailing = matches!(list.last(), Some(J::T(t)) if t.kind == "','");
                    let comma = if trailing { list.pop() } else { None };
                    if items > 0 {
                        if self.ts() {
                            children.push(r(self.src, "argumentList", std::mem::take(&mut list)));
                        } else {
                            children.extend(std::mem::take(&mut list));
                        }
                    }
                    children.extend(comma);
                    children.push(self.lit(*c));
                }
                "," => list.push(self.lit(*c)),
                _ => {
                    items += 1;
                    list.push(self.argument(*c));
                }
            }
        }
        r(self.src, "arguments", children)
    }

    fn argument(&self, n: Node) -> J {
        if n.kind() == "spread_element" {
            let parts = ch(n);
            let mut children = vec![self.lit(parts[0])];
            if let Some(e) = parts.get(1) {
                children.push(self.expr(*e));
            }
            r(self.src, "argument", children)
        } else {
            r(self.src, "argument", vec![self.expr(n)])
        }
    }

    fn flat_new(&self, n: Node, out: &mut VecDeque<Item>) {
        let parts = ch(n);
        let new = self.lit(parts[0]);
        let constructor = field(n, "constructor");
        let targs = field(n, "type_arguments");
        let args = field(n, "arguments");
        let Some(constructor) = constructor else {
            out.push_back(Item::Atom(single(self.src, vec![new])));
            return;
        };
        let plain = matches!(constructor.kind(), "identifier");
        if let (true, Some(args)) = (plain, args) {
            let mut children = vec![new, self.identifier(constructor)];
            if let Some(t) = targs {
                children.push(self.type_arguments(t));
            }
            children.push(self.arguments(args, None));
            out.push_back(Item::Atom(single(self.src, children)));
            return;
        }
        let mut inner = VecDeque::new();
        self.flat(constructor, &mut inner);
        if let Some(t) = targs {
            inner.push_back(Item::Post(Op::Instantiation, vec![self.type_arguments(t)]));
        }
        match args {
            Some(a) => {
                inner.push_back(Item::Post(Op::Arguments, vec![self.arguments(a, None)]));
                out.push_back(Item::New(vec![new], inner.into_iter().collect()));
            }
            None => out.push_back(Item::NewBare(vec![new], inner.into_iter().collect())),
        }
    }

    /// `'(' expressionSequence ')'` as a `singleExpression`.
    fn paren(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "(" | ")" => children.push(self.lit(c)),
                _ if c.is_named() => children.push(self.seq(c)),
                _ => {}
            }
        }
        single(self.src, children)
    }

    /// A primary expression as a `singleExpression`.
    pub(super) fn atom(&self, n: Node) -> J {
        single(self.src, self.primary(n))
    }

    fn primary(&self, n: Node) -> Vec<J> {
        match n.kind() {
            "this" => vec![self.tk("'this'", n.start_byte(), n.end_byte())],
            "number" => vec![self.literal(n)],
            "string" | "regex" | "template_string" => vec![self.literal(n)],
            "array" | "array_pattern" => vec![self.array_literal(n)],
            "object" | "object_pattern" => vec![self.object_literal(n)],
            "arrow_function" | "function_expression" | "function" | "generator_function" => {
                vec![self.anonymous_function(n)]
            }
            "class" => self.class_expression(n),
            "meta_property" => vec![self.meta_property(n)],
            "jsx_element" | "jsx_self_closing_element" | "jsx_fragment" => vec![self.jsx(n)],
            "yield_expression" => vec![self.yield_statement(n)],
            "private_property_identifier" => vec![self.private_identifier(n)],
            "sequence_expression" => vec![self.lit(n)],
            _ if !self.ts() => vec![self.js_name(n)],
            _ => vec![self.identifier_name(n)],
        }
    }

    /// A name as a JavaScript expression: `identifier`, a `literal` for `null`, `true` and
    /// `false`, or the `super` token.
    fn js_name(&self, n: Node) -> J {
        let (s, e) = (n.start_byte(), n.end_byte());
        match self.src.text(n) {
            "null" | "true" | "false" => r(self.src, "literal", vec![self.word(s, e)]),
            "super" => self.lit(n),
            _ => r(self.src, "identifier", vec![self.word(s, e)]),
        }
    }

    /// `import.meta` (and `new.target` in JavaScript).
    fn meta_property(&self, n: Node) -> J {
        let parts = ch(n);
        if self.src.text(parts[0]) == "new" {
            return r(self.src,
                "singleExpression",
                vec![
                    self.lit(parts[0]),
                    self.lit(parts[1]),
                    self.identifier(parts[2]),
                ],
            );
        }
        r(self.src,
            "importMetaExpression",
            vec![
                self.lit(parts[0]),
                self.lit(parts[1]),
                self.identifier_name(parts[2]),
            ],
        )
    }
}

// Literals, templates and yield.
impl B<'_, '_> {
    /// `literal`.
    pub(super) fn literal(&self, n: Node) -> J {
        let inner = match n.kind() {
            "number" => {
                let tok = self.t(n);
                let big = matches!(&tok, J::T(t) if t.kind.starts_with("Big"));
                r(self.src,
                    if big {
                        "bigintLiteral"
                    } else {
                        "numericLiteral"
                    },
                    vec![tok],
                )
            }
            "template_string" => self.template(n),
            _ => self.t(n),
        };
        r(self.src, "literal", vec![inner])
    }

    /// `numericLiteral`.
    pub(super) fn numeric(&self, n: Node) -> J {
        r(self.src, "numericLiteral", vec![self.t(n)])
    }

    /// `templateStringLiteral`: every character outside a substitution is a token of its own.
    pub(super) fn template(&self, n: Node) -> J {
        let mut children = Vec::new();
        let parts = ch(n);
        let mut pos = n.start_byte();
        for c in &parts {
            if c.kind() == "template_substitution" {
                self.template_text(pos, c.start_byte(), &mut children);
                let sub = ch(*c);
                let mut atom = vec![self.tk(
                    "TemplateStringStartExpression",
                    c.start_byte(),
                    c.start_byte() + 2,
                )];
                if let Some(e) = sub.iter().find(|x| x.is_named()) {
                    atom.push(self.expr(*e));
                }
                atom.push(self.tk("TemplateCloseBrace", c.end_byte() - 1, c.end_byte()));
                children.push(r(self.src, "templateStringAtom", atom));
                pos = c.end_byte();
            }
        }
        self.template_text(pos, n.end_byte(), &mut children);
        r(self.src, "templateStringLiteral", children)
    }

    /// The characters of template text between `s` and `e`, with the backticks at either end.
    fn template_text(&self, s: usize, e: usize, out: &mut Vec<J>) {
        let text = &self.src.text[s..e];
        let mut chars = text.char_indices();
        while let Some((i, c)) = chars.next() {
            let at = s + i;
            if c == '`' {
                out.push(self.tk("BackTick", at, at + 1));
            } else if c == '\\' {
                let next = chars.next().map_or(at + 1, |(j, d)| s + j + d.len_utf8());
                out.push(r(self.src,
                    "templateStringAtom",
                    vec![self.tk("TemplateStringEscapeAtom", at, next)],
                ));
            } else {
                out.push(r(self.src,
                    "templateStringAtom",
                    vec![self.tk("TemplateStringAtom", at, at + c.len_utf8())],
                ));
            }
        }
    }

    /// `arrayLiteral`: `'[' elementList ']'`.
    pub(super) fn array_literal(&self, n: Node) -> J {
        let parts = ch(n);
        let inner = &parts[1..parts.len().saturating_sub(1)];
        let mut list = Vec::new();
        let mut i = 0;
        while i < inner.len() {
            let c = inner[i];
            if c.kind() == "," {
                list.push(self.lit(c));
            } else {
                let mut element = self.array_element(c);
                // TypeScript's `arrayElement` takes a comma after it when another comma or the
                // end of the list follows.
                let takes = self.ts()
                    && inner.get(i + 1).is_some_and(|x| x.kind() == ",")
                    && inner.get(i + 2).is_none_or(|x| x.kind() == ",");
                if takes {
                    if let J::R(_, children) = &mut element {
                        children.push(self.lit(inner[i + 1]));
                    }
                    i += 1;
                }
                list.push(element);
            }
            i += 1;
        }
        let mut children = vec![self.lit(parts[0])];
        if list.is_empty() {
            children.push(self.empty("elementList", parts[parts.len() - 1].start_byte()));
        } else {
            children.push(r(self.src, "elementList", list));
        }
        if parts.len() > 1 {
            children.push(self.lit(parts[parts.len() - 1]));
        }
        r(self.src, "arrayLiteral", children)
    }

    fn array_element(&self, n: Node) -> J {
        match n.kind() {
            "spread_element" | "rest_pattern" => {
                let parts = ch(n);
                let mut children = vec![self.lit(parts[0])];
                if let Some(e) = parts.get(1) {
                    children.push(self.pattern_expr(*e));
                }
                r(self.src, "arrayElement", children)
            }
            _ => r(self.src, "arrayElement", vec![self.pattern_expr(n)]),
        }
    }

    /// An expression or a binding pattern, read as an expression.
    pub(super) fn pattern_expr(&self, n: Node) -> J {
        match n.kind() {
            "assignment_pattern" => {
                let mut items = VecDeque::new();
                if let Some(l) = field(n, "left") {
                    self.flat_target(l, &mut items);
                }
                if let Some(eq) = ch(n).into_iter().find(|c| c.kind() == "=") {
                    let op = Op::Assignment;
                    items.push_back(Item::Bin(op, vec![self.lit(eq)]));
                }
                if let Some(rt) = field(n, "right") {
                    self.flat(rt, &mut items);
                }
                self.climb(&mut items, 0)
            }
            _ => self.expr(n),
        }
    }

    /// `objectLiteral`.
    pub(super) fn object_literal(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "{" | "}" | "," => children.push(self.lit(c)),
                _ => children.push(self.property_assignment(c)),
            }
        }
        r(self.src, "objectLiteral", children)
    }

    /// `yieldStatement` inside an expression.
    fn yield_statement(&self, n: Node) -> J {
        let parts = ch(n);
        let (mut children, i) = self.yield_keyword(&parts);
        if let Some(e) = parts.get(i).filter(|c| c.is_named()) {
            children.push(self.seq(*e));
        }
        children.push(self.expression_eos(n));
        r(self.src, "yieldStatement", children)
    }

    /// The `yield` or `yield*` of a `yield_expression`, and the index of its operand.
    pub(super) fn yield_keyword(&self, parts: &[Node]) -> (Vec<J>, usize) {
        if !parts.get(1).is_some_and(|c| c.kind() == "*") {
            return (vec![self.lit(parts[0])], 1);
        }
        let adjacent = parts[0].end_byte() == parts[1].start_byte();
        let keyword = if self.ts() && !adjacent {
            vec![self.lit(parts[0]), self.lit(parts[1])]
        } else {
            let kind = if self.ts() { "'yield*'" } else { "YieldStar" };
            vec![self.tk(kind, parts[0].start_byte(), parts[1].end_byte())]
        };
        (keyword, 2)
    }
}
