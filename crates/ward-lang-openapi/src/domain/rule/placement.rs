//! The rules about where an object may appear: callbacks, webhooks and examples.
use super::{OpenApiFinding, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-1-callbacks-in-webhook", callbacks_in_webhook),
    ("oas3-1-servers-in-webhook", servers_in_webhook),
    ("oas3-callbacks-in-callbacks", callbacks_in_callbacks),
    ("oas3-examples-value-or-external-value", example_value),
];

const CALLBACKS: &str = "callbacks";
const EXAMPLES: &str = "examples";
const SERVERS: &str = "servers";

/// `oas3-callbacks-in-callbacks`: a callback defines no callbacks of its own.
pub(super) fn callbacks_in_callbacks(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for operation in document.parts().operations() {
        for callback in children(document, operation.node, Some(CALLBACKS)) {
            for expression in children(document, callback, None) {
                for item in children(document, expression, None) {
                    if let Some(nested) = document.get(item, CALLBACKS, View::Resolved) {
                        found.push(findings::at(nested, "Callbacks should not be defined within a callback"));
                    }
                }
            }
        }
    }
    found
}

/// `oas3-1-servers-in-webhook`: a webhook defines no servers.
pub(super) fn servers_in_webhook(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let message = "Servers should not be defined in a webhook.";
    let Some(webhooks) = webhooks(document) else {
        return Vec::new();
    };
    let mut found: Vec<OpenApiFinding> = webhooks
        .get(SERVERS)
        .map(|servers| findings::at(servers, message))
        .into_iter()
        .collect();
    found.extend(
        webhook_operations(document, webhooks)
            .into_iter()
            .filter_map(|operation| document.get(operation, SERVERS, View::Resolved))
            .map(|servers| findings::at(servers, message)),
    );
    found
}

/// `oas3-1-callbacks-in-webhook`: a webhook defines no callbacks.
pub(super) fn callbacks_in_webhook(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let Some(webhooks) = webhooks(document) else {
        return Vec::new();
    };
    webhook_operations(document, webhooks)
        .into_iter()
        .filter_map(|operation| document.get(operation, CALLBACKS, View::Resolved))
        .map(|callbacks| findings::at(callbacks, "Callbacks should not be defined in a webhook."))
        .collect()
}

fn webhook_operations<'a>(document: &'a OpenApiDocument, webhooks: &'a DocNode) -> Vec<&'a DocNode> {
    children(document, webhooks, None)
        .into_iter()
        .flat_map(|item| children(document, item, None))
        .collect()
}

fn webhooks(document: &OpenApiDocument) -> Option<&DocNode> {
    if document.is_version31() {
        document.get(document.root(), "webhooks", View::Resolved)
    } else {
        None
    }
}

/// `oas3-examples-value-or-external-value`: an example has one of the two, not both.
pub(super) fn example_value(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let parts = document.parts();
    let mut examples: Vec<&DocNode> = parts
        .component(EXAMPLES)
        .iter()
        .map(|component| document.resolve(&component.value))
        .collect();
    for section in ["parameters", "headers"] {
        for component in parts.component(section) {
            examples.extend(examples_of(document, &component.value));
        }
    }
    examples.extend(path_examples(document));
    examples
        .into_iter()
        .filter(|example| example.kind == Kind::Object)
        .filter(|example| example.get("value").is_some() == example.get("externalValue").is_some())
        .map(|example| {
            findings::at(example, "Examples must have either \"value\" or \"externalValue\" field.")
        })
        .collect()
}

fn path_examples(document: &OpenApiDocument) -> Vec<&DocNode> {
    let mut examples = Vec::new();
    for path in document.parts().paths() {
        for item in children(document, document.resolve(&path.value), None) {
            for container in ["content", "parameters", "headers"] {
                examples.extend(holders(document, item, container));
            }
        }
    }
    examples
}

fn holders<'a>(document: &'a OpenApiDocument, item: &'a DocNode, container: &str) -> Vec<&'a DocNode> {
    nodes::named(document, item, container)
        .into_iter()
        .flat_map(|found| children(document, found, None))
        .flat_map(|holder| examples_of(document, holder))
        .collect()
}

fn examples_of<'a>(document: &'a OpenApiDocument, holder: &'a DocNode) -> Vec<&'a DocNode> {
    document
        .get(holder, EXAMPLES, View::Resolved)
        .map(|map| children(document, map, None))
        .unwrap_or_default()
}

/// The values of an object or the items of an array, each read as its target; with a `key`, those
/// of the child at that key.
fn children<'a>(
    document: &'a OpenApiDocument,
    node: &'a DocNode,
    key: Option<&str>,
) -> Vec<&'a DocNode> {
    let resolved = document.resolve(node);
    let parent = match key {
        None => Some(resolved),
        Some(name) => document.get(resolved, name, View::Resolved),
    };
    parent
        .map(|owner| owner.children().into_iter().map(|child| document.resolve(child)).collect())
        .unwrap_or_default()
}
