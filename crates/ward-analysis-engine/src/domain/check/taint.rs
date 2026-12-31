//! Reports each value from a source that reaches a sink argument, with its path and confidence.
//! The message may use `{source}` for the source name and `{sink}` for the sink name. A flow that
//! crosses a step the analysis assumed is possible, and is reported only when the minimum
//! confidence allows it; by default only proven flows are.

use super::rule_check::RuleCheck;
use crate::domain::views::UnitViews;
use super::walk::leaves;
use crate::domain::flow::taint::{FileSurface, ProjectShared, RoundStore, ProjectSummaries, TaintFinding, TaintSpec, run_viewed};
use std::hash::Hasher;
use std::sync::OnceLock;
use crate::domain::rule::RuleMatch;
#[cfg(any(test, feature = "verify-shared"))]
use ward_analysis_api::domain::ir::ControlFlowGraph;
use ward_analysis_api::domain::ir::{Certainty, Confidence, SourceUnit, SyntaxNode};

const SOURCE: &str = "{source}";
const SINK: &str = "{sink}";
const BROWSER_GLOBALS: [&str; 2] = ["window", "document"];
const SERVER_MODULES: [&str; 15] = [
    "express", "fastify", "koa", "hapi", "@hapi/hapi", "restify", "http", "https", "node:http", "node:https",
    "next/server", "@nestjs/common", "@sveltejs/kit", "h3", "hono",
];

/// The taint check of one rule.
pub struct TaintCheck {
    /// One specification, or one for each group of sinks that the sanitizers treat apart.
    passes: Vec<TaintSpec>,
    message: String,
    minimum: Confidence,
    server_only: bool,
    project_flows: bool,
    certainty: Certainty,
    identity_text_is_clean: bool,
    /// The project's summaries, one for each pass.
    project: OnceLock<Vec<ProjectSummaries>>,
}

impl TaintCheck {
    /// The check that also follows what files pass each other besides calls when `project_flows`
    /// holds: the fields of one class that another reads, and the values callers pass to a method,
    /// which it reports at its own sink (see [`ProjectSummaries::following`]).
    #[must_use]
    pub const fn project_flows(mut self, project_flows: bool) -> Self {
        self.project_flows = project_flows;
        self
    }

    /// The check that reports its findings with `certainty`: `Low` for a rule whose flow cannot be
    /// confirmed without type facts that Ward does not have.
    #[must_use]
    pub const fn certainty(mut self, certainty: Certainty) -> Self {
        self.certainty = certainty;
        self
    }

    /// The check that, when `clean` holds, leaves out a value that a sink writes as its identity
    /// alone (see `TypeFacts::text_is_identity`): an object whose text shows nothing it holds.
    #[must_use]
    pub const fn identity_text_is_clean(mut self, clean: bool) -> Self {
        self.identity_text_is_clean = clean;
        self
    }

    /// A check over `spec` that reports flows at least as sure as `minimum`.
    #[must_use]
    pub fn new(spec: &TaintSpec, message: impl Into<String>, minimum: Confidence) -> Self {
        Self {
            passes: spec.passes(),
            message: message.into(),
            minimum,
            server_only: false,
            project_flows: false,
            certainty: Certainty::High,
            identity_text_is_clean: false,
            project: OnceLock::new(),
        }
    }

    /// The check that leaves out a file of browser code when `server_only` holds: one that reads
    /// `window` or `document` and names no server framework, because its requests leave the user's
    /// page.
    #[must_use]
    pub const fn server_only(mut self, server_only: bool) -> Self {
        self.server_only = server_only;
        self
    }
}

/// Whether `root` reads a browser global and no token names a server module.
fn is_browser_file(root: &SyntaxNode) -> bool {
    let mut browser = false;
    for leaf in leaves(root) {
        let text = leaf.fields.get("text").map_or("", String::as_str);
        if SERVER_MODULES.contains(&text.replace(['"', '\'', '`'], "").as_str()) {
            return false;
        }
        browser |= BROWSER_GLOBALS.contains(&text);
    }
    browser
}

impl RuleCheck for TaintCheck {
    /// The summaries of the methods of the project, which every unit then reads instead of
    /// computing them again.
    fn prepare_project(&self, shared: &ProjectShared, rounds: Option<&RoundStore<'_>>) {
        self.project.get_or_init(|| {
            self.passes
                .iter()
                .enumerate()
                .map(|(at, spec)| {
                    let summaries = ProjectSummaries::stored(shared, spec, self.project_flows, rounds.map(|store| (store, at)));
                    log::debug!("event=taint-project-summaries methods={}", summaries.len());
                    summaries
                })
                .collect()
        });
    }

    #[cfg(any(test, feature = "verify-shared"))]
    fn project_difference(&self, full: &[ControlFlowGraph]) -> Option<String> {
        let kept = self.project.get()?;
        self.passes.iter().zip(kept).enumerate().find_map(|(at, (spec, kept))| {
            let found = ProjectSummaries::alone(full, spec, self.project_flows);
            kept.difference(&found).map(|part| format!("pass {at}: {part}"))
        })
    }

    fn write_surface(&self, surface: &FileSurface<'_>, hasher: &mut dyn Hasher) {
        for (at, spec) in self.passes.iter().enumerate() {
            surface.write_rule(spec, self.summaries(at), hasher);
        }
    }

    fn write_reads(&self, surface: &FileSurface<'_>, hasher: &mut dyn Hasher) -> bool {
        let mut wrote = false;
        for project in self.project.get().into_iter().flatten() {
            wrote |= surface.write_reads(project, hasher);
        }
        wrote
    }

    /// Without the graphs of the unit nothing can be found.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        if self.server_only && is_browser_file(root) {
            return Vec::new();
        }
        let Some(flow) = &views.flow else {
            return Vec::new();
        };
        let types = views.types.as_deref().filter(|_| self.identity_text_is_clean);
        // Asked of the facts only about the arguments that a finding is for.
        // A method of the project that logs may write a field of the object it is given.
        let reportable = |spec: &TaintSpec, finding: &TaintFinding| {
            let argument = finding.sink.arguments.get(finding.argument).filter(|_| finding.is_at_sink_of(spec));
            !types.zip(argument).is_some_and(|(types, argument)| types.text_is_identity(unit, Some(root), *argument))
        };
        let mut found: Vec<RuleMatch> = self
            .passes
            .iter()
            .enumerate()
            .flat_map(|(at, spec)| run_viewed(&flow.graphs, &flow.related, &flow.taint, self.summaries(at), spec, &|finding| reportable(spec, finding)))
            .filter(|finding| finding.confidence() <= self.minimum)
            .map(|finding| RuleMatch {
                span: Some(finding.sink.span),
                message: self
                    .message
                    .replace(SOURCE, &finding.source)
                    .replace(SINK, &finding.sink.name),
                confidence: Some(finding.confidence()),
                assumptions: finding.assumptions,
                path: finding.path,
                certainty: self.certainty,
                target_needed: 0,
            })
            .collect();
        // A sink that guards several arguments (a write of a value under a key) is one finding, the most certain one.
        found.sort_by_key(|found| (found.span.map(|span| (span.start_offset(), span.end_offset())), found.confidence));
        found.dedup_by_key(|found| found.span.map(|span| (span.start_offset(), span.end_offset())));
        found
    }
}

impl TaintCheck {
    /// The project's summaries of the pass at `at`.
    fn summaries(&self, at: usize) -> Option<&ProjectSummaries> {
        self.project.get().and_then(|passes| passes.get(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn tokens(texts: &[&str]) -> SyntaxNode {
        let leaf = |text: &&str| SyntaxNode {
            kind: "Identifier".into(),
            span: Span::from_byte_range("", 0..0).expect("span"),
            fields: [("text".to_owned(), (*text).to_owned())].into(),
            children: Vec::new().into(),
        };
        SyntaxNode { kind: "program".into(), span: Span::from_byte_range("", 0..0).expect("span"), fields: ward_analysis_api::domain::ir::Fields::default(), children: texts.iter().map(leaf).collect() }
    }

    #[test]
    fn a_browser_file_reads_window_or_document_and_names_no_server_module() {
        assert!(is_browser_file(&tokens(&["fetch", "window"])));
        assert!(!is_browser_file(&tokens(&["document", "'express'"])));
        assert!(!is_browser_file(&tokens(&["fetch", "req"])));
    }

    /// A method `lib#given(0)` that returns what `src` gives, and a method that calls it. The
    /// return is the node `return src ;`.
    fn returning_a_source() -> Vec<ControlFlowGraph> {
        use ward_analysis_api::domain::ir::{BasicBlock, FlowSite, FlowSiteKind};
        let at = |start: usize, end: usize| Span::new(1, start + 1, 1, end + 1, start, end).expect("span");
        let leaf = |text: &str, span: Span| SyntaxNode { fields: [("text".to_owned(), text.to_owned())].into(), ..SyntaxNode::leaf("", span) };
        let call = |name: &str, span: Span| FlowSite { kind: FlowSiteKind::Call, name: name.into(), qualifier: Default::default(), receiver_type: None, annotations: Default::default(), arguments: Default::default(), span };
        let graph = |body: &str, nodes: Vec<SyntaxNode>, site: FlowSite| {
            let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
            blocks[0].nodes = nodes.into();
            blocks[0].sites = vec![site];
            ControlFlowGraph::new(body, at(0, 14), blocks, 0, 1).expect("graph")
        };
        let returned = SyntaxNode { children: vec![leaf("return", at(0, 6)), leaf("src", at(7, 10)), leaf(";", at(11, 12))].into(), ..SyntaxNode::leaf("returnStatement", at(0, 12)) };
        vec![graph("lib#given(0)", vec![returned], call("src", at(7, 10))), graph("app#run(0)", Vec::new(), call("given", at(0, 5)))]
    }

    #[test]
    fn verify_mode_names_the_summary_that_differs_when_slim_graphs_drop_a_node_it_needs() {
        use crate::domain::flow::taint::{TaintEntry, slim};
        use ward_analysis_api::domain::ir::{BasicBlock, FlowSiteKind};
        let entry = |name: &str| TaintEntry::new(FlowSiteKind::Call, name, None, None, Vec::new());
        let spec = TaintSpec::new(vec![entry("src")], vec![entry("sink")], Vec::new(), Vec::new());
        let full = returning_a_source();
        let kept = TaintCheck::new(&spec, "flow", Confidence::Proven);
        kept.prepare_project(&ProjectShared::of(slim(&full)), None);
        assert_eq!(kept.project_difference(&full), None, "slim graphs keep what the summaries read");
        let without_nodes: Vec<ControlFlowGraph> = full
            .iter()
            .map(|graph| {
                let blocks = graph.blocks().iter().map(|block| BasicBlock { nodes: Vec::new().into(), ..block.clone() }).collect();
                ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit()).expect("graph")
            })
            .collect();
        let dropped = TaintCheck::new(&spec, "flow", Confidence::Proven);
        dropped.prepare_project(&ProjectShared::of(without_nodes), None);
        assert_eq!(dropped.project_difference(&full), Some("pass 0: summary of lib#given/0".to_owned()));
    }

    /// The digest of what the check reads of a file whose one method calls `callee`.
    fn surface_digest(check: &TaintCheck, callee: &str) -> u64 {
        use ward_analysis_api::domain::ir::{BasicBlock, FlowSite, FlowSiteKind};
        let span = Span::new(1, 1, 1, 2, 0, 1).expect("span");
        let site = FlowSite { kind: FlowSiteKind::Call, name: callee.into(), qualifier: Default::default(), receiver_type: None, annotations: Default::default(), arguments: Default::default(), span };
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = vec![site];
        let graphs = [ControlFlowGraph::new("lib#run(0)", span, blocks, 0, 1).expect("graph")];
        let mut hasher = std::hash::DefaultHasher::new();
        check.write_surface(&FileSurface::of(&graphs, &crate::domain::flow::taint::ProjectCalls::default(), |bytes| format!("{bytes:?}")), &mut hasher);
        hasher.finish()
    }

    #[test]
    fn the_surface_a_rule_reads_tells_whether_the_file_names_one_of_its_sources() {
        use crate::domain::flow::taint::TaintEntry;
        use ward_analysis_api::domain::ir::FlowSiteKind;
        let entry = |name: &str| TaintEntry::new(FlowSiteKind::Call, name, None, None, Vec::new());
        let check = TaintCheck::new(&TaintSpec::new(vec![entry("src")], vec![entry("sink")], Vec::new(), Vec::new()), "flow", Confidence::Proven);
        assert_ne!(surface_digest(&check, "src"), surface_digest(&check, "other"));
        assert_eq!(surface_digest(&check, "other"), surface_digest(&check, "another"));
    }
}
