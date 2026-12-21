//! The shape of the control-flow graph of short-circuit operators, the conditional operator and
//! loops, shared by the languages that lower a body statement by statement. A language supplies
//! the leaves (how one expression becomes a node) and its syntax tree; the blocks and edges are
//! built here, once.

use ward_analysis_api::domain::ir::{ControlFlowBuilder, FlowEdgeKind, SyntaxNode};

/// A short-circuit operator: `&&` skips its right side when the left is false, `||` when it is true.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortCircuit {
    And,
    Or,
}

impl ShortCircuit {
    /// The operator written as `operator`; anything but `&&` is taken as `||`.
    #[must_use]
    pub fn of(operator: &str) -> Self {
        if operator == "&&" {
            Self::And
        } else {
            Self::Or
        }
    }
}

/// A lowering that builds the operands of branching expressions into one graph.
pub trait BranchLowering {
    /// The graph under construction.
    fn flow(&mut self) -> &mut ControlFlowBuilder;

    /// Lowers an expression that produces a value, splitting it at its own operators.
    fn emit_value(&mut self, expression: &SyntaxNode);

    /// Lowers an expression that is a condition, branching to `if_true` or `if_false`.
    fn condition(&mut self, expression: &SyntaxNode, if_true: usize, if_false: usize);

    /// Called at the start of an arm of a conditional operator, once the block of that arm is the
    /// current one: `taken` says whether `condition` holds in it.
    fn enter_arm(&mut self, _condition: &SyntaxNode, _taken: bool) {}
}

/// Lowers `left op right` as a value: the right side runs in its own block only when `op` does not
/// settle the result, and both paths meet in a join block.
pub fn logical_value<L: BranchLowering>(
    lowering: &mut L,
    left: &SyntaxNode,
    operator: ShortCircuit,
    right: &SyntaxNode,
) {
    let rhs = lowering.flow().new_block();
    let join = lowering.flow().new_block();
    lowering.emit_value(left);
    match operator {
        ShortCircuit::And => lowering.flow().branch(rhs, join),
        ShortCircuit::Or => lowering.flow().branch(join, rhs),
    }
    lowering.flow().move_to(rhs);
    lowering.emit_value(right);
    join_at(lowering.flow(), join);
}

/// Lowers `test ? then : otherwise` as a value, each arm in its own block.
pub fn ternary_value<L: BranchLowering>(
    lowering: &mut L,
    test: &SyntaxNode,
    then: &SyntaxNode,
    otherwise: &SyntaxNode,
) {
    let then_block = lowering.flow().new_block();
    let else_block = lowering.flow().new_block();
    let join = lowering.flow().new_block();
    lowering.condition(test, then_block, else_block);
    lowering.flow().move_to(then_block);
    lowering.enter_arm(test, true);
    lowering.emit_value(then);
    join_at(lowering.flow(), join);
    lowering.flow().move_to(else_block);
    lowering.enter_arm(test, false);
    lowering.emit_value(otherwise);
    join_at(lowering.flow(), join);
}

/// Lowers `left op right` as a condition: the right side is evaluated in its own block, and
/// `left` leaves for the outcome that `op` settles.
pub fn logical_condition<L: BranchLowering>(
    lowering: &mut L,
    left: &SyntaxNode,
    operator: ShortCircuit,
    right: &SyntaxNode,
    targets: (usize, usize),
) {
    let (if_true, if_false) = targets;
    let rhs = lowering.flow().new_block();
    match operator {
        ShortCircuit::And => lowering.condition(left, rhs, if_false),
        ShortCircuit::Or => lowering.condition(left, if_true, rhs),
    }
    lowering.flow().move_to(rhs);
    lowering.condition(right, if_true, if_false);
}

/// Ends the current block into `join` and continues there.
fn join_at(flow: &mut ControlFlowBuilder, join: usize) {
    flow.edge(flow.current(), join, FlowEdgeKind::Normal);
    flow.move_to(join);
}

/// A lowering that builds the body of a loop into one graph.
pub trait LoopLowering {
    /// What a failed lowering reports.
    type Failure;

    /// The graph under construction.
    fn flow(&mut self) -> &mut ControlFlowBuilder;

    /// Lowers the statement that is the body of the loop.
    ///
    /// # Errors
    /// When the body cannot be lowered.
    fn lower_body(&mut self, body: &SyntaxNode) -> Result<(), Self::Failure>;

    /// Lowers the update clause of a classic `for` loop.
    fn lower_update(&mut self, update: &SyntaxNode);
}

/// The blocks a loop is built from: where its body starts, where `break` leaves to and where
/// `continue` goes.
#[derive(Clone, Copy, Debug)]
pub struct LoopBlocks {
    pub body: usize,
    pub after: usize,
    pub continue_to: usize,
}

/// Lowers the body of a loop between `blocks.body` and `blocks.continue_to`, then continues in
/// `blocks.after`; the loop's label, when it has one, names `break` and `continue` targets.
///
/// # Errors
/// When the body cannot be lowered.
pub fn loop_body<L: LoopLowering>(
    lowering: &mut L,
    label: Option<&str>,
    body: &SyntaxNode,
    blocks: LoopBlocks,
) -> Result<(), L::Failure> {
    lowering
        .flow()
        .jumps()
        .push_loop(label, blocks.after, blocks.continue_to);
    lowering.flow().move_to(blocks.body);
    let lowered = lowering.lower_body(body);
    lowering.flow().jumps().pop_frame();
    lowered?;
    let flow = lowering.flow();
    flow.edge(flow.current(), blocks.continue_to, FlowEdgeKind::Normal);
    flow.move_to(blocks.after);
    Ok(())
}

/// Lowers the body of a classic `for` loop whose update clause runs in `blocks.continue_to` and
/// returns to `header`, then continues in `blocks.after`.
///
/// # Errors
/// When the body cannot be lowered.
pub fn stepped_loop<L: LoopLowering>(
    lowering: &mut L,
    label: Option<&str>,
    body: &SyntaxNode,
    blocks: LoopBlocks,
    header_and_update: (usize, Option<&SyntaxNode>),
) -> Result<(), L::Failure> {
    let (header, update) = header_and_update;
    loop_body(lowering, label, body, blocks)?;
    lowering.flow().move_to(blocks.continue_to);
    if let Some(update) = update {
        lowering.lower_update(update);
    }
    lowering
        .flow()
        .edge(blocks.continue_to, header, FlowEdgeKind::Normal);
    lowering.flow().move_to(blocks.after);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn node(name: &'static str) -> SyntaxNode {
        let span = Span::new(1, 1, 1, 2, 0, 1).expect("a valid span");
        SyntaxNode::leaf(name, span)
    }

    /// Records what the shared functions ask of a language, with the block each call happens in.
    struct Fake {
        flow: ControlFlowBuilder,
        log: Vec<String>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                flow: ControlFlowBuilder::new(),
                log: Vec::new(),
            }
        }
    }

    impl Fake {
        fn add_blocks(&mut self, count: usize) {
            for _ in 0..count {
                self.flow.new_block();
            }
        }
    }

    impl BranchLowering for Fake {
        fn flow(&mut self) -> &mut ControlFlowBuilder {
            &mut self.flow
        }

        fn emit_value(&mut self, expression: &SyntaxNode) {
            self.log
                .push(format!("emit {}@{}", expression.kind, self.flow.current()));
        }

        fn condition(&mut self, expression: &SyntaxNode, if_true: usize, if_false: usize) {
            self.log.push(format!(
                "condition {} to {if_true},{if_false}",
                expression.kind
            ));
        }

        fn enter_arm(&mut self, condition: &SyntaxNode, taken: bool) {
            self.log.push(format!(
                "arm {} {taken}@{}",
                condition.kind,
                self.flow.current()
            ));
        }
    }

    impl LoopLowering for Fake {
        type Failure = String;

        fn flow(&mut self) -> &mut ControlFlowBuilder {
            &mut self.flow
        }

        fn lower_body(&mut self, body: &SyntaxNode) -> Result<(), String> {
            self.log
                .push(format!("body {}@{}", body.kind, self.flow.current()));
            if body.kind == "bad" {
                Err("bad body".to_owned())
            } else {
                Ok(())
            }
        }

        fn lower_update(&mut self, update: &SyntaxNode) {
            self.log
                .push(format!("update {}@{}", update.kind, self.flow.current()));
        }
    }

    #[test]
    fn the_operator_text_picks_the_short_circuit() {
        assert_eq!(ShortCircuit::of("&&"), ShortCircuit::And);
        assert_eq!(ShortCircuit::of("||"), ShortCircuit::Or);
    }

    #[test]
    fn a_logical_value_lowers_its_right_side_in_its_own_block_and_joins() {
        let mut fake = Fake::new();
        logical_value(&mut fake, &node("a"), ShortCircuit::And, &node("b"));
        assert_eq!(fake.log, ["emit a@0", "emit b@2"]);
        assert_eq!(BranchLowering::flow(&mut fake).current(), 3);
    }

    #[test]
    fn a_ternary_value_lowers_each_arm_in_its_own_block_after_the_condition() {
        let mut fake = Fake::new();
        ternary_value(&mut fake, &node("c"), &node("t"), &node("e"));
        assert_eq!(
            fake.log,
            [
                "condition c to 2,3",
                "arm c true@2",
                "emit t@2",
                "arm c false@3",
                "emit e@3"
            ]
        );
        assert_eq!(BranchLowering::flow(&mut fake).current(), 4);
    }

    #[test]
    fn a_logical_condition_sends_the_left_side_where_the_operator_settles_the_result() {
        let mut fake = Fake::new();
        logical_condition(&mut fake, &node("a"), ShortCircuit::And, &node("b"), (7, 8));
        assert_eq!(fake.log, ["condition a to 2,8", "condition b to 7,8"]);
        let mut fake = Fake::new();
        logical_condition(&mut fake, &node("a"), ShortCircuit::Or, &node("b"), (7, 8));
        assert_eq!(fake.log, ["condition a to 7,2", "condition b to 7,8"]);
    }

    #[test]
    fn a_loop_body_is_lowered_in_its_block_and_the_loop_continues_after_it() {
        let mut fake = Fake::new();
        fake.add_blocks(3);
        let blocks = LoopBlocks {
            body: 2,
            after: 3,
            continue_to: 4,
        };
        assert_eq!(loop_body(&mut fake, None, &node("b"), blocks), Ok(()));
        assert_eq!(fake.log, ["body b@2"]);
        assert_eq!(LoopLowering::flow(&mut fake).current(), 3);
    }

    #[test]
    fn a_loop_whose_body_fails_reports_the_failure() {
        let mut fake = Fake::new();
        fake.add_blocks(3);
        let blocks = LoopBlocks {
            body: 2,
            after: 3,
            continue_to: 4,
        };
        let failed = loop_body(&mut fake, Some("outer"), &node("bad"), blocks);
        assert_eq!(failed, Err("bad body".to_owned()));
    }

    #[test]
    fn a_stepped_loop_runs_its_update_in_the_step_block_and_continues_after() {
        let mut fake = Fake::new();
        fake.add_blocks(3);
        let blocks = LoopBlocks {
            body: 2,
            after: 3,
            continue_to: 4,
        };
        let update = node("u");
        let lowered = stepped_loop(&mut fake, None, &node("b"), blocks, (1, Some(&update)));
        assert_eq!(lowered, Ok(()));
        assert_eq!(fake.log, ["body b@2", "update u@4"]);
        assert_eq!(LoopLowering::flow(&mut fake).current(), 3);
    }
}
