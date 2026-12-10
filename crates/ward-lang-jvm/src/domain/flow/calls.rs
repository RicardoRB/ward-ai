//! Call arguments, creations and the calls whose result the flow can trust.

use super::syntax::{all_of, first_of, parts, text};
use super::types::TypeNames;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) const PRIMITIVE: &str = "<primitive-value>";
pub(super) const PROPERTY: &str = "<jvm-property>";
pub(super) const REQUEST_URI: &str = "<undecoded-uri>";
pub(super) const DECODED_URI: &str = "<decoded-uri>";
static REQUEST_URI_CALL: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new(r"[\w.]+\.getRequestURI\(\)")
        .unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
});
const STANDARD_KEYS: [&str; 8] = [
    "\"user.dir\"",
    "\"user.home\"",
    "\"java.home\"",
    "\"java.io.tmpdir\"",
    "\"line.separator\"",
    "\"file.separator\"",
    "\"path.separator\"",
    "\"os.name\"",
];
const STRING_METHODS: [&str; 14] = [
    "length",
    "isEmpty",
    "isBlank",
    "indexOf",
    "lastIndexOf",
    "equals",
    "equalsIgnoreCase",
    "contains",
    "startsWith",
    "endsWith",
    "matches",
    "compareTo",
    "compareToIgnoreCase",
    "hashCode",
];
const COLLECTIONS: [&str; 15] = [
    "java.util.Collection",
    "java.util.List",
    "java.util.ArrayList",
    "java.util.LinkedList",
    "java.util.Set",
    "java.util.HashSet",
    "java.util.LinkedHashSet",
    "java.util.TreeSet",
    "java.util.Map",
    "java.util.HashMap",
    "java.util.LinkedHashMap",
    "java.util.TreeMap",
    "java.util.Deque",
    "java.util.ArrayDeque",
    "java.util.Queue",
];

/// The argument expressions of a call or a class creator body.
pub(super) fn arguments_of(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    let inner = parts(call);
    let Some(arguments) = first_of(&inner, "arguments") else {
        return Vec::new();
    };
    let Some(list) = first_of(&parts(arguments), "expressionList") else {
        return Vec::new();
    };
    all_of(&parts(list), "expression")
}

pub(super) fn spans_of(nodes: &[&SyntaxNode]) -> Vec<Span> {
    nodes.iter().map(|n| n.span).collect()
}

/// The name a call is made by.
pub(super) fn called_name(call: &SyntaxNode) -> String {
    let inner = parts(call);
    first_of(&inner, "identifier")
        .map_or_else(|| inner.first().map(|p| text(p)).unwrap_or_default(), text)
}

pub(super) fn synthetic(name: &str, qualifier: &str, arguments: Vec<Span>, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: name.to_owned(),
        qualifier: qualifier.to_owned(),
        receiver_type: None,
        annotations: Vec::new(),
        arguments,
        span,
    }
}

/// Whether `parts` is `new Creator`.
pub(super) fn is_creation(inner: &[&SyntaxNode]) -> bool {
    inner.len() == 2 && text(inner[0]) == "new"
}

/// The constructor call a `new` expression makes.
pub(super) fn creation_site(
    types: &TypeNames,
    expression: &SyntaxNode,
    creator: &SyntaxNode,
) -> Option<FlowSite> {
    let inner = parts(creator);
    let created = first_of(&inner, "createdName")?;
    let rest = first_of(&inner, "classCreatorRest")?;
    let written = text(created);
    Some(FlowSite {
        kind: FlowSiteKind::Call,
        name: "<init>".to_owned(),
        qualifier: written.clone(),
        receiver_type: types.resolve(&written),
        annotations: Vec::new(),
        arguments: spans_of(&arguments_of(rest)),
        span: expression.span,
    })
}

/// The type a creator makes, none for an anonymous class.
pub(super) fn created_type(types: &TypeNames, creator: &SyntaxNode) -> Option<String> {
    let inner = parts(creator);
    let created = first_of(&inner, "createdName")?;
    let rest = first_of(&inner, "classCreatorRest")?;
    if first_of(&parts(rest), "classBody").is_some() {
        return None;
    }
    types.resolve(&text(created))
}

/// The arguments of the creator's constructor.
pub(super) fn creation_arguments(creator: &SyntaxNode) -> Vec<&SyntaxNode> {
    first_of(&parts(creator), "classCreatorRest").map_or_else(Vec::new, arguments_of)
}

pub(super) fn returns_primitive(name: &str, receiver_type: Option<&str>) -> bool {
    (STRING_METHODS.contains(&name) && receiver_type == Some("java.lang.String"))
        || ((name == "size" || name == "isEmpty")
            && receiver_type.is_some_and(|t| COLLECTIONS.contains(&t)))
}

pub(super) fn is_array_length(name: &str, declared: Option<&str>) -> bool {
    name == "length" && declared.is_some_and(|d| d.ends_with("[]"))
}

pub(super) fn is_standard_property(
    name: &str,
    receiver_type: Option<&str>,
    arguments: &[String],
) -> bool {
    name == "getProperty"
        && receiver_type == Some("java.lang.System")
        && !arguments.is_empty()
        && arguments.len() <= 2
        && STANDARD_KEYS.contains(&arguments[0].as_str())
}

pub(super) fn is_request_uri(name: &str, has_receiver: bool, arguments: &[String]) -> bool {
    has_receiver && name == "getRequestURI" && arguments.is_empty()
}

pub(super) fn is_decoded_request_uri(
    name: &str,
    receiver_type: Option<&str>,
    arguments: &[String],
) -> bool {
    let decoder = receiver_type.is_some_and(|t| {
        t == "java.net.URLDecoder" || t == "org.springframework.web.util.UriUtils"
    });
    name == "decode"
        && decoder
        && arguments
            .first()
            .is_some_and(|a| REQUEST_URI_CALL.is_whole_match(a))
}
