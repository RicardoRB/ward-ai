//! The intermediate representation that frontends produce and rules read.

mod cfg_builder;
mod cfg_dump;
mod cfg_frames;
mod cfg_jumps;
mod cfg_tries;
mod compaction;
mod finding;
mod flow;
mod flow_graph;
mod name;
mod source;
mod span;
mod summary;
mod syntax;
mod thin_list;

pub use cfg_builder::ControlFlowBuilder;
pub use cfg_dump::render as render_control_flow;
pub use cfg_jumps::{ControlFlowJumps, YieldOutsideSwitch};
pub use cfg_tries::ControlFlowTries;
pub use finding::{
    AnalysisFinding, AnalysisLanguage, AnalysisSeverity, Certainty, Confidence, FindingDetail, FlowStep,
    finding_order, sorted_distinct,
};
pub use flow::{
    AccessKind, FlowEdge, FlowEdgeKind, FlowSite, FlowSiteKind, FlowSites, DECLARED_IN, DECLARED_IN_SELF, ERROR_VALUE, ON_VALUE, RESULT_TAKEN, RESULT_VALUE, RETURNED_VALUE, SUCCESS_VALUE,
    VariableAccess, VariableAccesses,
};
pub use flow_graph::{BasicBlock, ControlFlowGraph};
pub use name::{FlowName, FlowNames};
pub use source::{SourceUnit, TextFile};
pub use span::Span;
pub use summary::{DependencyEdge, ExpressionTypes, FileSummary, Reference, Symbol};
pub use syntax::{Children, Fields, Kind, KindNames, SyntaxNode};
pub use thin_list::ThinList;
