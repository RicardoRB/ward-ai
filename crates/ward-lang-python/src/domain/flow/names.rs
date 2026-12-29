//! Which names an expression reads and which a target writes.

use crate::domain::syntax::CONDITIONAL_EXPRESSION_PARTS;
use super::super::fstring::{is_f_string, names as fstring_names};
use super::super::spans::within;
use super::super::syntax::{THREE_PARTS, children, first_of_kind, first_text, is_token, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{AccessKind, SyntaxNode, VariableAccess};

/// The children of `a if c else b` that hold the condition, the value and the alternative.
const CONDITION_PART: usize = 2;
const THEN_PART: usize = 0;
const ELSE_PART: usize = 4;

const OTHER_SCOPE: [&str; 7] = [
    "funcdef",
    "classdef",
    "decorated",
    "lambdef",
    "lambdef_nocond",
    "comp_for",
    "comp_if",
];
const NOTHING: [&str; 3] = ["global_stmt", "nonlocal_stmt", "pass_stmt"];

fn is_conditional(node: &SyntaxNode) -> bool {
    node.children.len() == CONDITIONAL_EXPRESSION_PARTS
        && is_token(&node.children[1], "if")
        && is_token(&node.children[3], "else")
}

/// Reads the names of expressions, leaving out the excluded ones.
pub struct NameAccesses {
    excluded: HashSet<String>,
}

/// Reading names, including those in strings and comprehensions.
impl NameAccesses {
    pub fn new(excluded: HashSet<String>) -> Self {
        Self { excluded }
    }

    pub fn reads(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        match node.kind.as_str() {
            "name" => self.add(node, AccessKind::Read, out),
            "STRING" => self.string_reads(node, out),
            _ if is_comprehension(node) => self.comprehension(node, out),
            "namedexpr_test" => self.walrus(node, out),
            "test" if is_conditional(node) => {
                // `a if c else b` evaluates the condition first.
                for at in [CONDITION_PART, THEN_PART, ELSE_PART] {
                    self.reads(&node.children[at], out);
                }
            }
            "trailer" => self.trailer(node, out),
            "argument" => self.keyword_argument(node, out),
            kind if !OTHER_SCOPE.contains(&kind) && !NOTHING.contains(&kind) => {
                for child in &node.children {
                    self.reads(child, out);
                }
            }
            _ => {}
        }
    }

    fn string_reads(&self, token: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        let word = text(token);
        if !is_f_string(word) {
            return;
        }
        let characters: Vec<char> = word.chars().collect();
        for used in fstring_names(&characters) {
            if !self.excluded.contains(&used.name) {
                let span = within(&token.span, &characters, used.from, used.to);
                out.push(VariableAccess {
                    name: used.name.into(),
                    kind: AccessKind::Read,
                    span,
                    declaration: span,
                });
            }
        }
    }

    fn walrus(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        let parts = &node.children;
        if parts.len() == THREE_PARTS && is_token(&parts[1], ":=") {
            self.reads(&parts[2], out);
            self.write_names(&parts[0], out);
        } else {
            for child in parts {
                self.reads(child, out);
            }
        }
    }

    fn trailer(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        if first_text(node) == "." {
            return;
        }
        for child in &node.children {
            self.reads(child, out);
        }
    }

    fn keyword_argument(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        let parts = &node.children;
        if parts.len() == THREE_PARTS && is_token(&parts[1], "=") {
            self.reads(&parts[2], out);
        } else {
            for child in parts {
                self.reads(child, out);
            }
        }
    }

    fn comprehension(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        let mut bound = Vec::new();
        let mut elements = Vec::new();
        if let Some(first) = children(node, "comp_for").first() {
            self.clause_targets(first, &mut bound);
            self.clause_walruses(first, &mut elements);
        }
        for child in node
            .children
            .iter()
            .filter(|child| child.kind != "comp_for")
        {
            self.reads(child, &mut elements);
        }
        out.extend(
            elements
                .into_iter()
                .filter(|read| bound.iter().all(|target| target.name != read.name)),
        );
    }

    /// The names a walrus binds in the iterables and conditions of the clauses of a comprehension;
    /// they belong to the scope around it (PEP 572) and are bound before its element is read.
    fn clause_walruses(&self, clause: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        let target = (clause.kind == "comp_for")
            .then(|| clause.children.iter().position(|part| text(part) == "for"))
            .flatten()
            .map(|at| at + 1);
        for (index, part) in clause.children.iter().enumerate() {
            if part.kind == "comp_iter" {
                for inner in &part.children {
                    self.clause_walruses(inner, out);
                }
            } else if Some(index) != target {
                let mut found = Vec::new();
                self.reads(part, &mut found);
                out.extend(found.into_iter().filter(|access| access.kind == AccessKind::Write));
            }
        }
    }
}

/// Names that statements write or declare.
impl NameAccesses {
    pub fn targets(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        if !has_trailer(node) {
            self.write_names(node, out);
        } else if node.kind == "trailer" || !children(node, "trailer").is_empty() {
            self.reads(node, out);
        } else {
            // a tuple, list or starred target: `before, self.last = ...` binds `before`
            for child in &node.children {
                self.targets(child, out);
            }
        }
    }

    pub fn declare(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        if has_trailer(node) {
            self.reads(node, out);
            return;
        }
        let mut found = Vec::new();
        collect_names(node, &mut found);
        for name in found {
            self.add(name, AccessKind::Declare, out);
        }
    }

    pub fn write_names(&self, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        if node.kind == "name" {
            self.add(node, AccessKind::Write, out);
        } else if !OTHER_SCOPE.contains(&node.kind.as_str()) {
            for child in &node.children {
                self.write_names(child, out);
            }
        }
    }

    pub fn add(&self, name: &SyntaxNode, kind: AccessKind, out: &mut Vec<VariableAccess>) {
        let word = first_text(name);
        if !self.excluded.contains(&word) {
            out.push(VariableAccess {
                name: word.into(),
                kind,
                span: name.span,
                declaration: name.span,
            });
        }
    }

    fn clause_targets(&self, clause: &SyntaxNode, out: &mut Vec<VariableAccess>) {
        let parts = &clause.children;
        let target = parts
            .iter()
            .position(|part| text(part) == "for")
            .map_or(0, |at| at + 1);
        if clause.kind == "comp_for"
            && target > 0
            && let Some(part) = parts.get(target)
        {
            self.write_names(part, out);
        }
        for part in parts.iter().filter(|part| part.kind == "comp_iter") {
            if let Some(first) = part.children.first() {
                self.clause_targets(first, out);
            }
        }
    }
}

fn is_comprehension(node: &SyntaxNode) -> bool {
    !children(node, "comp_for").is_empty()
}

fn has_trailer(node: &SyntaxNode) -> bool {
    if OTHER_SCOPE.contains(&node.kind.as_str()) {
        return false;
    }
    node.kind == "trailer" || node.children.iter().any(has_trailer)
}

fn collect_names<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == "name" {
        found.push(node);
        return;
    }
    for child in &node.children {
        collect_names(child, found);
    }
}

/// The names a `match` pattern reads and captures.
pub fn pattern_accesses(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    match node.kind.as_str() {
        "pattern_capture_target" => names.write_names(node, out),
        "attr" => read_head(names, node, out),
        "keyword_pattern" => {
            if let Some(value) = node.children.get(2) {
                pattern_accesses(names, value, out);
            }
        }
        "class_pattern" => class_pattern(names, node, out),
        _ => {
            for child in &node.children {
                pattern_accesses(names, child, out);
            }
        }
    }
}

fn class_pattern(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    if let Some(head) = node.children.first() {
        read_head(names, head, out);
    }
    for child in node.children.iter().skip(1) {
        pattern_accesses(names, child, out);
    }
}

fn read_head(names: &NameAccesses, node: &SyntaxNode, out: &mut Vec<VariableAccess>) {
    let mut head = node;
    while head.kind != "name" && !head.children.is_empty() {
        head = &head.children[0];
    }
    if head.kind == "name" {
        names.add(head, AccessKind::Read, out);
    }
}

/// The first name node under `node`, as `PythonSyntax.firstOfKind(node, "name")`.
pub fn first_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    first_of_kind(node, "name")
}
