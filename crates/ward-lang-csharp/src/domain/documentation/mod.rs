//! The documentation rules of the C# module: what a documentation comment must say about the
//! declaration after it. Each rule is named after the catalog row it implements.

mod decl;
mod doc;
mod header;
mod rules;
mod xml;

use decl::{Decl, Place, declarations};
use doc::Doc;
use crate::domain::syntax::{sole_descendant, text};
use std::path::Path;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// Finds the places that break one rule in the tree of a file, given the path of the file.
pub type Locator = Box<dyn Fn(&SyntaxNode, &str) -> Vec<Span> + Send + Sync>;

fn on_declaration(rule: fn(&Decl) -> bool) -> Locator {
    Box::new(move |root, _| declarations(root).iter().filter(|decl| rule(decl)).map(|decl| decl.wrapper.span).collect())
}

fn on_documentation(rule: fn(&Decl, &Doc) -> bool) -> Locator {
    Box::new(move |root, _| {
        declarations(root)
            .iter()
            .filter_map(|decl| decl.documentation().filter(|doc| rule(decl, doc)).map(|doc| doc.first.span))
            .collect()
    })
}

/// The locator of the documentation rule called `name`.
#[must_use]
pub fn locator(name: &str) -> Option<Locator> {
    undocumented(name)
        .map(on_declaration)
        .or_else(|| documented(name).map(on_documentation))
        .or_else(|| placement(name))
        .or_else(|| header::locator(name))
}

/// The rules that read a declaration that has no documentation.
fn undocumented(name: &str) -> Option<fn(&Decl) -> bool> {
    let rule: fn(&Decl) -> bool = match name {
        "element-documentation-required" => rules::element_undocumented,
        "enum-member-documentation-required" => rules::enum_member_undocumented,
        _ => return None,
    };
    Some(rule)
}

type DocumentedRule = fn(&Decl, &Doc) -> bool;

/// The rules that read a declaration and the documentation before it.
const DOCUMENTED: &[(&str, DocumentedRule)] = &[
    ("documentation-valid-xml", rules::invalid_xml),
    ("documentation-summary-required", rules::summary_missing),
    ("documentation-summary-text-required", rules::summary_empty),
    ("documentation-default-summary", rules::summary_is_default),
    ("parameter-documentation-required", rules::parameter_undocumented),
    ("parameter-documentation-order", rules::parameter_mismatched),
    ("parameter-documentation-name-required", rules::parameter_name_missing),
    ("parameter-documentation-text-required", rules::parameter_text_missing),
    ("return-documentation-required", rules::return_undocumented),
    ("return-documentation-text-required", rules::return_text_missing),
    ("void-return-documented", rules::void_return_documented),
    ("type-parameter-documentation-required", rules::type_parameter_undocumented),
    ("type-parameter-documentation-order", rules::type_parameter_mismatched),
    ("type-parameter-documentation-name-required", rules::type_parameter_name_missing),
    ("type-parameter-documentation-text-required", rules::type_parameter_text_missing),
    ("property-summary-accessors", rules::property_summary_mismatched),
    ("property-summary-restricted-accessor", rules::property_summary_names_private_accessor),
    ("copied-parameter-documentation", rules::copied_parameter_text),
    ("documentation-text-not-empty", rules::empty_text),
    ("documentation-text-period-end", rules::text_without_period),
    ("constructor-summary-standard-text", rules::constructor_summary_unusual),
    ("destructor-summary-standard-text", rules::finalizer_summary_unusual),
    ("include-documentation-attributes", rules::include_incomplete),
    ("inheritdoc-without-inheritance", rules::inheritdoc_without_base),
    ("placeholder-documentation-element", rules::placeholder_used),
    ("property-value-documentation-required", rules::property_value_missing),
    ("property-value-text-required", rules::property_value_empty),
    ("documentation-text-capital-start", rules::text_starts_lower_case),
    ("documentation-text-whitespace", rules::text_is_one_word),
    ("documentation-text-letter-share", rules::text_mostly_not_letters),
    ("documentation-text-minimum-length", rules::text_too_short),
    ("cref-generic-braces", rules::cref_uses_angle_brackets),
];

fn documented(name: &str) -> Option<DocumentedRule> {
    DOCUMENTED.iter().find(|(rule, _)| *rule == name).map(|(_, check)| *check)
}

/// The rules about where documentation and declarations sit in the file.
fn placement(name: &str) -> Option<Locator> {
    match name {
        "documentation-slashes-in-code" => Some(Box::new(|root, _| documentation_slashes_in_code(root))),
        "file-name-first-type" => Some(Box::new(file_name_mismatch)),
        "documentation-blank-line" => Some(Box::new(|root, _| {
            declarations(root).iter().flat_map(|decl| rules::blank_documentation_lines(decl)).map(|comment| comment.span).collect()
        })),
        "partial-element-documentation-required" => Some(Box::new(|root, _| {
            rules::partial_elements_undocumented(&declarations(root)).iter().map(|decl| decl.wrapper.span).collect()
        })),
        "partial-summary-single" => Some(Box::new(|root, _| {
            rules::repeated_partial_summaries(&declarations(root)).iter().map(|decl| decl.wrapper.span).collect()
        })),
        _ => None,
    }
}

fn is_line_documentation(comment: &SyntaxNode) -> bool {
    comment.kind == "comment" && doc::is_documentation(comment) && text(comment).starts_with("///")
}

/// Whether the first node of `rest` that is not a comment is a local function.
fn starts_local_function(rest: &[SyntaxNode]) -> bool {
    rest.iter()
        .find(|node| node.kind != "comment")
        .is_some_and(|node| sole_descendant(node, "local_function_declaration").is_some())
}

/// A `///` comment between statements, which documents nothing.
fn documentation_slashes_in_code(node: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    if matches!(node.kind.as_str(), "statement_list" | "block") {
        for (at, comment) in node.children.iter().enumerate() {
            if is_line_documentation(comment) && !starts_local_function(&node.children[at + 1..]) {
                found.push(comment.span);
            }
        }
    }
    for inner in &node.children {
        found.extend(documentation_slashes_in_code(inner));
    }
    found
}

fn has_top_level_statements(node: &SyntaxNode) -> bool {
    node.kind == "global_statement" || node.children.iter().any(has_top_level_statements)
}

/// Whether the file is named after the type; `stem` is in lower case. The comparison ignores letter
/// case, as the StyleCop file-name rule does: `FooDTO.cs` names `FooDto`.
fn names_file(decl: &Decl, stem: &str) -> bool {
    let name = decl.type_name().trim_start_matches('@').to_lowercase();
    let rest = stem.strip_prefix(name.as_str());
    name.is_empty() || rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '{', '`']))
}

/// The first type of the file when its name is not the name of the file.
fn file_name_mismatch(root: &SyntaxNode, path: &str) -> Vec<Span> {
    let stem = Path::new(path).file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
    // a file with top-level statements is named after the program
    if has_top_level_statements(root) {
        return Vec::new();
    }
    // a partial type may be in several files: it asks for no file name, but a file may carry its name
    let (partial, others): (Vec<Decl>, Vec<Decl>) = declarations(root)
        .into_iter()
        .filter(|decl| decl.place == Place::Namespace && decl.is_type())
        .partition(|decl| decl.has_modifier("partial"));
    let Some(first) = others.first() else {
        return Vec::new();
    };
    let stem = stem.to_lowercase();
    // a class is looked at before the other types of the file, so the file may carry its name
    let class = others.iter().find(|decl| decl.kind() == "class_declaration");
    if names_file(first, &stem) || class.into_iter().chain(&partial).any(|decl| names_file(decl, &stem)) {
        return Vec::new();
    }
    vec![first.wrapper.span]
}
