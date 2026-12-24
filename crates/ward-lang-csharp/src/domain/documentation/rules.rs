//! The documentation rules: each one reads a declaration, or a declaration and its documentation,
//! and says whether the declaration breaks the rule.

use super::decl::{Decl, Place};
use super::doc::Doc;
use super::xml::Element;
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kinds of declaration that need documentation.
const DOCUMENTED: [&str; 12] = [
    "union_declaration",
    "class_declaration",
    "struct_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "delegate_declaration",
    "method_declaration",
    "property_declaration",
    "indexer_declaration",
    "field_declaration",
    "constant_declaration",
];

fn needs_documentation(decl: &Decl) -> bool {
    let member = matches!(
        decl.kind(),
        "event_declaration" | "constructor_declaration" | "operator_declaration" | "conversion_operator_declaration"
    );
    decl.exposed && (member || DOCUMENTED.contains(&decl.kind()))
}

pub(super) fn element_undocumented(decl: &Decl) -> bool {
    needs_documentation(decl) && decl.docs.is_empty() && !decl.has_modifier("partial")
}

pub(super) fn partial_element_undocumented(decl: &Decl) -> bool {
    needs_documentation(decl) && decl.docs.is_empty() && decl.has_modifier("partial")
}

pub(super) fn enum_member_undocumented(decl: &Decl) -> bool {
    decl.kind() == "enum_member_declaration" && decl.exposed && decl.docs.is_empty()
}

/// A block that has content of its own and is well formed.
fn checkable(doc: &Doc) -> bool {
    doc.content.is_some() && !doc.borrows()
}

pub(super) fn invalid_xml(_decl: &Decl, doc: &Doc) -> bool {
    doc.content.is_none()
}

pub(super) fn summary_missing(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && doc.named("summary").is_empty()
}

pub(super) fn summary_empty(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && doc.named("summary").iter().any(|summary| !summary.has_content())
}

pub(super) fn summary_is_default(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc)
        && doc.named("summary").iter().any(|summary| summary.text().trim_start().starts_with("Summary description for"))
}

/// The value of the `name` attribute of each element.
fn names<'a>(elements: &[&'a Element]) -> Vec<&'a str> {
    elements.iter().filter_map(|element| element.attribute("name")).filter(|name| !name.is_empty()).collect()
}

/// Whether some declared name has no element with that name.
fn undocumented(declared: &[String], elements: &[&Element]) -> bool {
    let documented = names(elements);
    declared.iter().any(|name| !documented.contains(&name.trim_start_matches('@')))
}

/// Whether the elements name something the declaration does not have, or name it out of order.
fn mismatched(declared: &[String], elements: &[&Element]) -> bool {
    let documented = names(elements);
    let positions: Vec<Option<usize>> =
        documented.iter().map(|name| declared.iter().position(|declared| declared.trim_start_matches('@') == *name)).collect();
    positions.iter().any(Option::is_none) || positions.windows(2).any(|pair| pair[0] >= pair[1])
}

pub(super) fn parameter_undocumented(decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && undocumented(&decl.parameters(), &doc.named("param"))
}

pub(super) fn parameter_mismatched(decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && mismatched(&decl.parameters(), &doc.named("param"))
}

pub(super) fn parameter_name_missing(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && doc.named("param").iter().any(|param| param.attribute("name").is_none_or(str::is_empty))
}

pub(super) fn parameter_text_missing(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && doc.named("param").iter().any(|param| !param.has_content())
}

pub(super) fn type_parameter_undocumented(decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && undocumented(&decl.type_parameters(), &doc.named("typeparam"))
}

pub(super) fn type_parameter_mismatched(decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && mismatched(&decl.type_parameters(), &doc.named("typeparam"))
}

pub(super) fn type_parameter_name_missing(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && doc.named("typeparam").iter().any(|param| param.attribute("name").is_none_or(str::is_empty))
}

pub(super) fn type_parameter_text_missing(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && doc.named("typeparam").iter().any(|param| !param.has_content())
}

/// The return type of a method or delegate, without the spaces.
fn returned(decl: &Decl) -> Option<String> {
    matches!(decl.kind(), "method_declaration" | "delegate_declaration").then(|| decl.return_type()).flatten()
}

pub(super) fn return_undocumented(decl: &Decl, doc: &Doc) -> bool {
    let value = returned(decl).is_some_and(|kind| !matches!(kind.as_str(), "void" | "Task" | "ValueTask"));
    checkable(doc) && value && doc.named("returns").is_empty()
}

pub(super) fn return_text_missing(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && doc.named("returns").iter().any(|returns| !returns.has_content())
}

pub(super) fn void_return_documented(decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && returned(decl).is_some_and(|kind| kind == "void") && !doc.named("returns").is_empty()
}

/// What the accessors of a property let a caller do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    Get,
    Set,
    GetSet,
}

/// The access the accessors give; `visible` leaves out the accessors marked `private`.
fn accessors(decl: &Decl, visible: bool) -> Option<Access> {
    let body = child(decl.core, "property_body")?;
    let mut keywords: Vec<String> = Vec::new();
    if body.children.first().is_some_and(|first| text(first) == "=>") {
        keywords.push("get".to_owned());
    }
    for accessor in children(body, "accessor_declaration") {
        let restricted = child(accessor, "accessor_modifier").is_some_and(|m| text(m) == "private");
        if !(visible && restricted) {
            keywords.extend(child(accessor, "accessor_keyword").map(text));
        }
    }
    let get = keywords.iter().any(|k| k == "get");
    let set = keywords.iter().any(|k| k == "set" || k == "init");
    match (get, set) {
        (true, true) => Some(Access::GetSet),
        (true, false) => Some(Access::Get),
        (false, true) => Some(Access::Set),
        (false, false) => None,
    }
}

/// What the first words of a summary promise.
fn promised(summary: &str) -> Option<Access> {
    let words = summary.trim_start();
    if words.starts_with("Gets or sets") || words.starts_with("Gets or initializes") {
        Some(Access::GetSet)
    } else if words.starts_with("Gets") {
        Some(Access::Get)
    } else if words.starts_with("Sets") {
        Some(Access::Set)
    } else {
        None
    }
}

/// The text of the first summary that has content.
fn summary_text(doc: &Doc) -> Option<String> {
    doc.named("summary").iter().find(|summary| summary.has_content()).map(|summary| summary.text())
}

pub(super) fn property_summary_mismatched(decl: &Decl, doc: &Doc) -> bool {
    if decl.kind() != "property_declaration" || !checkable(doc) {
        return false;
    }
    let (Some(all), Some(summary)) = (accessors(decl, false), summary_text(doc)) else {
        return false;
    };
    let promise = promised(&summary);
    promise != Some(all) && promise != accessors(decl, true)
}

pub(super) fn property_summary_names_private_accessor(decl: &Decl, doc: &Doc) -> bool {
    if decl.kind() != "property_declaration" || !checkable(doc) {
        return false;
    }
    let Some(summary) = summary_text(doc) else {
        return false;
    };
    promised(&summary) == Some(Access::GetSet)
        && accessors(decl, false) == Some(Access::GetSet)
        && accessors(decl, true) == Some(Access::Get)
}

pub(super) fn copied_parameter_text(_decl: &Decl, doc: &Doc) -> bool {
    ["param", "typeparam"].iter().any(|name| {
        // The references inside a text count too: two texts that differ only in a `cref` are not copies.
        let texts: Vec<(String, Vec<&(String, String)>)> =
            doc.named(name).iter().map(|param| (param.text().trim().to_owned(), param.nested_attributes())).collect();
        texts.iter().enumerate().any(|(at, one)| !one.0.is_empty() && texts[..at].contains(one))
    })
}

pub(super) fn empty_text(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && ["remarks", "example"].iter().any(|name| doc.named(name).iter().any(|e| !e.has_content()))
}

pub(super) fn text_without_period(_decl: &Decl, doc: &Doc) -> bool {
    let sentences = ["summary", "param", "typeparam", "returns", "value"];
    checkable(doc)
        && sentences.iter().any(|name| {
            doc.named(name).iter().any(|element| {
                let body = element.text();
                let body = body.trim_end();
                !body.is_empty() && !body.ends_with('.')
            })
        })
}

/// The text of the first summary with its blanks collapsed.
fn plain_summary(doc: &Doc) -> Option<String> {
    summary_text(doc).map(|summary| summary.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub(super) fn constructor_summary_unusual(decl: &Decl, doc: &Doc) -> bool {
    const STANDARD: [&str; 3] =
        ["Initializes a new instance of the", "Prevents a default instance of the", "Initializes static members of the"];
    decl.kind() == "constructor_declaration"
        && checkable(doc)
        && plain_summary(doc).is_some_and(|summary| !STANDARD.iter().any(|start| summary.starts_with(start)))
}

pub(super) fn finalizer_summary_unusual(decl: &Decl, doc: &Doc) -> bool {
    decl.kind() == "finalizer_declaration"
        && checkable(doc)
        && plain_summary(doc).is_some_and(|summary| !summary.starts_with("Finalizes an instance of the"))
}

pub(super) fn include_incomplete(_decl: &Decl, doc: &Doc) -> bool {
    let missing = |include: &&Element| ["file", "path"].iter().any(|key| include.attribute(key).is_none_or(str::is_empty));
    doc.content.is_some() && doc.named("include").iter().any(missing)
}

pub(super) fn inheritdoc_without_base(decl: &Decl, doc: &Doc) -> bool {
    let Some(inheritdoc) = doc.named("inheritdoc").first().copied() else {
        return false;
    };
    if inheritdoc.attribute("cref").is_some() || decl.kind() == "enum_member_declaration" {
        return false;
    }
    if decl.is_type() {
        return decl.kind() != "enum_declaration"
            && decl.kind() != "delegate_declaration"
            && child(decl.core, "class_base").is_none()
            && !decl.has_modifier("partial");
    }
    let explicit = child(decl.core, "member_name").is_some_and(|name| text(name).contains('.'));
    let derives = decl.has_modifier("override") || decl.has_modifier("new") || explicit;
    decl.place == Place::Class && !decl.inherits && !derives
}

pub(super) fn placeholder_used(_decl: &Decl, doc: &Doc) -> bool {
    fn contains(elements: &[super::xml::Content]) -> bool {
        elements.iter().any(|part| match part {
            super::xml::Content::Element(element) => element.name == "placeholder" || contains(&element.content),
            super::xml::Content::Text(_) => false,
        })
    }
    doc.content.as_deref().is_some_and(contains)
}

/// The elements whose text is a sentence about the declaration.
const SENTENCES: [&str; 5] = ["summary", "param", "typeparam", "returns", "value"];

fn sentence_elements<'a>(doc: &'a Doc) -> Vec<&'a Element> {
    SENTENCES.iter().flat_map(|name| doc.named(name)).collect()
}

pub(super) fn property_value_missing(decl: &Decl, doc: &Doc) -> bool {
    decl.kind() == "property_declaration" && checkable(doc) && doc.named("value").is_empty()
}

pub(super) fn property_value_empty(decl: &Decl, doc: &Doc) -> bool {
    decl.kind() == "property_declaration" && checkable(doc) && doc.named("value").iter().any(|value| !value.has_content())
}

pub(super) fn text_starts_lower_case(_decl: &Decl, doc: &Doc) -> bool {
    checkable(doc) && sentence_elements(doc).iter().any(|element| element.first_character().is_some_and(char::is_lowercase))
}

pub(super) fn text_is_one_word(_decl: &Decl, doc: &Doc) -> bool {
    let one_word = |element: &&Element| {
        let body = element.text();
        let body = body.trim();
        !body.is_empty() && !body.contains(char::is_whitespace)
    };
    checkable(doc) && sentence_elements(doc).iter().any(one_word)
}

pub(super) fn text_mostly_not_letters(_decl: &Decl, doc: &Doc) -> bool {
    let sparse = |element: &&Element| {
        let body = element.text();
        let marks = body.chars().filter(|c| !c.is_whitespace()).count();
        let letters = body.chars().filter(|c| c.is_alphabetic()).count();
        marks > 0 && letters * 2 < marks
    };
    checkable(doc) && sentence_elements(doc).iter().any(sparse)
}

/// The shortest summary or remarks text that says anything, in characters.
const MINIMUM_TEXT: usize = 10;

pub(super) fn text_too_short(_decl: &Decl, doc: &Doc) -> bool {
    let short = |element: &&Element| {
        let length = element.text().trim().chars().count();
        length > 0 && length < MINIMUM_TEXT
    };
    checkable(doc) && ["summary", "remarks"].iter().any(|name| doc.named(name).iter().any(short))
}

pub(super) fn cref_uses_angle_brackets(_decl: &Decl, doc: &Doc) -> bool {
    doc.elements().iter().any(|element| {
        element.attributes.iter().chain(element.nested_attributes()).any(|(key, value)| key == "cref" && value.contains('<'))
    })
}

/// The partial types that repeat the summary of an earlier part of the same type in the file.
pub(super) fn repeated_partial_summaries<'a>(decls: &'a [Decl<'a>]) -> Vec<&'a Decl<'a>> {
    let mut seen: Vec<(String, String, usize)> = Vec::new();
    let mut repeated = Vec::new();
    for decl in decls.iter().filter(|decl| decl.is_type() && decl.has_modifier("partial")) {
        let summarized = decl.documentation().is_some_and(|doc| checkable(&doc) && !doc.named("summary").is_empty());
        if !summarized {
            continue;
        }
        let key = (decl.owner.clone(), decl.type_name(), decl.type_parameters().len());
        if seen.contains(&key) {
            repeated.push(decl);
        } else {
            seen.push(key);
        }
    }
    repeated
}

/// Whether a line opens (`true`), closes (`false`) or leaves alone (`None`) a verbatim section
/// that starts with `open` and ends with `close`: what follows the last `open` decides.
fn verbatim_after(line: &str, open: &str, close: &str) -> Option<bool> {
    match line.rfind(open) {
        Some(at) => Some(!line[at..].contains(close)),
        None => line.contains(close).then_some(false),
    }
}

/// The `///` lines of the documentation block with nothing on them. A line inside a `<code>`
/// element or a CDATA section is part of the sample, not of the text.
pub(super) fn blank_documentation_lines<'a>(decl: &Decl<'a>) -> Vec<&'a SyntaxNode> {
    let (mut in_code, mut in_cdata) = (false, false);
    let mut found = Vec::new();
    for comment in decl.docs.iter().copied() {
        let body = text(comment);
        let Some(rest) = body.strip_prefix("///") else { continue };
        if rest.trim().is_empty() {
            if !in_code && !in_cdata {
                found.push(comment);
            }
            continue;
        }
        in_code = verbatim_after(rest, "<code", "</code>").unwrap_or(in_code);
        in_cdata = verbatim_after(rest, "<![CDATA[", "]]>").unwrap_or(in_cdata);
    }
    found
}
