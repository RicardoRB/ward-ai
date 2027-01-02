//! A public or protected field that is dereferenced but never written with a non-null value.
//!
//! A name written anywhere in the project counts as written for every field of that name, and an
//! annotated field is left alone, since a framework may set it. Inside the declaring class the
//! field is found through its scope; elsewhere only the qualified form `object.field.member` is
//! read, so an inherited field used by simple name in a subclass is never reported.
use crate::domain::checks::field_accesses::{FieldAccesses, Use};
use crate::domain::checks::jnodes::{field_names, kid};
use crate::domain::checks::members::{self, FIELD};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{ProjectCheck, leaves, text, visits};
use ward_analysis_engine::domain::rule::ProjectMatch;

const PRIMITIVES: [&str; 8] = [
    "int", "long", "short", "byte", "char", "boolean", "float", "double",
];
const STEPS: [&str; 2] = ["++", "--"];
const NOT_ASSIGNMENTS: [&str; 4] = ["==", "!=", "<=", ">="];
const DOT: &str = ".";
const THIS: &str = "this";

/// The check of the rule `unwritten-public-field`; `{value}` in the message is the field name.
pub struct UnwrittenPublicField {
    message: String,
}

impl UnwrittenPublicField {
    /// The check with the message of the rule.
    #[must_use]
    pub fn new(message: String) -> Self {
        Self { message }
    }
}

/// The matches found so far, each place once, in the order found.
#[derive(Default)]
struct Found {
    seen: BTreeSet<(String, usize, usize)>,
    matches: Vec<ProjectMatch>,
}

impl Found {
    fn add(&mut self, path: &str, node: &SyntaxNode, name: &str, message: &str) {
        let key = (
            path.to_owned(),
            node.span.start_line(),
            node.span.start_column(),
        );
        if self.seen.insert(key) {
            self.matches.push(ProjectMatch {
                path: path.to_owned(),
                span: Some(node.span),
                message: message.replace("{value}", name),
            });
        }
    }
}

impl ProjectCheck for UnwrittenPublicField {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let tokens: BTreeMap<&String, Vec<&SyntaxNode>> =
            trees.iter().map(|(path, tree)| (path, leaves(tree))).collect();
        let written: BTreeSet<String> = tokens
            .values()
            .flat_map(|list| written_names(list))
            .collect();
        let mut candidates = BTreeSet::new();
        let mut found = Found::default();
        for (path, tree) in trees {
            self.declared(path, tree, &written, &mut candidates, &mut found);
        }
        for (path, list) in &tokens {
            self.qualified(path, list, &candidates, &mut found);
        }
        found.matches
    }
}

impl UnwrittenPublicField {
    /// The candidate fields of the file and the uses of them inside their own class.
    fn declared(
        &self,
        path: &str,
        tree: &SyntaxNode,
        written: &BTreeSet<String>,
        candidates: &mut BTreeSet<String>,
        found: &mut Found,
    ) {
        for visit in visits(tree, &|kind| kind == "classDeclaration") {
            let accesses = FieldAccesses::of(visit.node);
            for name in candidate_names(visit.node) {
                if written.contains(&name) {
                    continue;
                }
                for access in accesses.accesses_to(&name) {
                    if access.dereferenced && access.usage == Use::Read {
                        found.add(path, access.node, &name, &self.message);
                    }
                }
                candidates.insert(name);
            }
        }
    }

    /// The reads of the form `object.field.member` of a candidate in the tokens of a file.
    fn qualified(
        &self,
        path: &str,
        tokens: &[&SyntaxNode],
        candidates: &BTreeSet<String>,
        found: &mut Found,
    ) {
        for index in 2..tokens.len().saturating_sub(2) {
            let name = leaf(tokens, index);
            let selected = candidates.contains(&name)
                && leaf(tokens, index - 1) == DOT
                && leaf(tokens, index - 2) != THIS
                && leaf(tokens, index + 1) == DOT;
            if selected {
                found.add(path, tokens[index], &name, &self.message);
            }
        }
    }
}

/// The names of the public or protected, non-primitive, unannotated fields of a class.
fn candidate_names(class: &SyntaxNode) -> Vec<String> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for member in members::members(body) {
        let Some(field) = members::declaration(member).filter(|d| d.kind == FIELD) else {
            continue;
        };
        if is_visible(member) && is_reference(field) && !is_annotated(member) {
            names.extend(field_names(field));
        }
    }
    names
}

fn is_visible(member: &SyntaxNode) -> bool {
    member
        .children
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier"))
        .any(|c| matches!(text(c).as_str(), "public" | "protected"))
}

fn is_reference(field: &SyntaxNode) -> bool {
    kid(field, "typeType").is_some_and(|ty| !PRIMITIVES.contains(&text(ty).as_str()))
}

fn is_annotated(member: &SyntaxNode) -> bool {
    member.children.iter().any(|c| text(c).starts_with('@'))
}

/// The names that some statement of the tokens assigns a non-null value to or updates.
fn written_names(tokens: &[&SyntaxNode]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for index in 0..tokens.len() {
        let next = leaf(tokens, index + 1);
        let before = index.checked_sub(1).map(|i| leaf(tokens, i));
        let update = STEPS.contains(&next.as_str())
            || before.is_some_and(|b| STEPS.contains(&b.as_str()));
        let plain = next == "=" && leaf(tokens, index + 2) != "null";
        let compound = next.len() > 1 && next.ends_with('=') && !NOT_ASSIGNMENTS.contains(&next.as_str());
        if update || plain || compound {
            names.insert(leaf(tokens, index));
        }
    }
    names
}

fn leaf(tokens: &[&SyntaxNode], index: usize) -> String {
    tokens.get(index).map(|t| text(t)).unwrap_or_default()
}
