//! The variable accesses of a statement, in the order the control-flow graph records them.

use super::super::syntax::{THREE_PARTS, first_of_kind, index_of_token, is_token};
use super::names::{NameAccesses, first_name, pattern_accesses};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::{
    AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses,
};

const NOTHING: [&str; 3] = ["global_stmt", "nonlocal_stmt", "pass_stmt"];

/// The place of a planned node: its kind and its span.
type Planned = (String, Span);

fn key(node: &SyntaxNode) -> Planned {
    (node.kind.to_string(), node.span)
}

/// Classifies the accesses of nodes and remembers where each name was first seen.
pub struct Accesses {
    tracked: bool,
    names: NameAccesses,
    planned: HashMap<Planned, Vec<VariableAccess>>,
    declarations: HashMap<String, Span>,
}

/// The accesses of a body, shared between the lowering and the graph builder.
#[derive(Clone)]
pub struct SharedAccesses(pub Rc<RefCell<Accesses>>);

impl SharedAccesses {
    pub fn new(excluded: HashSet<String>, tracked: bool) -> Self {
        Self(Rc::new(RefCell::new(Accesses {
            tracked,
            names: NameAccesses::new(excluded),
            planned: HashMap::new(),
            declarations: HashMap::new(),
        })))
    }

    /// Fixes the accesses `node` will report, as writes or as reads.
    pub fn plan(&self, node: &SyntaxNode, writes: bool) {
        let mut state = self.0.borrow_mut();
        let mut found = Vec::new();
        if writes {
            state.names.targets(node, &mut found);
        } else {
            state.names.reads(node, &mut found);
        }
        state.planned.insert(key(node), found);
    }

    /// A write and a read of `name` at `span`, when the name was declared in a tracked body.
    pub fn clean(&self, name: &str, span: Span) -> Vec<VariableAccess> {
        let state = self.0.borrow();
        match state.declarations.get(name) {
            Some(declaration) if state.tracked => vec![
                VariableAccess {
                    name: name.to_owned(),
                    kind: AccessKind::Write,
                    span,
                    declaration: *declaration,
                },
                VariableAccess {
                    name: name.to_owned(),
                    kind: AccessKind::Read,
                    span,
                    declaration: *declaration,
                },
            ],
            _ => Vec::new(),
        }
    }

    /// Remembers where each parameter was declared.
    pub fn declare(&self, parameters: &[VariableAccess]) {
        let mut state = self.0.borrow_mut();
        for parameter in parameters {
            state
                .declarations
                .entry(parameter.name.clone())
                .or_insert(parameter.span);
        }
    }
}

impl VariableAccesses for SharedAccesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let mut state = self.0.borrow_mut();
        if !state.tracked {
            return Vec::new();
        }
        let found = match state.planned.get(&key(node)) {
            Some(planned) => planned.clone(),
            None => classify_node(&state.names, node),
        };
        declared(&mut state.declarations, found)
    }
}

fn declared(
    declarations: &mut HashMap<String, Span>,
    found: Vec<VariableAccess>,
) -> Vec<VariableAccess> {
    found
        .into_iter()
        .map(|access| {
            let declaration = *declarations
                .entry(access.name.clone())
                .or_insert(access.span);
            VariableAccess {
                declaration,
                ..access
            }
        })
        .collect()
}

fn classify_node(names: &NameAccesses, node: &SyntaxNode) -> Vec<VariableAccess> {
    let mut out = Vec::new();
    if NOTHING.contains(&node.kind.as_str()) {
        return out;
    }
    if !classify(names, node, &mut out) {
        names.reads(node, &mut out);
    }
    out
}

fn classify(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) -> bool {
    match node.kind.as_str() {
        "expr_stmt" => expr_statement(names, node, out),
        "del_stmt" => {
            if let Some(last) = node.children.last() {
                names.declare(last, out);
            }
        }
        "import_name" | "import_from" => import_bindings(names, node, out),
        "funcdef" | "classdef" | "decorated" => definition(names, node, out),
        _ => return clause(names, node, out),
    }
    true
}

fn clause(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) -> bool {
    match node.kind.as_str() {
        "except_clause" => handler(names, node, out),
        "with_item" => with_item(names, node, out),
        "patterns" => pattern_accesses(names, node, out),
        _ => return false,
    }
    true
}

fn expr_statement(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    let parts = &node.children;
    match parts.get(1).map(|second| second.kind.as_str()) {
        Some("annassign") => annotated(names, &parts[0], &parts[1], out),
        Some("augassign") => {
            names.reads(&parts[0], out);
            names.targets(&parts[0], out);
            if let Some(value) = parts.get(2) {
                names.reads(value, out);
            }
        }
        _ => assignment(names, node, out),
    }
}

fn assignment(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    let parts = &node.children;
    let equals: Vec<usize> = (0..parts.len())
        .filter(|index| is_token(&parts[*index], "="))
        .collect();
    let Some(last) = equals.last() else {
        names.reads(node, out);
        return;
    };
    for child in &parts[last + 1..] {
        names.reads(child, out);
    }
    let mut start = 0;
    for equal in &equals {
        for child in &parts[start..*equal] {
            names.targets(child, out);
        }
        start = equal + 1;
    }
}

fn annotated(
    names: &NameAccesses,
    target: &SyntaxNode,
    annotation: &SyntaxNode,
    out: &mut Vec<VariableAccess>,
) {
    let parts = &annotation.children;
    let Some(equals) = index_of_token(parts, "=") else {
        names.declare(target, out);
        return;
    };
    for value in &parts[equals + 1..] {
        names.reads(value, out);
    }
    names.targets(target, out);
}

fn definition(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    if node.kind == "decorated" {
        let wrapped = first_of_kind(node, "funcdef").or_else(|| first_of_kind(node, "classdef"));
        if let Some(wrapped) = wrapped {
            definition(names, wrapped, out);
        }
    } else if let Some(name) = first_name(node) {
        names.add(name, AccessKind::Write, out);
    }
}

fn handler(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    let parts = &node.children;
    let alias = index_of_token(parts, "as").map_or(0, |at| at + 1);
    let has_alias = alias > 0;
    for (index, part) in parts.iter().enumerate() {
        if has_alias && index == alias {
            names.add(part, AccessKind::Write, out);
        } else if index != alias {
            names.reads(part, out);
        }
    }
}

fn with_item(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    let parts = &node.children;
    if let Some(first) = parts.first() {
        names.reads(first, out);
    }
    if parts.len() == THREE_PARTS {
        names.targets(&parts[2], out);
    }
}

fn import_bindings(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    if node.kind == "import_as_name" || node.kind == "dotted_as_name" {
        bind(names, node, out);
        return;
    }
    for child in &node.children {
        import_bindings(names, child, out);
    }
}

fn bind(names: &NameAccesses, alias: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    let parts = &alias.children;
    if let Some(at) = index_of_token(parts, "as") {
        if let Some(bound) = parts.get(at + 1) {
            names.add(bound, AccessKind::Write, out);
        }
        return;
    }
    if let Some(found) = first_name(alias) {
        names.add(found, AccessKind::Write, out);
    }
}
