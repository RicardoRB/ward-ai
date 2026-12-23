//! The control-flow graphs of a Java unit for the checks that read type facts too.
use crate::domain::flow::JavaControlFlow;
use std::borrow::Cow;
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::ControlFlowLowering;
use ward_analysis_engine::domain::check::UnitViews;

/// The graphs of `root`, the tree of `unit`: those of the views, which the engine lowers once for
/// every rule, else lowered here when the check runs without them.
pub(super) fn of<'v>(root: &SyntaxNode, unit: &SourceUnit, views: &'v UnitViews) -> Cow<'v, [ControlFlowGraph]> {
    match &views.flow {
        Some(flow) => Cow::Borrowed(&flow.graphs),
        None => Cow::Owned(JavaControlFlow.lower(unit, root).graphs),
    }
}
