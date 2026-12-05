//! The rules that compare a schema of the base with the same schema of the revision, one rule per
//! place a schema can be (request body, request property, parameter, response body, response
//! property, response header) and kind of change.
use super::changes::{Direction, SchemaChange, SchemaDiff, SchemaSides};
use super::schema_sites::{self, Site};
use super::{BreakingFinding, BreakingRule, DocumentPair, schema_kinds};

/// How much of a schema a place looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Depth {
    /// The schema itself.
    Root,
    /// The schemas below it.
    Below,
    /// Both.
    Both,
}

/// A place of schemas: the id prefix, how to find them and whether it looks below the root.
#[derive(Debug, Clone, Copy)]
enum Place {
    RequestBody,
    RequestProperty,
    RequestParameter,
    RequestParameterProperty,
    RequestHeaderProperty,
    ResponseBody,
    ResponseProperty,
    ResponseHeader,
}

const PLACES: [Place; 8] = [
    Place::RequestBody,
    Place::RequestProperty,
    Place::RequestParameter,
    Place::RequestParameterProperty,
    Place::RequestHeaderProperty,
    Place::ResponseBody,
    Place::ResponseProperty,
    Place::ResponseHeader,
];

impl Place {
    fn prefix(self) -> &'static str {
        match self {
            Self::RequestBody => "request-body",
            Self::RequestProperty => "request-property",
            Self::RequestParameter => "request-parameter",
            Self::RequestParameterProperty => "request-parameter-property",
            Self::RequestHeaderProperty => "request-header-property",
            Self::ResponseBody => "response-body",
            Self::ResponseProperty => "response-property",
            Self::ResponseHeader => "response-header",
        }
    }

    fn direction(self) -> Direction {
        match self {
            Self::ResponseBody | Self::ResponseProperty | Self::ResponseHeader => {
                Direction::Response
            }
            _ => Direction::Request,
        }
    }

    fn depth(self) -> Depth {
        match self {
            Self::RequestBody | Self::RequestParameter | Self::ResponseBody | Self::ResponseHeader => {
                Depth::Root
            }
            Self::RequestHeaderProperty => Depth::Both,
            _ => Depth::Below,
        }
    }

    fn sites(self, pair: &DocumentPair) -> Vec<Site> {
        match self {
            Self::RequestBody | Self::RequestProperty => schema_sites::request_bodies(pair),
            Self::RequestParameter | Self::RequestParameterProperty => {
                schema_sites::parameters(pair, false)
            }
            Self::RequestHeaderProperty => schema_sites::parameters(pair, true),
            Self::ResponseBody | Self::ResponseProperty => schema_sites::response_bodies(pair),
            Self::ResponseHeader => schema_sites::headers(pair),
        }
    }
}

/// The checks with an id of their own: the id, the place they report in and the kind of change.
const IRREGULAR: [(&str, Place, &str); 10] = [
    ("new-required-request-property", Place::RequestProperty, "new-required"),
    (
        "request-required-property-became-not-read-only",
        Place::RequestProperty,
        "became-not-read-only",
    ),
    ("response-header-type-changed", Place::ResponseHeader, "header-type-changed"),
    (
        "new-required-request-property-with-default",
        Place::RequestProperty,
        "new-required-with-default",
    ),
    ("response-required-property-removed", Place::ResponseProperty, "required-removed"),
    ("response-mediatype-became-not-enum", Place::ResponseBody, "became-not-enum"),
    ("response-mediatype-enum-value-added", Place::ResponseBody, "enum-value-added"),
    (
        "response-required-property-became-write-only",
        Place::ResponseProperty,
        "became-write-only",
    ),
    (
        "request-parameter-property-type-specialized",
        Place::RequestParameterProperty,
        "type-changed",
    ),
    ("new-required-request-header-property", Place::RequestHeaderProperty, "new-required"),
];

/// The schema rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    let mut rules = Vec::new();
    for place in PLACES {
        for kind in schema_kinds::of(place.prefix()) {
            let id = format!("{}-{kind}", place.prefix());
            rules.push(rule(&id, place, kind));
        }
    }
    for (id, place, kind) in IRREGULAR {
        rules.push(rule(id, place, kind));
    }
    rules
}

fn rule(id: &str, place: Place, kind: &'static str) -> BreakingRule {
    let owned = id.to_owned();
    BreakingRule::new(id, move |pair| findings(pair, place, kind, &owned))
}

fn findings(pair: &DocumentPair, place: Place, kind: &str, id: &str) -> Vec<BreakingFinding> {
    let sides = SchemaSides::new(pair, place.direction());
    let mut findings = Vec::new();
    for site in place.sites(pair) {
        for change in changes(&sides, place, &site) {
            if change.kind == kind {
                findings.push(finding(id, &site, &change));
            }
        }
    }
    findings
}

fn changes(sides: &SchemaSides, place: Place, site: &Site) -> Vec<SchemaChange> {
    let mut changes = Vec::new();
    if place.depth() != Depth::Below {
        changes.extend(SchemaDiff::root(sides, &site.base, &site.revision));
    }
    if place.depth() != Depth::Root {
        changes.extend(SchemaDiff::below(sides, &site.base, &site.revision));
        changes.extend(SchemaDiff::required(sides, &site.base, &site.revision));
    }
    changes
}

fn finding(id: &str, site: &Site, change: &SchemaChange) -> BreakingFinding {
    BreakingFinding::on(
        id,
        &site.operation.method,
        &site.operation.path,
        &change.at,
        &change.kind.replace('-', " "),
    )
}
