//! Reports a call to `hashlib.md5` or `hashlib.sha1`, unless the digest is proven to be only an
//! identifier. It follows where the digest goes, through variables, string building and the return
//! values of functions of the file, and classifies each use (see [`Verdict`]). A digest that is
//! compared, given to an authentication function, returned to callers that are not seen, or never
//! used for anything is proven. A digest that goes where the analysis does not follow it is
//! possible, and is reported only when the minimum confidence allows it. A call with
//! `usedforsecurity=False` is not reported.

use crate::domain::digest::{self, DigestUse, Kind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{
    BasicBlock, Confidence, ControlFlowGraph, FlowSite, FlowSiteKind, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::flow::taint::uses::{self, Found, Origin};
use ward_analysis_engine::domain::flow::taint::{TaintEntry, TaintSpec};
use ward_analysis_engine::domain::rule::RuleMatch;

const MODULE: &str = "hashlib";
const IGNORED: &str = "usedforsecurity=False";
const NOT_FOLLOWED: &str = "the digest is used where it is not followed: ";
const UNSEEN_CALLERS: &str =
    "the callers of the function that returns the digest in other files are not seen";

/// The weak-digest check of one rule.
pub struct WeakDigestCheck {
    message: String,
    minimum: Confidence,
}

impl WeakDigestCheck {
    /// A check whose findings have `message` and are at least as sure as `minimum`.
    #[must_use]
    pub fn new(message: impl Into<String>, minimum: Confidence) -> Self {
        Self {
            message: message.into(),
            minimum,
        }
    }
}

fn source(name: &str) -> TaintEntry {
    TaintEntry::new(
        FlowSiteKind::Call,
        name,
        Some(MODULE.to_owned()),
        Some(MODULE.to_owned()),
        Vec::new(),
    )
}

fn spec() -> TaintSpec {
    TaintSpec::new(vec![source("md5"), source("sha1")], Vec::new(), Vec::new(), Vec::new())
}

impl RuleCheck for WeakDigestCheck {
    /// Without the graphs of the unit nothing can be found.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(flow) = &views.flow else {
            return Vec::new();
        };
        let spec = spec();
        let mut found: Vec<RuleMatch> = calls(&flow.graphs, &spec)
            .into_iter()
            .filter(|site| !ignored(root, site))
            .filter_map(|site| {
                verdict(root, &flow.graphs, &spec, &site).map(|verdict| (site, verdict))
            })
            .filter(|(_, verdict)| verdict.confidence <= self.minimum)
            .map(|(site, verdict)| RuleMatch {
                span: Some(site.span),
                message: self.message.clone(),
                path: Vec::new(),
                confidence: Some(verdict.confidence),
                assumptions: verdict.assumptions,
                certainty: ward_analysis_api::domain::ir::Certainty::High,
                target_needed: 0,
            })
            .collect();
        found.sort_by_key(|found| found.span.map_or(0, |span| span.start_offset()));
        found
    }
}

fn calls(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Vec<FlowSite> {
    graphs
        .iter()
        .flat_map(|graph| graph.blocks().iter())
        .flat_map(|block: &BasicBlock| block.sites.iter())
        .filter(|site| spec.sources.iter().any(|entry| entry.matches(site)))
        .cloned()
        .collect()
}

/// Whether the call states with `usedforsecurity=False` that it is not for security.
fn ignored(root: &SyntaxNode, site: &FlowSite) -> bool {
    digest::call_arguments_text(root, site.span)
        .replace(' ', "")
        .contains(IGNORED)
}

/// What the uses of one weak digest say about it.
struct Verdict {
    confidence: Confidence,
    assumptions: Vec<String>,
}

fn proven() -> Verdict {
    Verdict {
        confidence: Confidence::Proven,
        assumptions: Vec::new(),
    }
}

/// The verdict on the digest that `site` makes, or none when it is only an identifier.
fn verdict(
    root: &SyntaxNode,
    graphs: &[ControlFlowGraph],
    spec: &TaintSpec,
    site: &FlowSite,
) -> Option<Verdict> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut walk = Walk::over(root, graphs, spec, site, &names);
    while !walk.returned.is_subset(&names) {
        names.extend(walk.returned.iter().cloned());
        walk = Walk::over(root, graphs, spec, site, &names);
    }
    walk.verdict(&names)
}

/// One walk over the uses of a digest and of the calls that return it.
struct Walk<'a> {
    root: &'a SyntaxNode,
    graphs: &'a [ControlFlowGraph],
    found: Found,
    assumptions: BTreeSet<String>,
    returned: BTreeSet<String>,
    benign: bool,
    seen_callers: bool,
    security: bool,
}

impl<'a> Walk<'a> {
    /// One walk, following the calls of the functions that return the digest, by name.
    fn over(
        root: &'a SyntaxNode,
        graphs: &'a [ControlFlowGraph],
        spec: &TaintSpec,
        site: &FlowSite,
        names: &BTreeSet<String>,
    ) -> Self {
        let callers: Vec<TaintEntry> = names
            .iter()
            .map(|name| TaintEntry::new(FlowSiteKind::Call, name.clone(), None, None, Vec::new()))
            .collect();
        let mut walk = Self {
            root,
            graphs,
            found: uses::of(graphs, spec, &callers, Some(site.span)),
            assumptions: BTreeSet::new(),
            returned: BTreeSet::new(),
            benign: false,
            seen_callers: false,
            security: false,
        };
        walk.collect(site, names);
        walk
    }

    /// Classifies the uses of the digest and of the values that its callers get.
    fn collect(&mut self, site: &FlowSite, names: &BTreeSet<String>) {
        let graph = self.origin_graph(site.span);
        self.security |= self.classify(site.span, graph);
        for name in names {
            let callers: Vec<Origin> = self.callers(name);
            self.seen_callers |= !callers.is_empty();
            for caller in callers {
                self.security |= self.classify(caller.site.span, caller.graph);
            }
        }
    }

    fn verdict(&self, names: &BTreeSet<String>) -> Option<Verdict> {
        if self.security || names.iter().any(|name| self.callers(name).is_empty()) {
            return Some(proven());
        }
        if !self.assumptions.is_empty() || self.seen_callers {
            return Some(self.possible());
        }
        (!self.benign).then(proven)
    }

    fn possible(&self) -> Verdict {
        let mut all = self.assumptions.clone();
        if self.seen_callers {
            all.insert(UNSEEN_CALLERS.to_owned());
        }
        Verdict {
            confidence: Confidence::Possible,
            assumptions: all.into_iter().collect(),
        }
    }

    /// Notes the uses of the value made at `origin`; whether one is a security use.
    fn classify(&mut self, origin: Span, graph: usize) -> bool {
        let mut found: Vec<DigestUse> = vec![digest::of_call(self.root, origin)];
        found.extend(
            self.found
                .reads
                .iter()
                .filter(|read| read.origin == origin)
                .map(|read| digest::of_read(self.root, read.span)),
        );
        let security = found.iter().any(|used| used.kind == Kind::Security);
        for used in found {
            self.note(&used, graph);
        }
        security
    }

    fn note(&mut self, used: &DigestUse, graph: usize) {
        match used.kind {
            Kind::Benign => self.benign = true,
            Kind::Unknown => {
                self.assumptions
                    .insert(format!("{NOT_FOLLOWED}{}", used.detail));
            }
            Kind::Escape => {
                self.returned.insert(self.function_of(graph));
            }
            Kind::Neutral | Kind::Security => {}
        }
    }

    fn callers(&self, name: &str) -> Vec<Origin> {
        self.found
            .origins
            .iter()
            .filter(|origin| origin.derived && origin.site.name == name)
            .cloned()
            .collect()
    }

    fn origin_graph(&self, span: Span) -> usize {
        self.found
            .origins
            .iter()
            .find(|origin| !origin.derived && origin.site.span == span)
            .map_or(0, |origin| origin.graph)
    }

    /// The name of the function of a graph, such as `f` for `m#f` or `C#f(2)`.
    fn function_of(&self, graph: usize) -> String {
        let body = self.graphs[graph].body();
        let start = body.rfind('#').map_or(0, |at| at + 1);
        let end = body[start..].find('(').map_or(body.len(), |at| start + at);
        body[start..end].to_owned()
    }
}
