//! tree-sitter lets `?.` take a whole binary expression as its receiver: `x || s?.M == Y` comes
//! as `((x || s)?.M) == Y`. The grammar's `?.` is a primary suffix, so the access belongs to
//! the last operand and the operators are regrouped by precedence.

use super::builder::{B, field};
use super::expressions::Lv;
use super::node::J;
use super::primary::{Op, is_chain, unroll};
use super::splice::swallowing;
use tree_sitter::Node;

/// An operand and the accesses that follow it, innermost first.
struct Operand<'t> {
    node: Node<'t>,
    suffix: Vec<Op<'t>>,
    /// The `is` test whose constant lost its tail to the following operators.
    split: Option<Node<'t>>,
}

enum Item<'t> {
    Operand(Operand<'t>),
    Operator(Node<'t>),
}

impl B<'_, '_> {
    /// `n` regrouped, when an access in it took a binary receiver.
    pub(super) fn regroup(&self, n: Node) -> Option<(J, Lv)> {
        if !self.broken(n) {
            return None;
        }
        let mut items = Vec::new();
        flatten(n, &mut items);
        let mut items = items.into_iter().peekable();
        Some(self.climb(&mut items, 0))
    }

    /// Whether an access chain in the operands of `n` has a binary receiver.
    fn broken(&self, n: Node) -> bool {
        if swallowing(n).is_some() {
            return true;
        }
        if n.kind() == "binary_expression" {
            return self.broken_binary(n);
        }
        if !is_chain(n.kind()) {
            return false;
        }
        let mut ops = Vec::new();
        let base = unroll(n, &mut ops);
        base.kind() == "binary_expression"
    }

    fn broken_binary(&self, n: Node) -> bool {
        if self.unbroken.borrow().contains(&n.id()) {
            return false;
        }
        let broken = [field(n, "left"), field(n, "right")]
            .into_iter()
            .flatten()
            .any(|operand| self.broken(operand));
        if !broken {
            self.unbroken.borrow_mut().insert(n.id());
        }
        broken
    }

    /// A chain whose receiver tree-sitter took as a unary expression: `await a?.b` comes as
    /// `(await a)?.b`. The grammar applies the unary operators to the whole chain.
    pub(super) fn unary_receiver(&self, n: Node) -> Option<(J, Lv)> {
        if !is_chain(n.kind()) {
            return None;
        }
        let mut ops = Vec::new();
        let base = unroll(n, &mut ops);
        let mut operand = unary_operand(base)?;
        while let Some(inner) = unary_operand(operand) {
            operand = inner;
        }
        ops.reverse();
        let chain = (self.chain_with(operand, ops), Lv::Primary);
        self.spliced.borrow_mut().insert(operand.id(), chain);
        Some(self.expr_raw(base))
    }

    fn climb<'t>(
        &self,
        items: &mut std::iter::Peekable<std::vec::IntoIter<Item<'t>>>,
        min: u8,
    ) -> (J, Lv) {
        let mut left = match items.next() {
            Some(Item::Operand(operand)) => self.operand(operand),
            _ => return (J::R("primary_expression", Vec::new()), Lv::Primary),
        };
        while let Some(Item::Operator(op)) = items.peek() {
            let op = *op;
            let level = precedence(op.kind());
            if level < min {
                break;
            }
            items.next();
            let next = if op.kind() == "??" { level } else { level + 1 };
            let right = self.climb(items, next);
            left = self.binary_of(left, op, right);
        }
        left
    }

    fn operand(&self, operand: Operand) -> (J, Lv) {
        if let Some(test) = operand.split {
            if let Some(constant) = swallowing(test) {
                self.split.borrow_mut().insert(constant.id());
            }
            return self.expr_raw_plain(test);
        }
        if operand.suffix.is_empty() {
            self.expr_raw(operand.node)
        } else {
            (self.chain_with(operand.node, operand.suffix), Lv::Primary)
        }
    }
}

/// The operand of an `await`, prefix or cast expression.
fn unary_operand(n: Node) -> Option<Node> {
    match n.kind() {
        "await_expression" | "prefix_unary_expression" => n.child(1),
        "cast_expression" => field(n, "value"),
        _ => None,
    }
}

const MULTIPLICATIVE: u8 = 10;
const ADDITIVE: u8 = 9;
const SHIFT: u8 = 8;
const RELATIONAL: u8 = 7;
const EQUALITY: u8 = 6;
const BITWISE_AND: u8 = 5;
const BITWISE_XOR: u8 = 4;
const BITWISE_OR: u8 = 3;
const LOGICAL_AND: u8 = 2;
const LOGICAL_OR: u8 = 1;

/// The binding strength of a binary operator; `??` is the weakest.
fn precedence(op: &str) -> u8 {
    match op {
        "*" | "/" | "%" => MULTIPLICATIVE,
        "+" | "-" => ADDITIVE,
        "<<" | ">>" | ">>>" => SHIFT,
        "<" | ">" | "<=" | ">=" => RELATIONAL,
        "==" | "!=" => EQUALITY,
        "&" => BITWISE_AND,
        "^" => BITWISE_XOR,
        "|" => BITWISE_OR,
        "&&" => LOGICAL_AND,
        "||" => LOGICAL_OR,
        _ => 0,
    }
}

fn flatten<'t>(n: Node<'t>, items: &mut Vec<Item<'t>>) {
    if n.kind() == "binary_expression"
        && let (Some(left), Some(op), Some(right)) =
        (field(n, "left"), field(n, "operator"), field(n, "right"))
    {
        flatten(left, items);
        items.push(Item::Operator(op));
        flatten(right, items);
        return;
    }
    if let Some(constant) = swallowing(n) {
        let start = items.len();
        flatten(constant, items);
        if let Some(Item::Operand(first)) = items.get_mut(start) {
            first.split = Some(n);
        }
        return;
    }
    let mut ops = Vec::new();
    let base = if is_chain(n.kind()) { unroll(n, &mut ops) } else { n };
    if base.kind() != "binary_expression" {
        items.push(Item::Operand(Operand {
            node: n,
            suffix: Vec::new(),
            split: None,
        }));
        return;
    }
    flatten(base, items);
    ops.reverse();
    if let Some(Item::Operand(last)) = items.last_mut() {
        if last.suffix.is_empty() && is_chain(last.node.kind()) {
            let node = unroll(last.node, &mut last.suffix);
            last.suffix.reverse();
            last.node = node;
        }
        last.suffix.extend(ops);
    }
}

#[cfg(test)]
mod tests {
    use super::super::CSharpFrontend;
    use super::precedence;
    use ward_analysis_api::domain::ir::SyntaxNode;

    #[test]
    fn a_binary_operator_binds_tighter_the_higher_its_precedence_and_unknown_ones_bind_last() {
        let levels = ["*", "/", "%", "+", "-", "<<", ">>>", "<=", "!=", "&", "^", "|", "&&", "||", "??"].map(precedence);
        assert_eq!(levels, [10, 10, 10, 9, 9, 8, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
    }

    /// The `+ a` steps of a long chain.
    const STEPS: usize = 3_000;

    /// A stack that holds the recursion down such a chain.
    const STACK: usize = 256 << 20;

    fn source_of_nodes<'t>(node: &SyntaxNode, text: &'t str, sources: &mut Vec<&'t str>) {
        sources.extend(node.span.byte_range(text).map(|range| &text[range]));
        node.children.iter().for_each(|child| source_of_nodes(child, text, sources));
    }

    /// Whether the value `value` is grouped with `s?.M` and what follows it as one operand of
    /// `||`, and not with `q || s` as the receiver of the access.
    fn assert_the_access_belongs_to_the_last_operand(value: &str, operand: &str) {
        let text = format!("class A {{ void N() {{ var v = {value}; }} }}");
        let tree = CSharpFrontend::shape_text(&text).expect("shapes");
        let mut sources = Vec::new();
        source_of_nodes(&tree, &text, &mut sources);
        assert!(sources.contains(&operand), "the right operand of || is one node");
        assert!(!sources.contains(&"q || s"), "q || s is no receiver");
    }

    fn on_a_large_stack(check: fn()) {
        std::thread::Builder::new().stack_size(STACK).spawn(check).expect("thread").join().expect("check");
    }

    #[test]
    fn a_binary_receiver_at_the_far_end_of_a_long_chain_is_regrouped() {
        on_a_large_stack(|| {
            let operand = format!("s?.M{}", " + a".repeat(STEPS));
            assert_the_access_belongs_to_the_last_operand(&format!("q || {operand}"), &operand);
        });
    }

    #[test]
    fn a_binary_receiver_after_a_long_chain_is_regrouped() {
        on_a_large_stack(|| {
            let value = format!("a{} || q || s?.M == 1", " + a".repeat(STEPS));
            assert_the_access_belongs_to_the_last_operand(&value, "s?.M == 1");
        });
    }
}
