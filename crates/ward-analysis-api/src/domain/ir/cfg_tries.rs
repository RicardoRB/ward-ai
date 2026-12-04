//! `try`, `catch`, `finally`, `return` and `throw`.

use super::cfg_builder::ControlFlowBuilder;
use super::cfg_frames::{Continuation, Frame, FrameKind, NO_BLOCK, Phase};
use super::flow::FlowEdgeKind;

/// The exception handling of a body, routed through the frames of the builder.
pub struct ControlFlowTries<'a> {
    builder: &'a mut ControlFlowBuilder,
}

impl<'a> ControlFlowTries<'a> {
    pub(super) const fn new(builder: &'a mut ControlFlowBuilder) -> Self {
        Self { builder }
    }

    fn top(&mut self) -> &mut Frame {
        let last = self.builder.frames.len() - 1;
        &mut self.builder.frames[last]
    }

    /// Enters a `try` with the catches and the `finally` it has.
    pub fn push_try(&mut self, has_catches: bool, has_finally: bool) {
        let handler = if has_catches { self.builder.new_block() } else { NO_BLOCK };
        let finally_entry = if has_finally { self.builder.new_block() } else { NO_BLOCK };
        let mut frame = Frame::of(FrameKind::Try, None, NO_BLOCK, NO_BLOCK);
        frame.handler = handler;
        frame.finally_entry = finally_entry;
        self.builder.frames.push(frame);
        if handler != NO_BLOCK {
            // The body may raise before its first statement, so a catch is reachable from the
            // block before the try, which ends before the body's first statement.
            let body = self.builder.new_block();
            let current = self.builder.current();
            self.builder.edge(current, handler, FlowEdgeKind::Exception);
            self.builder.edge(current, body, FlowEdgeKind::Normal);
            self.builder.move_to(body);
        }
    }

    /// Ends the body of the `try`.
    pub fn end_try_body(&mut self) {
        let current = self.builder.current();
        let frame = self.top();
        frame.ends.push(current);
        frame.phase = Phase::Catch;
    }

    /// Starts a `catch` block.
    pub fn begin_catch(&mut self) {
        let handler = self.top().handler;
        let entry = self.builder.new_block();
        self.builder.edge(handler, entry, FlowEdgeKind::Normal);
        self.builder.move_to(entry);
    }

    /// Ends a `catch` block.
    pub fn end_catch(&mut self) {
        let current = self.builder.current();
        self.top().ends.push(current);
    }

    /// Starts the `finally` block, or the code after the `try` when there is none.
    pub fn begin_finally(&mut self) {
        let handler = self.top().handler;
        if handler != NO_BLOCK {
            self.builder.propagate(handler, FlowEdgeKind::Normal);
        }
        let frame = self.top();
        frame.phase = Phase::Finally;
        let (entry, ends) = (frame.finally_entry, frame.ends.clone());
        let target = if entry == NO_BLOCK { self.builder.new_block() } else { entry };
        for end in ends {
            self.builder.edge(end, target, FlowEdgeKind::Normal);
        }
        self.builder.move_to(target);
    }

    /// Leaves the `try`, then runs what its `finally` had to continue with.
    pub fn pop_try(&mut self) {
        let Some(frame) = self.builder.frames.pop() else {
            return;
        };
        if frame.finally_entry == NO_BLOCK {
            return;
        }
        let end = self.builder.current();
        for continuation in frame.pending {
            match continuation {
                Continuation::Raise => self.builder.propagate(end, FlowEdgeKind::Exception),
                Continuation::Jump { target, depth } => {
                    self.builder.route_jump(end, target, depth);
                }
            }
        }
        let after = self.builder.new_block();
        self.builder.edge(end, after, FlowEdgeKind::Normal);
        self.builder.move_to(after);
    }

    /// A `return`.
    pub fn return_from(&mut self) {
        self.builder.transfer(ControlFlowBuilder::EXIT, 0);
    }

    /// A `throw`.
    pub fn throw_out(&mut self) {
        let current = self.builder.current();
        self.builder.propagate(current, FlowEdgeKind::Exception);
        let next = self.builder.new_block();
        self.builder.move_to(next);
    }
}
