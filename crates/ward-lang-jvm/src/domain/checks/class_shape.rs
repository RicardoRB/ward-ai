//! Class-level shape checks: case-only method names, class loaders and entry-reusing iterators.
use super::declared_types::declared_type;
use crate::domain::checks::concurrency::field_scan::regex;
use super::jnodes::{field_names, members_of, name, type_text};
use crate::domain::checks::tests::junit_serial::superclass;
use super::members;
use super::finder_checks::{FindBoxed, Hit, all_descendants};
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

fn methods(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    super::jnodes::methods_of(class)
}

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

fn top_level_commas(call: &str) -> usize {
    let mut depth = 0_i32;
    let mut commas = 0;
    for c in call.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 1 => commas += 1,
            _ => {}
        }
    }
    commas
}

/// Whether a receiver is not declared, in its method, as a type other than a string builder.
fn is_string_builder(receiver: &str, ancestors: &[&SyntaxNode]) -> bool {
    let declared = declared_type(receiver, ancestors);
    let simple = declared.rsplit('.').next().unwrap_or_default();
    declared.is_empty() || simple == "StringBuilder" || simple == "StringBuffer"
}

/// Two statements in a row that append to the same builder.
pub fn consecutive_appends() -> FindBoxed {
    let append = regex("^(\\w+)\\.append\\((?:[^()]|\\([^()]*\\))*+\\);$");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for block in visits(root, &|k| k == "block") {
            let builder = |node: &SyntaxNode| {
                let written = text(node);
                // A builder appends one value, or a slice of three; more arguments mean another API.
                (top_level_commas(&written) <= 2)
                    .then(|| append.captures(&written).map(|found| found.text(1).to_owned()))
                    .flatten()
                    .filter(|receiver| is_string_builder(receiver, &block.ancestors))
            };
            let statements: Vec<&SyntaxNode> = block
                .node
                .children
                .iter()
                .filter(|n| !n.kind.starts_with('\''))
                .collect();
            hits.extend(
                statements
                    .windows(2)
                    .filter(|pair| {
                        builder(pair[0]).is_some() && builder(pair[0]) == builder(pair[1])
                    })
                    .map(|pair| Hit::at(pair[0].span)),
            );
        }
        hits
    })
}

fn implements_generic_comparable(class: &SyntaxNode) -> bool {
    class
        .children
        .windows(2)
        .any(|pair| pair[0].kind == "'implements'" && text(&pair[1]).contains("Comparable<"))
}

fn declares_covariant_only(class: &SyntaxNode) -> bool {
    let own = name(class);
    let signatures: Vec<Vec<String>> = methods(class)
        .into_iter()
        .filter(|m| name(m) == "compareTo")
        .map(super::jnodes::parameter_types)
        .collect();
    signatures.iter().any(|p| *p == [own.clone()])
        && !signatures.iter().any(|p| *p == ["Object".to_owned()])
}

/// A class with only a `compareTo` of its own type and no generic `Comparable`.
pub fn covariant_compare_to(abstract_class: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|visit| {
                super::jnodes::modifiers(visit)
                    .iter()
                    .any(|m| m == "abstract")
                    == abstract_class
            })
            .map(|visit| visit.node)
            .filter(|class| {
                superclass(class).is_none()
                    && super::jnodes::kid(class, "typeParameters").is_none()
                    && !implements_generic_comparable(class)
            })
            .filter(|class| declares_covariant_only(class))
            .map(|class| Hit::at(class.span))
            .collect()
    })
}
