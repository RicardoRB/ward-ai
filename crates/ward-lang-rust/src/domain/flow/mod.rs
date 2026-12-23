//! Lowers a Rust file to one control-flow graph for each function and each closure or async
//! block, named by the modules, traits and types around it.

mod accesses;
mod body;
mod build_scripts;
mod outcomes;
mod params;
mod results;
mod sites;
mod values;

use super::scopes::scopes_of;
use crate::domain::trees::{all, child, children, find, name, text};
use accesses::{DEFERRED, Lowered, RustAccesses, parameters, write_ends};
use body::BodyLowering;
use params::{Handler, is_routed, parameter_sites};
use results::Variables;
use sites::{RustFlowSites, locals};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, ControlFlowBuilder, FindingDetail, FlowSite, SourceUnit, Span,
    SyntaxNode,
};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ScopeAnalysis};
use ward_analysis_api::domain::scope::{NameReference, UnitScopes};

const OTHER_BODIES: [&str; 8] = [
    "function_",
    "structStruct",
    "tupleStruct",
    "enumeration",
    "union_",
    "trait_",
    "inherentImpl",
    "traitImpl",
];

/// The control-flow lowering of Rust.
#[derive(Clone, Default)]
pub struct RustControlFlow {
    scopes: Option<Arc<dyn ScopeAnalysis>>,
}

impl RustControlFlow {
    /// A lowering that reads the scopes of a file from `scopes`, so a file whose scope rules
    /// already built them does not build them again.
    #[must_use]
    pub fn sharing(scopes: Arc<dyn ScopeAnalysis>) -> Self {
        Self { scopes: Some(scopes) }
    }
}

impl ControlFlowLowering for RustControlFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        let scopes = self
            .scopes
            .as_ref()
            .map_or_else(|| Arc::new(scopes_of(tree)), |shared| shared.analyze(unit, tree));
        let mut collector = Collector {
            references: Rc::from(scopes.references()),
            scopes: &scopes,
            write_ends: Rc::new(write_ends(tree)),
            never: never_functions(tree),
            build_script: build_scripts::is_build_script(unit.path()),
            web_file: uses_web_framework(tree),
            routed: false,
            result: ControlFlowResult {
                graphs: Vec::new(),
                failures: Vec::new(),
            },
        };
        collector.visit(tree, "");
        collector.result
    }
}

/// Whether the file names axum or actix-web, so a text or byte parameter of an async function is a body.
fn uses_web_framework(tree: &SyntaxNode) -> bool {
    let written = text(tree);
    written.contains("axum::") || written.contains("actix_web::")
}

/// The functions of the file declared to return `!`.
fn never_functions(tree: &SyntaxNode) -> HashSet<String> {
    all(tree, "function_")
        .into_iter()
        .filter(|f| child(f, "functionReturnType").is_some_and(|r| text(r) == "->!"))
        .filter_map(|f| child(f, "identifier").map(name))
        .collect()
}

struct Collector<'a> {
    references: Rc<[NameReference]>,
    scopes: &'a UnitScopes,
    write_ends: Rc<HashMap<usize, usize>>,
    never: HashSet<String>,
    build_script: bool,
    web_file: bool,
    routed: bool,
    result: ControlFlowResult,
}

impl Collector<'_> {
    fn visit(&mut self, node: &SyntaxNode, owner: &str) {
        if node.kind == "item" {
            self.routed = is_routed(node);
        }
        if node.kind == "function_" {
            self.function(node, owner);
        } else if DEFERRED.contains(&node.kind.as_str()) {
            self.deferred(node, owner);
        }
        let inner = owner_of(node, owner);
        node.children.iter().for_each(|c| self.visit(c, &inner));
    }

    fn function(&mut self, node: &SyntaxNode, owner: &str) {
        let (Some(body), Some(identifier)) = (child(node, "blockExpression"), child(node, "identifier"))
        else {
            return;
        };
        let params = child(node, "functionParameters");
        let arity = params.map_or(0, |p| children(p, "functionParam").count());
        let graph = format!("{}{}({arity})", prefix(owner), name(identifier));
        let is_async = child(node, "functionQualifiers").is_some_and(|q| text(q).contains("async"));
        let handler = Handler { web_file: self.web_file, is_async, routed: self.routed };
        let returned = child(node, "functionReturnType").map(|_| body);
        self.lower(&graph, params, body, node.span, parameter_sites(params, handler), returned);
    }

    fn deferred(&mut self, node: &SyntaxNode, owner: &str) {
        let body = if node.kind == "asyncBlockExpression" {
            child(node, "blockExpression")
        } else {
            children(node, "expression").last()
        };
        let Some(body) = body else {
            return;
        };
        let graph = format!("{}closure@{}(0)", prefix(owner), node.span.start_offset());
        self.lower(&graph, child(node, "closureParameters"), body, node.span, Vec::new(), None);
    }

    fn lower(
        &mut self,
        graph: &str,
        params: Option<&SyntaxNode>,
        body: &SyntaxNode,
        span: Span,
        marks: Vec<FlowSite>,
        returned: Option<&SyntaxNode>,
    ) {
        let lowered: Lowered = Lowered::default();
        let accesses = RustAccesses {
            references: Rc::clone(&self.references),
            body: span,
            nested: nested(body),
            write_ends: Rc::clone(&self.write_ends),
            lowered: Rc::clone(&lowered),
        };
        let variables = Rc::new(Variables::of(params, body));
        let sites = RustFlowSites {
            types: locals(params, body),
            lowered: Rc::clone(&lowered),
            build_script: self.build_script,
            stored: outcomes::stored_halves(body),
            variables: Rc::clone(&variables),
        };
        let lowering = BodyLowering {
            flow: ControlFlowBuilder::with(Box::new(accesses), Box::new(sites)),
            lowered,
            never: &self.never,
            leaves: returned.map(values::returned).unwrap_or_default(),
            variables,
        };
        let entry = params.map_or_else(Vec::new, |p| parameters(self.scopes, p.span));
        match lowering.lower(graph, entry, marks, body, span) {
            Ok(found) => self.result.graphs.push(found),
            Err(error) => self.result.failures.extend(AnalysisFinding::new(
                FindingDetail {
                    rule_id: "control-flow".to_owned(),
                    severity: AnalysisSeverity::Error,
                    message: error.to_string(),
                },
                None,
                None,
            )),
        }
    }
}

fn prefix(owner: &str) -> String {
    if owner.is_empty() {
        String::new()
    } else {
        format!("{owner}#")
    }
}

/// The items inside `body` that are bodies of their own.
fn nested(body: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    collect_nested(body, &mut found);
    found
}

fn collect_nested(node: &SyntaxNode, found: &mut Vec<Span>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        found.push(node.span);
    } else {
        node.children.iter().for_each(|c| collect_nested(c, found));
    }
}

fn owner_of(node: &SyntaxNode, owner: &str) -> String {
    let written = match node.kind.as_str() {
        "module" | "trait_" => identifier_of(Some(node)),
        "inherentImpl" | "traitImpl" => child(node, "type_")
            .and_then(|t| find(t, "typePathSegment"))
            .map(|segment| identifier_of(child(segment, "pathIdentSegment")))
            .unwrap_or_default(),
        _ => String::new(),
    };
    match (written.is_empty(), owner.is_empty()) {
        (true, _) => owner.to_owned(),
        (false, true) => written,
        (false, false) => format!("{owner}::{written}"),
    }
}

fn identifier_of(node: Option<&SyntaxNode>) -> String {
    node.and_then(|n| child(n, "identifier")).map(name).unwrap_or_default()
}
