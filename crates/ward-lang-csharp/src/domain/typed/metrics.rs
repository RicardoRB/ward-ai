//! The rules on code metrics, computed from the syntax tree: class coupling
//! (`excessive-class-coupling`) and the maintainability index (`unmaintainable-code`).
//!
//! Class coupling counts the distinct types a type or a member names in its type syntax: declared
//! types, `new`, casts, `typeof` and type arguments. Keyword types such as `int` and `string`, the
//! type itself, its nested types and its type parameters are left out. A type that is only used as
//! the receiver of a static call is not named in type syntax and is not counted, so the count never
//! exceeds the true one and a report is always right.
//!
//! The maintainability index of a method or constructor is
//! `max(0, (171 - 5.2 ln(V) - 0.23 C - 16.2 ln(L)) * 100 / 171)`, where `V` is the Halstead volume of
//! its tokens (every identifier and literal is an operand, every other token an operator), `C` its
//! cyclomatic complexity and `L` the number of lines that hold code.

use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("excessive-class-coupling", excessive_coupling),
    ("unmaintainable-code", unmaintainable),
];

/// The terms of the maintainability index: its base and the weights of the Halstead volume, the cyclomatic
/// complexity and the number of lines.
const INDEX_BASE: f64 = 171.0;
const VOLUME_WEIGHT: f64 = 5.2;
const COMPLEXITY_WEIGHT: f64 = 0.23;
const LINES_WEIGHT: f64 = 16.2;

/// A type or a member is coupled with too many types above this many.
const MAX_TYPE_COUPLING: usize = 95;
const MAX_MEMBER_COUPLING: usize = 40;
/// A method or constructor is unmaintainable below this index.
const MIN_MAINTAINABILITY: f64 = 10.0;
/// The kinds of node that add a decision to a method.
const DECISIONS: [&str; 7] = ["if_statement", "while_statement", "do_statement", "for_statement", "foreach_statement", "specific_catch_clause", "switch_label"];
const DECISION_TOKENS: [&str; 3] = ["&&", "||", "??"];

pub(crate) fn excessive_coupling(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root) {
        let skip = skipped_names(&decl);
        if coupling(decl.node, &skip) > MAX_TYPE_COUPLING {
            found.push(decl.name_span());
        }
        found.extend(decl.members.iter().filter(|m| coupling(m.body, &skip) > MAX_MEMBER_COUPLING).map(member_span));
    }
    found
}

fn member_span(member: &Member<'_>) -> Span {
    child(member.body, "member_name").map_or(member.body.span, |name| name.span)
}

/// The names that are not coupling: the type, the types nested in it and the type parameters.
fn skipped_names(decl: &TypeDecl<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::from([decl.name.clone()]);
    declared_names(decl.node, &mut names);
    names
}

fn declared_names(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    match node.kind.as_str() {
        "type_parameter_declaration" => {
            names.insert(text(child(node, "type_parameter").unwrap_or(node)));
        }
        "class_declaration" | "struct_declaration" | "union_declaration" | "record_declaration" | "interface_declaration" | "enum_declaration" | "delegate_declaration" => {
            names.insert(name_text(node));
        }
        _ => {}
    }
    node.children.iter().for_each(|c| declared_names(c, names));
}

/// How many distinct types the tree names in type syntax, outside `skip`.
fn coupling(node: &SyntaxNode, skip: &BTreeSet<String>) -> usize {
    let mut names = BTreeSet::new();
    named_types(node, &mut names);
    names.difference(skip).filter(|name| !skip.contains(name.rsplit('.').next().unwrap_or_default())).count()
}

fn named_types(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    if node.kind == "namespace_or_type_name" && node.children.iter().any(|c| c.kind == "identifier") {
        let own: Vec<String> = children(node, "identifier").map(text).collect();
        names.insert(own.join("."));
    }
    node.children.iter().for_each(|c| named_types(c, names));
}

pub(crate) fn unmaintainable(root: &SyntaxNode) -> Vec<Span> {
    let methods = type_declarations(root).into_iter().flat_map(|decl| decl.members.into_iter());
    methods.filter(|m| matches!(m.body.kind.as_str(), "method_declaration" | "constructor_declaration") && maintainability(m.body) < MIN_MAINTAINABILITY).map(|m| member_span(&m)).collect()
}

/// The maintainability index of a method or constructor, between 0 and 100.
fn maintainability(body: &SyntaxNode) -> f64 {
    let mut tokens = Tokens::default();
    tokens.read(body);
    let complexity = 1.0 + decisions(body) as f64;
    let raw = INDEX_BASE
        - VOLUME_WEIGHT * tokens.volume().max(1.0).ln()
        - COMPLEXITY_WEIGHT * complexity
        - LINES_WEIGHT * (tokens.lines.len().max(1) as f64).ln();
    (raw * 100.0 / INDEX_BASE).max(0.0)
}

fn decisions(node: &SyntaxNode) -> usize {
    let conditional = node.kind == "conditional_expression" && node.children.iter().any(|c| c.children.is_empty() && token_text(c) == "?");
    let own = usize::from(DECISIONS.contains(&node.kind.as_str()) || conditional) + usize::from(node.children.is_empty() && DECISION_TOKENS.contains(&token_text(node)));
    own + node.children.iter().map(decisions).sum::<usize>()
}

fn token_text(leaf: &SyntaxNode) -> &str {
    leaf.fields.get("text").map_or("", String::as_str)
}

/// The tokens of a member: what Halstead's volume counts.
#[derive(Default)]
struct Tokens {
    operators: usize,
    operands: usize,
    distinct_operators: BTreeSet<String>,
    distinct_operands: BTreeSet<String>,
    lines: BTreeSet<usize>,
}

impl Tokens {
    fn read(&mut self, node: &SyntaxNode) {
        if !node.children.is_empty() {
            return node.children.iter().for_each(|c| self.read(c));
        }
        let word = token_text(node).to_owned();
        self.lines.insert(node.span.start_line());
        if node.kind.contains("Identifier") || node.kind.contains("Literal") {
            self.operands += 1;
            self.distinct_operands.insert(word);
        } else {
            self.operators += 1;
            self.distinct_operators.insert(word);
        }
    }

    fn volume(&self) -> f64 {
        let length = (self.operators + self.operands) as f64;
        let vocabulary = (self.distinct_operators.len() + self.distinct_operands.len()) as f64;
        length * vocabulary.max(1.0).log2()
    }
}
