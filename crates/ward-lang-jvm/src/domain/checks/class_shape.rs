//! Class-level shape checks: case-only method names, class loaders and entry-reusing iterators.
use super::jnodes::{field_names, members_of, name, type_text};
use super::junit_serial::superclass;
use super::members;
use ward_analysis_api::domain::ir::SyntaxNode;
use super::support::{FindBoxed, Hit};
use super::field_scan::regex;
use ward_analysis_engine::domain::check::{text, visits};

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

fn methods(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    super::jnodes::methods_of(class)
}

fn case_confusion(class: &SyntaxNode) -> Vec<Hit> {
    let mut seen: Vec<String> = Vec::new();
    let mut hits = Vec::new();
    for method in methods(class) {
        let method_name = name(method);
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&method_name) && *s != method_name) {
            hits.push(Hit::at(method.span));
        }
        seen.push(method_name);
    }
    hits
}

fn simple(written: &str) -> &str {
    let bare = written.split('<').next().unwrap_or(written);
    bare.rsplit('.').next().unwrap_or(bare)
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
    for member in members_of(class).into_iter().filter(|m| m.node.kind == members::FIELD) {
        let is_final = member.holder.children.iter().any(|c| c.kind == "modifier" && text(c) == "final");
        if type_text(member.node).contains("Entry") && !is_final {
            shared.extend(field_names(member.node));
        }
    }
    shared
}

fn entry_reuse(class: &SyntaxNode) -> Vec<Hit> {
    let written = text(class);
    let header = written.split('{').next().unwrap_or("");
    let iterator = regex("^.*implements.*Iterator<.*Entry.*$");
    if !iterator.is_whole_match(header) {
        return Vec::new();
    }
    let shared = shared_entries(class);
    let returns = regex("return(?:this\\.)?(\\w+);");
    methods(class)
        .into_iter()
        .filter(|m| name(m) == "next")
        .filter(|m| {
            returns.captures_all(&text(m)).iter().any(|found| shared.iter().any(|s| s == found.text(1)))
        })
        .map(|m| Hit::at(m.span))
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
