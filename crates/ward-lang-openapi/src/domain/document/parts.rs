//! The standard places of an OpenAPI document.
use super::{DocNode, Entry, OpenApiDocument};

const METHODS: [&str; 8] = ["get", "put", "post", "delete", "options", "head", "patch", "trace"];

/// One operation of a path item.
#[derive(Debug, Clone)]
pub struct Operation<'a> {
    /// The path key, such as `/pets`.
    pub path: &'a str,
    /// The lower-case HTTP method.
    pub method: &'a str,
    /// The (resolved) path item the operation is in.
    pub path_item: &'a DocNode,
    /// The (resolved) operation object.
    pub node: &'a DocNode,
}

/// The standard places of an [`OpenApiDocument`]; each accessor is empty when the part is missing.
pub struct OpenApiParts<'a> {
    document: &'a OpenApiDocument,
}

impl<'a> OpenApiParts<'a> {
    pub(super) fn new(document: &'a OpenApiDocument) -> Self {
        Self { document }
    }

    /// The `info` object.
    #[must_use]
    pub fn info(&self) -> Option<&'a DocNode> {
        self.document.root().get("info")
    }

    /// The items of `servers`.
    #[must_use]
    pub fn servers(&self) -> &'a [DocNode] {
        self.items("servers")
    }

    /// The items of `tags`.
    #[must_use]
    pub fn tags(&self) -> &'a [DocNode] {
        self.items("tags")
    }

    /// The items of the top-level `security`.
    #[must_use]
    pub fn security(&self) -> &'a [DocNode] {
        self.items("security")
    }

    /// The path entries of `paths` in file order.
    #[must_use]
    pub fn paths(&self) -> &'a [Entry] {
        self.entries("paths")
    }

    /// The entries of `webhooks` (OpenAPI 3.1) in file order.
    #[must_use]
    pub fn webhooks(&self) -> &'a [Entry] {
        self.entries("webhooks")
    }
}

/// Components and operations.
impl<'a> OpenApiParts<'a> {
    /// The `components` object.
    #[must_use]
    pub fn components(&self) -> Option<&'a DocNode> {
        self.document.root().get("components")
    }

    /// The entries of one components section, such as `schemas`, in file order.
    #[must_use]
    pub fn component(&self, section: &str) -> &'a [Entry] {
        self.components()
            .and_then(|components| components.get(section))
            .map_or(&[], |node| node.entries.as_slice())
    }

    /// Every operation of every path item, in file order of the paths and the methods.
    #[must_use]
    pub fn operations(&self) -> Vec<Operation<'a>> {
        let mut operations = Vec::new();
        for path in self.paths() {
            let item = self.document.resolve(&path.value);
            for method in &item.entries {
                if METHODS.contains(&method.key.as_str()) {
                    operations.push(Operation {
                        path: &path.key,
                        method: &method.key,
                        path_item: item,
                        node: self.document.resolve(&method.value),
                    });
                }
            }
        }
        operations
    }

    fn items(&self, key: &str) -> &'a [DocNode] {
        self.document
            .root()
            .get(key)
            .map_or(&[], |node| node.items.as_slice())
    }

    fn entries(&self, key: &str) -> &'a [Entry] {
        self.document
            .root()
            .get(key)
            .map_or(&[], |node| node.entries.as_slice())
    }
}

/// The items of `parameters` of a path item or an operation.
#[must_use]
pub fn operation_parameters(owner: &DocNode) -> &[DocNode] {
    owner.get("parameters").map_or(&[], |node| node.items.as_slice())
}

/// The `requestBody` of an operation.
#[must_use]
pub fn operation_request_body(operation: &DocNode) -> Option<&DocNode> {
    operation.get("requestBody")
}

/// The response entries of an operation in file order.
#[must_use]
pub fn operation_responses(operation: &DocNode) -> &[Entry] {
    operation.get("responses").map_or(&[], |node| node.entries.as_slice())
}

/// The header entries of a response.
#[must_use]
pub fn operation_headers(response: &DocNode) -> &[Entry] {
    response.get("headers").map_or(&[], |node| node.entries.as_slice())
}
