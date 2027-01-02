//! Lowers a Rust file to one control-flow graph for each function and each closure or async
//! block, named by the modules, traits and types around it. A free function that is an item of a
//! module is named by the module's path in its crate (see `paths`).

mod accesses;
mod body;
mod build_scripts;
mod escaped;
mod outcomes;
mod params;
mod paths;
mod raw_debug;
mod results;
mod sites;
mod values;

use super::scopes::scopes_of;
use crate::domain::trees::{all, child, children, find, name, text};
use accesses::{DEFERRED, Lowered, RustAccesses, parameters, write_ends};
use body::BodyLowering;
use params::{Handler, Names, is_routed, parameter_sites};
use paths::Scope;
use results::Variables;
use sites::{RustFlowSites, field_types, locals};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, ControlFlowBuilder, FindingDetail, FlowSite, SourceUnit, Span,
    SyntaxNode,
};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ProjectContext, ScopeAnalysis};
use ward_analysis_api::domain::scope::{NameReference, UnitScopes};
use ward_analysis_engine::domain::flow::ScopedAccesses;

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
    /// The roots of the crates of the project by name, empty where the project is not known.
    crates: Arc<BTreeMap<String, String>>,
    /// Whether the project is known, so calls say where it may declare what they call.
    project: bool,
    /// The names that a path can write for a crate of the project.
    own_crates: Arc<BTreeSet<String>>,
}

impl RustControlFlow {
    /// A lowering that reads the scopes of a file from `scopes`, so a file whose scope rules
    /// already built them does not build them again.
    #[must_use]
    pub fn sharing(scopes: Arc<dyn ScopeAnalysis>) -> Self {
        Self { scopes: Some(scopes), crates: Arc::default(), project: false, own_crates: Arc::default() }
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
            fields: Rc::new(if self.project { field_types(tree) } else { HashMap::new() }),
            escaped: Rc::new(escaped::marks(tree)),
            web_file: uses_web_framework(tree),
            routed: false,
            own_crates: self.project.then(|| Arc::clone(&self.own_crates)),
            result: ControlFlowResult {
                graphs: Vec::new(),
                failures: Vec::new(),
            },
        };
        let crates = self.project.then_some(&*self.crates);
        let scope = Rc::new(Scope::of_file(unit.path(), tree, crates));
        collector.visit(tree, &Place { owner: String::new(), scope, item: true });
        collector.result
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ControlFlowLowering>> {
        let crates = Arc::new(paths::crate_roots(&project.files));
        let own_crates = Arc::new(paths::own_crate_names(&project.files, &params::is_web_crate));
        Some(Arc::new(Self { scopes: self.scopes.clone(), crates, project: true, own_crates }))
    }

    fn project_digest(&self) -> String {
        let roots: String = self.crates.iter().map(|(name, root)| format!("{name}={root};")).collect();
        let own: String = self.own_crates.iter().map(|name| format!("{name};")).collect();
        format!("{roots}{own}")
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
    /// The types that the fields and statics of the file are declared of, by name.
    fields: Rc<HashMap<String, Vec<String>>>,
    escaped: Rc<escaped::Marks>,
    web_file: bool,
    routed: bool,
    own_crates: Option<Arc<BTreeSet<String>>>,
    result: ControlFlowResult,
}

/// Where a node is: the types and modules around it, what its names mean, and whether it is an item of a module.
struct Place {
    owner: String,
    scope: Rc<Scope>,
    item: bool,
}

impl Collector<'_> {
    fn visit(&mut self, node: &SyntaxNode, place: &Place) {
        if node.kind == "item" {
            self.routed = is_routed(node);
        }
        // the scope inside a function is also what the calls of its body mean
        let inner = inside(node, place);
        if node.kind == "function_" {
            self.function(node, place, &inner.scope);
        } else if DEFERRED.contains(&node.kind.as_str()) {
            self.deferred(node, place);
        }
        node.children.iter().for_each(|c| self.visit(c, &inner));
    }

    fn function(&mut self, node: &SyntaxNode, place: &Place, scope: &Rc<Scope>) {
        let (Some(body), Some(identifier)) = (child(node, "blockExpression"), child(node, "identifier"))
        else {
            return;
        };
        let params = child(node, "functionParameters");
        let arity = params.map_or(0, |p| children(p, "functionParam").count());
        let module = (place.item && place.scope.linked()).then(|| place.scope.owner());
        let graph = format!("{}{}({arity})", prefix(module.as_deref().unwrap_or(&place.owner)), name(identifier));
        let is_async = child(node, "functionQualifiers").is_some_and(|q| text(q).contains("async"));
        let handler = Handler { web_file: self.web_file, is_async, routed: self.routed };
        let returned = child(node, "functionReturnType").map(|_| body);
        let calls = Rc::clone(scope);
        // the types of the parameters mean what the module's names mean, not what the body brings in
        let names = Names { scope: &place.scope, own_crates: self.own_crates.as_deref() };
        let marks = parameter_sites(params, handler, names);
        self.lower(&graph, params, body, node.span, Parts { marks, returned, calls });
    }

    fn deferred(&mut self, node: &SyntaxNode, place: &Place) {
        let body = if node.kind == "asyncBlockExpression" {
            child(node, "blockExpression")
        } else {
            children(node, "expression").last()
        };
        let Some(body) = body else {
            return;
        };
        let graph = format!("{}closure@{}(0)", prefix(&place.owner), node.span.start_offset());
        let params = child(node, "closureParameters");
        let calls = Rc::new(place.scope.body(params, body));
        self.lower(&graph, params, body, node.span, Parts { marks: Vec::new(), returned: None, calls });
    }

    fn lower(
        &mut self,
        graph: &str,
        params: Option<&SyntaxNode>,
        body: &SyntaxNode,
        span: Span,
        parts: Parts,
    ) {
        let lowered: Lowered = Lowered::default();
        let accesses = RustAccesses {
            locals: ScopedAccesses::new(self.scopes, span, nested(body), Rc::clone(&self.write_ends)),
            references: Rc::clone(&self.references),
            lowered: Rc::clone(&lowered),
        };
        let variables = Rc::new(Variables::of(params, body));
        let sites = RustFlowSites {
            types: locals(params, body),
            lowered: Rc::clone(&lowered),
            build_script: self.build_script,
            stored: outcomes::stored_halves(body),
            variables: Rc::clone(&variables),
            calls: parts.calls,
            fields: Rc::clone(&self.fields),
            escaped: Rc::clone(&self.escaped),
        };
        let lowering = BodyLowering {
            flow: ControlFlowBuilder::with(Box::new(accesses), Box::new(sites)),
            lowered,
            never: &self.never,
            leaves: parts.returned.map(values::returned).unwrap_or_default(),
            variables,
        };
        let entry = params.map_or_else(Vec::new, |p| parameters(self.scopes, p.span));
        match lowering.lower(graph, entry, parts.marks, body, span) {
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

/// What a body has beyond its parameters and statements.
struct Parts<'a> {
    marks: Vec<FlowSite>,
    returned: Option<&'a SyntaxNode>,
    calls: Rc<Scope>,
}

/// The place of the children of `node`.
fn inside(node: &SyntaxNode, place: &Place) -> Place {
    let owner = owner_of(node, &place.owner);
    let inner = match node.kind.as_str() {
        "module" => Some(place.scope.inline(node)),
        "function_" => child(node, "blockExpression").map(|body| place.scope.body(child(node, "functionParameters"), body)),
        _ => None,
    };
    let scope = inner.map_or_else(|| Rc::clone(&place.scope), Rc::new);
    let closed = matches!(node.kind.as_str(), "function_" | "trait_" | "inherentImpl" | "traitImpl") || DEFERRED.contains(&node.kind.as_str());
    Place { owner, scope, item: place.item && !closed }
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
