//! The stack of enclosing constructs that routes jumps and exceptions.

use super::cfg_builder::ControlFlowBuilder;
use super::flow::FlowEdgeKind;

/// The id of a block that does not exist.
pub(super) const NO_BLOCK: usize = usize::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FrameKind {
    Function,
    Loop,
    Switch,
    Label,
    Try,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Body,
    Catch,
    Finally,
}

/// What a `finally` block has to do after it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Continuation {
    Jump { target: usize, depth: usize },
    Raise,
}

pub(super) struct Frame {
    pub(super) kind: FrameKind,
    pub(super) label: Option<String>,
    pub(super) break_block: usize,
    pub(super) continue_block: usize,
    pub(super) handler: usize,
    pub(super) finally_entry: usize,
    pub(super) ends: Vec<usize>,
    pub(super) pending: Vec<Continuation>,
    pub(super) phase: Phase,
}

impl Frame {
    pub(super) const fn of(
        kind: FrameKind,
        label: Option<String>,
        break_block: usize,
        continue_block: usize,
    ) -> Self {
        Self {
            kind,
            label,
            break_block,
            continue_block,
            handler: NO_BLOCK,
            finally_entry: NO_BLOCK,
            ends: Vec::new(),
            pending: Vec::new(),
            phase: Phase::Body,
        }
    }

    pub(super) const fn catches(&self) -> bool {
        matches!(self.kind, FrameKind::Try)
            && matches!(self.phase, Phase::Body)
            && self.handler != NO_BLOCK
    }

    pub(super) const fn in_body(&self) -> bool {
        matches!(self.kind, FrameKind::Try) && matches!(self.phase, Phase::Body)
    }

    pub(super) const fn runs_finally(&self) -> bool {
        matches!(self.kind, FrameKind::Try)
            && !matches!(self.phase, Phase::Finally)
            && self.finally_entry != NO_BLOCK
    }

    pub(super) fn accepts(&self, target: Option<&str>, continuing: bool) -> bool {
        let named = target.is_some() && target == self.label.as_deref();
        match self.kind {
            FrameKind::Loop => target.is_none() || named,
            FrameKind::Switch => !continuing && target.is_none(),
            FrameKind::Label => !continuing && named,
            FrameKind::Function | FrameKind::Try => false,
        }
    }

    fn add_pending(&mut self, continuation: Continuation) {
        if !self.pending.contains(&continuation) {
            self.pending.push(continuation);
        }
    }
}

impl ControlFlowBuilder {
    /// Jumps to `target`, leaving the frames above `depth`, and starts a fresh block.
    pub(super) fn transfer(&mut self, target: usize, depth: usize) {
        self.route_jump(self.current(), target, depth);
        let next = self.new_block();
        self.move_to(next);
    }

    /// Adds the edge of a jump, through the innermost `finally` above `depth` when there is one.
    pub(super) fn route_jump(&mut self, from: usize, target: usize, depth: usize) {
        let Some(index) = self.innermost_finally(depth) else {
            self.edge(from, target, FlowEdgeKind::Normal);
            return;
        };
        let entry = self.frames[index].finally_entry;
        self.edge(from, entry, FlowEdgeKind::Normal);
        self.frames[index].add_pending(Continuation::Jump { target, depth });
    }

    /// Sends an exception from `from` to the nearest handler or `finally`, else to the exit.
    pub(super) fn propagate(&mut self, from: usize, kind: FlowEdgeKind) {
        for index in (0..self.frames.len()).rev() {
            let frame = &self.frames[index];
            if frame.kind != FrameKind::Try {
                continue;
            }
            if frame.catches() {
                let handler = frame.handler;
                self.edge(from, handler, kind);
                return;
            }
            if frame.runs_finally() {
                let entry = frame.finally_entry;
                self.edge(from, entry, kind);
                self.frames[index].add_pending(Continuation::Raise);
                return;
            }
        }
        self.edge(from, Self::EXIT, FlowEdgeKind::Exception);
    }

    /// Whether an exception raised now has a `try` to land in.
    pub(super) fn catches_raise(&self) -> bool {
        self.frames.iter().any(|frame| {
            frame.kind == FrameKind::Try
                && (frame.catches() || frame.runs_finally() || frame.in_body())
        })
    }

    fn innermost_finally(&self, depth: usize) -> Option<usize> {
        (depth + 1..self.frames.len())
            .rev()
            .find(|&index| self.frames[index].runs_finally())
    }
}
