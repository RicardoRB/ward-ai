//! Lowers every function and initializer of a Swift file into a control-flow graph named
//! `Type#name(arity)`, as `SwiftControlFlow` does. A closure is part of the statement that holds it.
//! The variable accesses come from the file's scope analysis, and the calls and member reads and
//! writes of each statement are recorded as flow sites. A function at file level that other files can
//! call is named `$module#name(arity)` (see `globals`).

mod blocks;
mod globals;
mod lowering;
mod proofs;
mod sites;
mod syntax;
mod types;

use crate::domain::scopes::SwiftScopes;
use crate::domain::scopes::expressions::{assigns_to, plain_name};
use ward_analysis_engine::domain::flow::ScopedAccesses;
use globals::Callable;
pub use globals::FunctionNames;
use lowering::BodyLowering;
use sites::SwiftFlowSites;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use syntax::{OTHER_BODIES, child, children, text};
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ScopeAnalysis};
use ward_analysis_api::domain::scope::UnitScopes;

const PARAMETERS: &str = "parameter_clause";
const CODE_BLOCK: &str = "code_block";
const TYPE_NAMES: [&str; 4] = ["class_name", "struct_name", "enum_name", "protocol_name"];

/// The control-flow lowering of Swift files.
#[derive(Debug, Default, Clone)]
pub struct SwiftControlFlow {
    /// The functions of the project, empty where the project is not known.
    names: Arc<FunctionNames>,
    /// Whether the project is known, so calls say where it may declare what they call.
    project: bool,
}

impl SwiftControlFlow {
    /// The lowering of a file of the project that declares `names`.
    #[must_use]
    pub fn of_project(names: FunctionNames) -> Self {
        Self { names: Arc::new(names), project: true }
    }
}

/// What every body of the file shares.
struct Flow {
    scopes: Arc<UnitScopes>,
    write_ends: HashMap<usize, usize>,
    /// The types that the properties of the file are declared of, by name.
    fields: Rc<HashMap<String, Vec<String>>>,
    /// What the file says about the names a proof reads.
    proofs: proofs::File,
}

impl ControlFlowLowering for SwiftControlFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        let none = |_: &BTreeSet<String>| BTreeSet::new();
        let mut write_ends = HashMap::new();
        collect_write_ends(tree, &mut write_ends);
        let scopes = SwiftScopes::new(Arc::new(none)).analyze(unit, tree);
        let proofs = proofs::File::of(tree, &scopes, self.names.globals.iter().cloned().collect());
        let fields = Rc::new(if self.project { types::property_types(tree) } else { HashMap::new() });
        let flow = Flow { scopes, write_ends, fields, proofs };
        let mut graphs = Vec::new();
        let place = Place { owner: String::new(), calls: Callable::new(Arc::clone(&self.names), self.project), free: true };
        visit(tree, &place, &flow, &mut graphs);
        ControlFlowResult { graphs, failures: Vec::new() }
    }

    fn project_digest(&self) -> String {
        self.names.digest()
    }
}

/// Where a node is: the types around it, what a bare call means there, and whether it is at file level.
struct Place {
    owner: String,
    calls: Callable,
    free: bool,
}

fn visit(node: &SyntaxNode, place: &Place, flow: &Flow, graphs: &mut Vec<ControlFlowGraph>) {
    let owner = owner_of(node, &place.owner);
    let mut calls = place.calls.entering(node);
    let lowered = match node.kind.as_str() {
        "function_declaration" => {
            calls = calls.binding(node);
            let global = child(node, "function_name").is_some_and(|name| calls.declares(&text(name)));
            let scope = if place.free && global && globals::is_visible(node) { globals::OWNER } else { &owner };
            function(node, scope, &calls, flow)
        }
        "initializer_declaration" => {
            calls = calls.binding(node);
            initializer(node, &owner, &calls, flow)
        }
        _ => None,
    };
    graphs.extend(lowered);
    let free = place.free && owner.is_empty() && !matches!(node.kind.as_str(), "function_declaration" | "extension_declaration");
    let inner = Place { owner, calls, free };
    node.children.iter().for_each(|c| visit(c, &inner, flow, graphs));
}

fn function(node: &SyntaxNode, scope: &str, calls: &Callable, flow: &Flow) -> Option<ControlFlowGraph> {
    let body = child(node, "function_body")?;
    let signature = child(node, "function_signature")?;
    let name = child(node, "function_name").map(text).unwrap_or_default();
    let parts = Parts { parameters: child(signature, PARAMETERS)?, block: child(body, CODE_BLOCK)?, calls };
    lower(scope, &name, node, &parts, flow)
}

fn initializer(node: &SyntaxNode, scope: &str, calls: &Callable, flow: &Flow) -> Option<ControlFlowGraph> {
    let body = child(node, "initializer_body")?;
    let parts = Parts { parameters: child(node, PARAMETERS)?, block: child(body, CODE_BLOCK)?, calls };
    lower(scope, "init", node, &parts, flow)
}

/// The parts of one body.
struct Parts<'a> {
    parameters: &'a SyntaxNode,
    block: &'a SyntaxNode,
    calls: &'a Callable,
}

fn lower(
    scope: &str,
    name: &str,
    owner: &SyntaxNode,
    parts: &Parts,
    flow: &Flow,
) -> Option<ControlFlowGraph> {
    let Parts { parameters, block, calls } = *parts;
    let list = child(parameters, "parameter_list").unwrap_or(parameters);
    let arity = children(list, "parameter").count();
    let prefix = if scope.is_empty() { String::new() } else { format!("{scope}#") };
    let graph = format!("{prefix}{name}({arity})");
    let mut found = Vec::new();
    nested(block, &mut found);
    let accesses = ScopedAccesses::new(&flow.scopes, owner.span, found, flow.write_ends.clone());
    let proven = proofs::Proofs::of(block, owner.span, &flow.proofs);
    let sites = SwiftFlowSites::new(types::local_types(Some(parameters), block), calls.clone(), Rc::clone(&flow.fields), proven);
    let entry = ScopedAccesses::parameters(&flow.scopes, &parameters.span);
    BodyLowering::new(Box::new(accesses), Box::new(sites)).lower(&graph, entry, block, owner.span)
}

/// The spans of the functions and types inside a body, which are bodies of their own.
fn nested(node: &SyntaxNode, found: &mut Vec<Span>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        found.push(node.span);
    } else {
        for c in &node.children {
            nested(c, found);
        }
    }
}

fn owner_of(node: &SyntaxNode, owner: &str) -> String {
    let written = if node.kind == "extension_declaration" {
        child(node, "type_identifier").map(text).unwrap_or_default()
    } else {
        node.children.iter().find(|c| TYPE_NAMES.contains(&c.kind.as_str())).map(text).unwrap_or_default()
    };
    match (written.is_empty(), owner.is_empty()) {
        (true, _) => owner.to_owned(),
        (false, true) => written,
        (false, false) => format!("{owner}.{written}"),
    }
}

/// The end of each binding and plain assignment, by the start of the name it writes, so a write
/// is ordered after the value it reads.
fn collect_write_ends(node: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    match node.kind.as_str() {
        "pattern_initializer" | "optional_binding_condition" => {
            pattern_names(child(node, "pattern"), node.span.end_offset(), ends);
        }
        "for_in_statement" => {
            if let Some(iterable) = child(node, "expression") {
                pattern_names(child(node, "pattern"), iterable.span.end_offset(), ends);
            }
        }
        "expression" => assigned_name(node, ends),
        _ => {}
    }
    for c in &node.children {
        collect_write_ends(c, ends);
    }
}

fn pattern_names(pattern: Option<&SyntaxNode>, end: usize, ends: &mut HashMap<usize, usize>) {
    let Some(pattern) = pattern else { return };
    if pattern.kind == "declaration_identifier" {
        ends.insert(pattern.span.start_offset(), end);
    }
    for c in &pattern.children {
        pattern_names(Some(c), end, ends);
    }
}

fn assigned_name(node: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    if let (Some(target), Some(operators)) = (child(node, "prefix_expression"), child(node, "binary_expressions"))
        && assigns_to(operators)
        && let Some(name) = plain_name(target)
    {
        ends.insert(name.span.start_offset(), node.span.end_offset());
    }
}
