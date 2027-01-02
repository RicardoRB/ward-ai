//! Classes of a shape that a mode looks for.
use crate::domain::checks::node_readers::{simple, methods};
use crate::domain::checks::concurrency::field_scan::regex;
use crate::domain::checks::jnodes::{field_names, members_of, name, type_text};
use crate::domain::checks::supertypes::superclass;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

/// What a class is checked for.
#[derive(Clone, Copy)]
pub enum Mode {
    CaseConfusion,
    ClassLoaderPermissions,
    EntryReuse,
}

impl Mode {
    /// The mode a rule names, `None` for an unknown one.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "case-confusion" => Some(Self::CaseConfusion),
            "class-loader-permissions" => Some(Self::ClassLoaderPermissions),
            "entry-reuse" => Some(Self::EntryReuse),
            _ => None,
        }
    }
}

const LOADERS: [&str; 3] = ["ClassLoader", "SecureClassLoader", "URLClassLoader"];

fn case_confusion(class: &SyntaxNode) -> Vec<Hit> {
    let mut seen: Vec<String> = Vec::new();
    let mut hits = Vec::new();
    for method in methods(class) {
        let method_name = name(method);
        if seen
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&method_name) && *s != method_name)
        {
            hits.push(Hit::at(method.span));
        }
        seen.push(method_name);
    }
    hits
}

fn permissions(class: &SyntaxNode) -> Vec<Hit> {
    let loader = superclass(class).is_some_and(|s| LOADERS.contains(&simple(&s)));
    if !loader {
        return Vec::new();
    }
    methods(class)
        .into_iter()
        .filter(|m| name(m) == "getPermissions" && !text(m).contains("super.getPermissions("))
        .map(|m| Hit::at(m.span))
        .collect()
}

fn shared_entries(class: &SyntaxNode) -> Vec<String> {
    let mut shared = Vec::new();
    for member in members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::FIELD)
    {
        let is_final = member
            .holder
            .children
            .iter()
            .any(|c| c.kind == "modifier" && text(c) == "final");
        if type_text(member.node).contains("Entry") && !is_final {
            shared.extend(field_names(member.node));
        }
    }
    shared
}

/// The header of a class that implements an iterator of entries.
static ENTRY_ITERATOR: LazyLock<Builtin> =
    LazyLock::new(|| regex("^.*implements.*Iterator<.*Entry.*$"));

/// A plain or `this.`-qualified name.
static OWN_NAME: LazyLock<Builtin> = LazyLock::new(|| regex("^(?:this\\.)?(\\w+)$"));

fn entry_reuse(class: &SyntaxNode) -> Vec<Hit> {
    let written = text(class);
    let header = written.split('{').next().unwrap_or("");
    if !ENTRY_ITERATOR.is_whole_match(header) {
        return Vec::new();
    }
    let shared = shared_entries(class);
    methods(class)
        .into_iter()
        .filter(|m| name(m) == "next")
        .filter(|m| returned_names(m, &OWN_NAME).iter().any(|r| shared.contains(r)))
        .map(|m| Hit::at(m.span))
        .collect()
}

/// The plain or `this.`-qualified names that return statements of `method` give back; a `return` inside a
/// string literal is a token of its own kind, not a statement.
fn returned_names(method: &SyntaxNode, plain: &Builtin) -> Vec<String> {
    all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "statement" && n.children.first().is_some_and(|c| c.kind == "'return'"))
        .filter_map(|n| n.children.get(1))
        .filter_map(|value| plain.captures(&text(value)).map(|found| found.text(1).to_owned()))
        .collect()
}

/// A class that matches the shape the mode looks for.
pub fn class_shape(mode: Mode) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|visit| match mode {
                Mode::CaseConfusion => case_confusion(visit.node),
                Mode::ClassLoaderPermissions => permissions(visit.node),
                Mode::EntryReuse => entry_reuse(visit.node),
            })
            .collect()
    })
}
