//! Lowers every function and initializer of a Swift file into a control-flow graph named
//! `Type#name(arity)`, as `SwiftControlFlow` does. A closure is part of the statement that holds it.
//! The variable accesses come from the file's scope analysis, and the calls and member reads and
//! writes of each statement are recorded as flow sites.

mod blocks;
mod lowering;
mod sites;
mod syntax;
mod types;

use crate::domain::scopes::SwiftScopes;
use crate::domain::scopes::expressions::{assigns_to, plain_name};
use ward_analysis_engine::domain::flow::ScopedAccesses;
use lowering::BodyLowering;
use sites::SwiftFlowSites;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use syntax::{OTHER_BODIES, child, children, text};
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ScopeAnalysis};
use ward_analysis_api::domain::scope::UnitScopes;

const PARAMETERS: &str = "parameter_clause";
const CODE_BLOCK: &str = "code_block";
const TYPE_NAMES: [&str; 4] = ["class_name", "struct_name", "enum_name", "protocol_name"];

/// The control-flow lowering of Swift files.
#[derive(Debug, Default, Clone, Copy)]
pub struct SwiftControlFlow;

/// What every body of the file shares.
struct Flow {
    scopes: Arc<UnitScopes>,
    write_ends: HashMap<usize, usize>,
}

impl ControlFlowLowering for SwiftControlFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        let none = |_: &BTreeSet<String>| BTreeSet::new();
        let mut write_ends = HashMap::new();
        collect_write_ends(tree, &mut write_ends);
        let flow = Flow { scopes: SwiftScopes::new(Arc::new(none)).analyze(unit, tree), write_ends };
        let mut graphs = Vec::new();
        visit(tree, "", &flow, &mut graphs);
        ControlFlowResult { graphs, failures: Vec::new() }
    }
}

fn visit(node: &SyntaxNode, owner: &str, flow: &Flow, graphs: &mut Vec<ControlFlowGraph>) {
    let scope = owner_of(node, owner);
    let lowered = match node.kind.as_str() {
        "function_declaration" => function(node, &scope, flow),
        "initializer_declaration" => initializer(node, &scope, flow),
        _ => None,
    };
    graphs.extend(lowered);
    for c in &node.children {
        visit(c, &scope, flow, graphs);
    }
}

fn function(node: &SyntaxNode, scope: &str, flow: &Flow) -> Option<ControlFlowGraph> {
    let body = child(node, "function_body")?;
    let signature = child(node, "function_signature")?;
    let name = child(node, "function_name").map(text).unwrap_or_default();
    lower(scope, &name, node, child(signature, PARAMETERS)?, child(body, CODE_BLOCK)?, flow)
}

fn initializer(node: &SyntaxNode, scope: &str, flow: &Flow) -> Option<ControlFlowGraph> {
    let body = child(node, "initializer_body")?;
    lower(scope, "init", node, child(node, PARAMETERS)?, child(body, CODE_BLOCK)?, flow)
}

fn lower(
    scope: &str,
    name: &str,
    owner: &SyntaxNode,
    parameters: &SyntaxNode,
    block: &SyntaxNode,
    flow: &Flow,
) -> Option<ControlFlowGraph> {
    let list = child(parameters, "parameter_list").unwrap_or(parameters);
    let arity = children(list, "parameter").count();
    let prefix = if scope.is_empty() { String::new() } else { format!("{scope}#") };
    let graph = format!("{prefix}{name}({arity})");
    let mut found = Vec::new();
    nested(block, &mut found);
    let accesses = ScopedAccesses::new(&flow.scopes, owner.span, found, flow.write_ends.clone());
    let sites = SwiftFlowSites::new(types::local_types(Some(parameters), block));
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
