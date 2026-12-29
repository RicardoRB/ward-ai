//! Tells whether an operand is the length of a value: a `len(..)` call, a walrus of one, or a
//! local variable that only ever holds one.
//!
//! A local holds a length when the function it is compared in binds its name in exactly one
//! place of its whole subtree, and that place is `name = len(..)`, `name: T = len(..)` or
//! `name := len(..)` in the function's own scope. Whatever else may bind the name counts.
use super::helpers::{is_token, spells, unwrap_any};
use crate::domain::syntax::{is_bracketed, plain_name};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const WALRUS_PARTS: usize = 3;
const CALL_PARTS: usize = 2;
const ANNOTATED_WITH_VALUE_PARTS: usize = 4;
const WITH_TARGET: usize = 2;
const DEFINITION_NAME: usize = 1;

/// Whether `operand`, whose ancestors are `ancestors`, is the length of a value.
pub(super) fn is_length(operand: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    length_call(operand) || walrus_of_length(operand) || local_length(operand, ancestors)
}

fn length_call(operand: &SyntaxNode) -> bool {
    let chain = unwrap_any(operand);
    chain.kind == "atom_expr"
        && chain.children.len() == CALL_PARTS
        && spells(&chain.children[0], "len")
        && chain.children[1].kind == "trailer"
        && chain.children[1].children.first().is_some_and(|open| is_token(open, "("))
}

/// `(size := len(rv))`.
fn walrus_of_length(operand: &SyntaxNode) -> bool {
    let atom = unwrap_any(operand);
    if !is_bracketed(atom) || !is_token(&atom.children[0], "(") {
        return false;
    }
    let inner = unwrap_any(&atom.children[1]);
    let walrus = inner.kind == "namedexpr_test" && inner.children.len() == WALRUS_PARTS;
    walrus && length_call(&inner.children[WALRUS_PARTS - 1])
}

/// A bare name compared in a function that binds it once, to a length.
fn local_length(operand: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(name) = plain_name(operand) else {
        return false;
    };
    let scope = ancestors
        .iter()
        .rev()
        .find(|node| matches!(node.kind.as_str(), "funcdef" | "classdef"));
    let Some(function) = scope.filter(|node| node.kind == "funcdef") else {
        return false;
    };
    let mut search = Search { word: text(name), sites: Vec::new() };
    for (index, part) in function.children.iter().enumerate() {
        if index != DEFINITION_NAME {
            search.visit(part, true);
        }
    }
    search.sites == [true]
}

/// The places that bind one name: for each, whether it is an own-scope assignment of a length.
struct Search {
    word: String,
    sites: Vec<bool>,
}

impl Search {
    fn visit(&mut self, node: &SyntaxNode, own: bool) {
        self.record(node, own);
        let nested = matches!(node.kind.as_str(), "funcdef" | "classdef" | "lambdef" | "lambdef_nocond");
        for child in &node.children {
            self.visit(child, own && !nested);
        }
    }

    fn record(&mut self, node: &SyntaxNode, own: bool) {
        let parts = &node.children;
        match node.kind.as_str() {
            "expr_stmt" => self.assignment(parts, own),
            "namedexpr_test" if parts.len() == WALRUS_PARTS => self.single(&parts[0], &parts[2], own),
            "for_stmt" | "comp_for" => self.loop_target(parts),
            "with_item" => self.targets(parts.get(WITH_TARGET)),
            "except_clause" | "global_stmt" | "nonlocal_stmt" | "pattern_capture_target" => self.names(parts),
            "tfpdef" | "vfpdef" | "typeparam" => self.targets(parts.iter().find(|part| part.kind == "name")),
            "funcdef" | "classdef" | "type_stmt" => self.targets(parts.get(DEFINITION_NAME)),
            "dotted_as_name" => self.imported_module(parts),
            "import_as_name" => self.targets(parts.iter().rfind(|part| part.kind == "name")),
            _ => {}
        }
    }

    fn assignment(&mut self, parts: &[SyntaxNode], own: bool) {
        match parts {
            [] | [_] => {}
            [target, annotation, ..] if annotation.kind == "annassign" => {
                if annotation.children.len() == ANNOTATED_WITH_VALUE_PARTS {
                    self.single(target, &annotation.children[ANNOTATED_WITH_VALUE_PARTS - 1], own);
                }
            }
            [target, operator, _] if operator.kind == "augassign" => self.targets(Some(target)),
            [targets @ .., value] => {
                for target in targets.iter().step_by(2) {
                    self.single(target, value, own);
                }
            }
        }
    }

    /// A target that takes the whole value: the name itself is the one site that may hold a length.
    fn single(&mut self, target: &SyntaxNode, value: &SyntaxNode, own: bool) {
        match plain_name(target) {
            Some(name) if spells(name, &self.word) => self.sites.push(own && length_call(value)),
            Some(_) => {}
            None => self.targets(Some(target)),
        }
    }

    fn loop_target(&mut self, parts: &[SyntaxNode]) {
        let target = parts
            .iter()
            .position(|part| is_token(part, "in"))
            .and_then(|at| at.checked_sub(1));
        self.targets(target.map(|at| &parts[at]));
    }

    fn imported_module(&mut self, parts: &[SyntaxNode]) {
        let alias = parts.iter().find(|part| part.kind == "name");
        let first = || parts.first()?.children.iter().find(|part| part.kind == "name");
        self.targets(alias.or_else(first));
    }

    fn names(&mut self, parts: &[SyntaxNode]) {
        for name in parts.iter().filter(|part| part.kind == "name") {
            self.targets(Some(name));
        }
    }

    /// A binding that never holds only a length, when the target names the word.
    fn targets(&mut self, target: Option<&SyntaxNode>) {
        if target.is_some_and(|target| self.binds(target)) {
            self.sites.push(false);
        }
    }

    /// Whether assigning to `target` binds the word: attributes and subscripts bind nothing.
    fn binds(&self, target: &SyntaxNode) -> bool {
        match target.kind.as_str() {
            "name" => spells(target, &self.word),
            "atom_expr" if target.children.len() > 1 => false,
            _ => target.children.iter().any(|child| self.binds(child)),
        }
    }
}
