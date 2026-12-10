//! `break`, `continue` and `yield`.

use super::cfg_builder::ControlFlowBuilder;
use super::cfg_frames::{Frame, FrameKind, NO_BLOCK};
use std::error::Error;
use std::fmt;

/// A `yield` with no enclosing switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YieldOutsideSwitch;

impl fmt::Display for YieldOutsideSwitch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("yield outside a switch expression")
    }
}

impl Error for YieldOutsideSwitch {}

/// The jumps of a body, routed through the frames of the builder.
pub struct ControlFlowJumps<'a> {
    builder: &'a mut ControlFlowBuilder,
}

impl<'a> ControlFlowJumps<'a> {
    pub(super) const fn new(builder: &'a mut ControlFlowBuilder) -> Self {
        Self { builder }
    }

    /// Enters a loop, optionally labelled.
    pub fn push_loop(&mut self, label: Option<&str>, break_block: usize, continue_block: usize) {
        let frame = Frame::of(
            FrameKind::Loop,
            label.map(str::to_owned),
            break_block,
            continue_block,
        );
        self.builder.frames.push(frame);
    }

    /// Enters a switch.
    pub fn push_switch(&mut self, break_block: usize) {
        let frame = Frame::of(FrameKind::Switch, None, break_block, NO_BLOCK);
        self.builder.frames.push(frame);
    }

    /// Enters a labelled block.
    pub fn push_label(&mut self, label: &str, break_block: usize) {
        let frame = Frame::of(
            FrameKind::Label,
            Some(label.to_owned()),
            break_block,
            NO_BLOCK,
        );
        self.builder.frames.push(frame);
    }

    /// Leaves the innermost frame.
    pub fn pop_frame(&mut self) {
        self.builder.frames.pop();
    }

    /// A `break`, to the loop, switch or label it names, or out of the body.
    pub fn break_to(&mut self, label: Option<&str>) {
        match self.find_target(label, false) {
            Some(depth) => {
                let target = self.builder.frames[depth].break_block;
                self.builder.transfer(target, depth);
            }
            None => self.leave_body(),
        }
    }

    /// A `continue`, to the loop it names, or out of the body.
    pub fn continue_to(&mut self, label: Option<&str>) {
        match self.find_target(label, true) {
            Some(depth) => {
                let target = self.builder.frames[depth].continue_block;
                self.builder.transfer(target, depth);
            }
            None => self.leave_body(),
        }
    }

    /// A `yield`, to the end of the innermost switch.
    ///
    /// # Errors
    /// Fails when no switch encloses the `yield`.
    pub fn yield_to(&mut self) -> Result<(), YieldOutsideSwitch> {
        let depth = (1..self.builder.frames.len())
            .rev()
            .find(|&depth| self.builder.frames[depth].kind == FrameKind::Switch)
            .ok_or(YieldOutsideSwitch)?;
        let target = self.builder.frames[depth].break_block;
        self.builder.transfer(target, depth);
        Ok(())
    }

    fn find_target(&self, label: Option<&str>, continuing: bool) -> Option<usize> {
        (1..self.builder.frames.len())
            .rev()
            .find(|&depth| self.builder.frames[depth].accepts(label, continuing))
    }

    fn leave_body(&mut self) {
        self.builder.transfer(ControlFlowBuilder::EXIT, 0);
    }
}
