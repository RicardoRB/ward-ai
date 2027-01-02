//! The parameters of a web handler that a request fills: an extractor of axum, actix-web or rocket,
//! marked as the sites of a parameter source. A parameter is named by the last segment of its type
//! (`Query` of `web::Query<T>`), and a value the framework parses into a number or a flag is no input.
use super::paths::Scope;
use crate::domain::trees::{all, name, text};
use std::collections::BTreeSet;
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
/// The crates that the documentation of each web framework names as the home of a generic extractor: axum
/// (`axum::extract`, `axum::Json`, `axum::Form`) and axum-extra, actix-web (`actix_web::web`) and its
/// extension crates, rocket 0.5 and `rocket_contrib`, poem and poem-openapi, ntex (`ntex::web::types`), loco
/// (`loco_rs::prelude`), spring-web, dropshot, viz, volo-http, xitca-web, ohkami, and the wrappers of
/// paperclip, apistos and axum-jsonschema.
const WEB_CRATES: [&str; 18] = [
    "actix_web", "apistos", "axum", "dropshot", "loco_rs", "ntex", "ohkami", "paperclip", "paperclip_actix",
    "poem", "poem_openapi", "rocket", "rocket_contrib", "spring_web", "viz", "viz_core", "volo_http", "xitca_web",
];
/// The names that extension crates of axum and actix-web start with (`axum_extra`, `actix_web_validator`).
const WEB_EXTENSIONS: [&str; 2] = ["axum_", "actix_"];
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

/// Whether the request types of the crate called `name` are those of a web framework.
pub(super) fn is_web_crate(name: &str) -> bool {
    WEB_CRATES.contains(&name) || WEB_EXTENSIONS.iter().any(|start| name.starts_with(start))
}

/// What the file says about the names of its types.
#[derive(Clone, Copy)]
pub(super) struct Names<'a> {
    pub(super) scope: &'a Scope,
    /// The names of the crates of the project; none where the project is not known.
    pub(super) own_crates: Option<&'a BTreeSet<String>>,
}

impl Names<'_> {
    /// Whether the path written as `segments` is from a crate that is no web framework and not of the project.
    fn is_elsewhere(self, segments: &[String]) -> bool {
        let Some(own) = self.own_crates else { return false };
        let origin = self.scope.origin(segments, &is_web_crate);
        origin.is_some_and(|name| !is_web_crate(&name) && !own.contains(&name))
    }
}

/// Whether the outer attributes of `item` hold a route attribute with a `<parameter>` in its path.
pub(super) fn is_routed(item: &SyntaxNode) -> bool {
    item.children_of("outerAttribute").any(|attribute| {
        let route = attribute.find_kind("simplePath")
            .is_some_and(|path| ROUTE_ATTRIBUTES.contains(&text(path).as_str()));
        route && text(attribute).contains('<')
    })
}

/// The sites of the parameters of `function` that a request fills.
pub(super) fn parameter_sites(parameters: Option<&SyntaxNode>, handler: Handler, names: Names<'_>) -> Vec<FlowSite> {
    let Some(parameters) = parameters else { return Vec::new() };
    let mut found = Vec::new();
    for formal in parameters.children_of("functionParam") {
        let (Some(pattern), Some(ty)) = (
            formal.child("functionParamPattern").and_then(|p| p.child("pattern")),
            formal.child("functionParamPattern").and_then(|p| p.child("type_")),
        ) else {
            continue;
        };
        let Some(mark) = mark_of(ty, handler, names) else { continue };
        for binding in all(pattern, "identifierPattern") {
            let Some(identifier) = binding.find_kind("identifier") else { continue };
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

fn mark_of(ty: &SyntaxNode, handler: Handler, names: Names<'_>) -> Option<String> {
    let (path, last, arguments) = last_segment(ty)?;
    let written = name(last.find_kind("identifier")?);
    if EXTRACTORS.contains(&written.as_str()) {
        if GENERIC.contains(&written.as_str()) && !is_extractor(path, arguments, names) {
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

/// Whether the type at `path` with these arguments can be a generic extractor: it takes one type argument, and
/// the file does not say that it is from a crate that is no web framework.
fn is_extractor(path: &SyntaxNode, arguments: Option<&SyntaxNode>, names: Names<'_>) -> bool {
    let Some(arguments) = arguments else { return false };
    if type_arguments(arguments) > 1 {
        return false;
    }
    let mut segments: Vec<String> = path.children_of("typePathSegment")
        .filter_map(|segment| segment.find_kind("identifier").or_else(|| segment.children.first()).map(name))
        .collect();
    if text(path).starts_with("::") {
        segments.insert(0, String::new());
    }
    !names.is_elsewhere(&segments)
}

/// How many types the arguments write. Lifetimes and constants are none; a name in capitals is a constant.
fn type_arguments(arguments: &SyntaxNode) -> usize {
    let grouped = arguments.children_of("genericArgsTypes").flat_map(|group| group.children_of("type_"));
    let single = arguments.children_of("genericArg").filter_map(|argument| argument.child("type_"));
    let constant = |ty: &&SyntaxNode| {
        let written = text(ty);
        written.len() > 1 && written.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    };
    grouped.chain(single).filter(|ty| !constant(ty)).count()
}

/// The path a type names, through references, its last segment and the generic arguments of that.
fn last_segment(ty: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode, Option<&SyntaxNode>)> {
    let path = ty.find_kind("typePath")?;
    let last = path.children_of("typePathSegment").last()?;
    Some((path, last, last.child("genericArgs")))
}

/// Whether every type written in the generic arguments is a number or a flag, alone or in a tuple.
fn only_plain(arguments: &SyntaxNode) -> bool {
    let paths = all(arguments, "typePath");
    !paths.is_empty()
        && paths.iter().all(|path| {
            path.children_of("typePathSegment").count() == 1 && PLAIN.contains(&text(path).as_str())
        })
}
