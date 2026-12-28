//! The parameters of a web handler that a request fills: an extractor of axum, actix-web or rocket,
//! marked as the sites of a parameter source. A parameter is named by the last segment of its type
//! (`Query` of `web::Query<T>`), and a value the framework parses into a number or a flag is no input.
use crate::domain::trees::{all, child, children, find, name, text};
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, SyntaxNode};

/// The types whose value the request fills, as the documentation of each framework describes them.
const EXTRACTORS: [&str; 9] =
    ["Query", "Path", "Json", "Form", "HeaderMap", "TypedHeader", "RawQuery", "RawForm", "Multipart"];
/// The mark of a text or byte body that the handler takes whole (`String`, `Bytes`).
pub(super) const BODY: &str = "#body";
/// The mark of a text parameter of a rocket route (`<name>` of its path).
pub(super) const ROUTE_PARAMETER: &str = "#route-parameter";
const ROUTE_ATTRIBUTES: [&str; 7] = ["get", "post", "put", "delete", "patch", "head", "options"];
/// The extractors that are generic: `Path` without arguments is `std::path::Path`.
const GENERIC: [&str; 5] = ["Query", "Path", "Json", "Form", "TypedHeader"];
const PLAIN: [&str; 15] = [
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "bool", "f32", "f64",
];

/// What the file and the function around a parameter say about its handler.
#[derive(Clone, Copy, Default)]
pub(super) struct Handler {
    /// The file uses axum or actix-web, whose handlers take a text or byte body as a parameter.
    pub(super) web_file: bool,
    /// The function is async.
    pub(super) is_async: bool,
    /// The function carries a rocket route attribute whose path names a parameter with `<..>`.
    pub(super) routed: bool,
}

/// Whether the outer attributes of `item` hold a route attribute with a `<parameter>` in its path.
pub(super) fn is_routed(item: &SyntaxNode) -> bool {
    children(item, "outerAttribute").any(|attribute| {
        let route = find(attribute, "simplePath")
            .is_some_and(|path| ROUTE_ATTRIBUTES.contains(&text(path).as_str()));
        route && text(attribute).contains('<')
    })
}

/// The sites of the parameters of `function` that a request fills.
pub(super) fn parameter_sites(parameters: Option<&SyntaxNode>, handler: Handler) -> Vec<FlowSite> {
    let Some(parameters) = parameters else { return Vec::new() };
    let mut found = Vec::new();
    for formal in children(parameters, "functionParam") {
        let (Some(pattern), Some(ty)) = (
            child(formal, "functionParamPattern").and_then(|p| child(p, "pattern")),
            child(formal, "functionParamPattern").and_then(|p| child(p, "type_")),
        ) else {
            continue;
        };
        let Some(mark) = mark_of(ty, handler) else { continue };
        for binding in all(pattern, "identifierPattern") {
            let Some(identifier) = find(binding, "identifier") else { continue };
            found.push(FlowSite {
                kind: FlowSiteKind::Parameter,
                name: name(identifier).into(),
                qualifier: Default::default(),
                receiver_type: None,
                annotations: vec![mark.clone()].into(),
                arguments: Default::default(),
                span: formal.span,
            });
        }
    }
    found
}

fn mark_of(ty: &SyntaxNode, handler: Handler) -> Option<String> {
    let (last, arguments) = last_segment(ty)?;
    let written = name(find(last, "identifier")?);
    if EXTRACTORS.contains(&written.as_str()) {
        if arguments.is_none() && GENERIC.contains(&written.as_str()) {
            return None;
        }
        return (!arguments.is_some_and(only_plain)).then_some(written);
    }
    let text_type = matches!(written.as_str(), "String" | "str");
    if handler.routed && text_type {
        return Some(ROUTE_PARAMETER.to_owned());
    }
    let body = matches!(written.as_str(), "String" | "Bytes");
    (handler.web_file && handler.is_async && body).then(|| BODY.to_owned())
}

/// The last segment of the path a type names, through references, and its generic arguments.
fn last_segment(ty: &SyntaxNode) -> Option<(&SyntaxNode, Option<&SyntaxNode>)> {
    let path = find(ty, "typePath")?;
    let last = children(path, "typePathSegment").last()?;
    Some((last, child(last, "genericArgs")))
}

/// Whether every type written in the generic arguments is a number or a flag, alone or in a tuple.
fn only_plain(arguments: &SyntaxNode) -> bool {
    let paths = all(arguments, "typePath");
    !paths.is_empty()
        && paths.iter().all(|path| {
            children(path, "typePathSegment").count() == 1 && PLAIN.contains(&text(path).as_str())
        })
}
