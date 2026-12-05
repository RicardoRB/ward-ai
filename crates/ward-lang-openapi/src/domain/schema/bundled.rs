//! The JSON Schemas of OpenAPI documents that ship with Ward, read once and found by their id.
use super::pointers::Pointers;
use super::validator::RefResolver;
use crate::domain::document::{DocNode, parse_doc_node};
use std::collections::HashMap;
use std::sync::LazyLock;

const DIRECTORY: &str = "/openapi/schemas/";

/// The bundled files in the order they are read: the name and the text.
const FILES: [(&str, &str); 15] = [
    ("oas-3.0.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/oas-3.0.json")),
    ("oas-3.1.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/oas-3.1.json")),
    ("oas-3.1-dialect.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/oas-3.1-dialect.json")),
    ("oas-3.1-meta.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/oas-3.1-meta.json")),
    ("stoplight-2020-12.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/stoplight-2020-12.json")),
    ("stoplight-2020-12-validation.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/stoplight-2020-12-validation.json")),
    ("json-schema-2020-12.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12.json")),
    ("json-schema-2020-12-core.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12-core.json")),
    ("json-schema-2020-12-validation.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12-validation.json")),
    ("json-schema-draft-04.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-draft-04.json")),
    ("json-schema-2020-12-applicator.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12-applicator.json")),
    ("json-schema-2020-12-unevaluated.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12-unevaluated.json")),
    ("json-schema-2020-12-meta-data.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12-meta-data.json")),
    ("json-schema-2020-12-format-annotation.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12-format-annotation.json")),
    ("json-schema-2020-12-content.json", include_str!("../../../../../ward-lang-openapi/src/main/resources/openapi/schemas/json-schema-2020-12-content.json")),
];

struct Registry {
    by_file: HashMap<String, DocNode>,
    by_id: HashMap<String, DocNode>,
}

static REGISTRY: LazyLock<Registry> = LazyLock::new(read_all);

fn read_all() -> Registry {
    let mut by_file = HashMap::new();
    let mut by_id = HashMap::new();
    for (name, text) in FILES {
        let file = format!("{DIRECTORY}{name}");
        let root = parse_doc_node(&file, text).expect("a bundled schema is valid JSON");
        if let Some(id) = declared_id(&root) {
            by_id.insert(id, root.clone());
        }
        by_file.insert(file, root);
    }
    Registry { by_file, by_id }
}

fn declared_id(root: &DocNode) -> Option<String> {
    root.string("$id").or_else(|| root.string("id")).map(str::to_owned)
}

fn bundled(name: &str) -> DocNode {
    REGISTRY
        .by_file
        .get(&format!("{DIRECTORY}{name}"))
        .expect("a bundled schema is registered")
        .clone()
}

/// The JSON Schemas of OpenAPI documents that ship with Ward.
pub struct BundledSchemas;

impl BundledSchemas {
    /// The schema of OpenAPI 3.0 documents.
    #[must_use]
    pub fn oas30() -> DocNode {
        bundled("oas-3.0.json")
    }

    /// The schema of OpenAPI 3.1 documents.
    #[must_use]
    pub fn oas31() -> DocNode {
        bundled("oas-3.1.json")
    }

    /// The JSON Schema 2020-12 meta-schema, which a schema of OpenAPI 3.1 must satisfy.
    #[must_use]
    pub fn json_schema_2020() -> DocNode {
        bundled("json-schema-2020-12.json")
    }

    /// The JSON Schema draft 4 meta-schema, which a schema of OpenAPI 3.0 must satisfy.
    #[must_use]
    pub fn json_schema_draft4() -> DocNode {
        bundled("json-schema-draft-04.json")
    }

    /// Follows `$ref` and `$dynamicRef` between the bundled schemas.
    #[must_use]
    pub fn resolver() -> BundledResolver {
        BundledResolver
    }
}

/// Finds a reference by the id of a resource and a pointer into it.
#[derive(Debug, Clone, Copy, Default)]
pub struct BundledResolver;

impl RefResolver for BundledResolver {
    fn resolve(&self, holder: &DocNode) -> Option<DocNode> {
        find(&holder.file, holder.string("$ref")?)
    }

    fn dynamic(&self, anchor: &str, scope: &[String]) -> Option<DocNode> {
        scope
            .iter()
            .filter_map(|file| REGISTRY.by_file.get(file))
            .find(|root| root.string("$dynamicAnchor") == Some(anchor))
            .cloned()
    }
}

fn find(file: &str, reference: &str) -> Option<DocNode> {
    let (id, pointer) = reference.split_once('#').unwrap_or((reference, ""));
    let root = if id.is_empty() {
        REGISTRY.by_file.get(file)?
    } else {
        REGISTRY.by_id.get(&absolute(file, id))?
    };
    if pointer.starts_with('/') {
        Pointers::at(root, &decode(pointer))
    } else {
        Some(root.clone())
    }
}

/// Resolves a relative reference against the id of the resource it is written in.
///
/// shortcut: only the path forms the bundled schemas use (`meta/core`, `/x`); upgrade when a
/// bundled schema writes a query or a network-path reference.
fn absolute(file: &str, id: &str) -> String {
    let base = REGISTRY.by_file.get(file).and_then(declared_id);
    match base {
        Some(base) if !id.contains(':') => join(&base, id),
        _ => id.to_owned(),
    }
}

fn join(base: &str, relative: &str) -> String {
    let base = base.split('#').next().unwrap_or(base);
    let authority_end = base
        .find("://")
        .map_or(0, |scheme| base[scheme + 3..].find('/').map_or(base.len(), |at| scheme + 3 + at));
    if relative.starts_with('/') {
        return format!("{}{relative}", &base[..authority_end]);
    }
    let directory_end = base.rfind('/').map_or(authority_end, |at| at.max(authority_end));
    let mut segments: Vec<&str> = base[authority_end..directory_end]
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let mut rest: Vec<&str> = Vec::new();
    for segment in relative.split('/') {
        match segment {
            "." => {}
            ".." => {
                segments.pop();
            }
            other => rest.push(other),
        }
    }
    segments.extend(rest);
    format!("{}/{}", &base[..authority_end], segments.join("/"))
}

/// Decodes a percent-encoded pointer the way `URLDecoder` does, including `+` as a space.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(value)) => {
                out.push(value);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
