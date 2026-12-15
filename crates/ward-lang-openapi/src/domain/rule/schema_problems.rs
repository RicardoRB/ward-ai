//! What ajv says about a schema before it uses it: that it is not a schema, or cannot compile.
use super::nodes;
use crate::domain::document::{DocNode, Entry, Kind, NodeData, OpenApiDocument};
use crate::domain::schema::{BundledSchemas, Dialect, JsonSchemaValidator};
use ward_analysis_engine::domain::regex::JavaRegex;

/// Reads the problems of a schema in the context of a document.
pub(super) struct SchemaProblems<'a> {
    document: &'a OpenApiDocument,
}

impl<'a> SchemaProblems<'a> {
    pub(super) fn new(document: &'a OpenApiDocument) -> Self {
        Self { document }
    }

    /// The message of the first problem of `schema`, with every reference followed.
    pub(super) fn of(&self, schema: &DocNode) -> Option<String> {
        let compiled = self.inlined(schema);
        let invalid = self.invalid(&compiled);
        if invalid.is_empty() {
            compile_problem(&compiled)
        } else {
            Some(format!("schema is invalid: {invalid}"))
        }
    }

    /// The schema with every reference replaced by its target, which is what Spectral validates.
    fn inlined(&self, node: &DocNode) -> DocNode {
        let resolved = self.document.resolve(node);
        DocNode::new(NodeData {
            kind: resolved.kind,
            text: resolved.text.clone(),
            file: resolved.file.clone(),
            pointer: resolved.pointer.clone(),
            span: resolved.span,
            key_span: resolved.key_span,
            entries: resolved
                .entries
                .iter()
                .map(|entry| Entry {
                    key: entry.key.clone(),
                    key_span: entry.key_span,
                    value: self.inlined(&entry.value),
                    numeric_key: entry.numeric_key,
                })
                .collect(),
            items: resolved.items.iter().map(|item| self.inlined(item)).collect(),
        })
    }

    /// What ajv says when the schema is not a valid schema of the dialect; empty when it is.
    fn invalid(&self, schema: &DocNode) -> String {
        let current = self.document.is_version31();
        let resolver = BundledSchemas::resolver();
        let (dialect, meta) = if current {
            (Dialect::Draft2020, BundledSchemas::json_schema_2020())
        } else {
            (Dialect::Draft4, BundledSchemas::json_schema_draft4())
        };
        let Some(meta) = meta else {
            return String::new();
        };
        let problems = JsonSchemaValidator::new(dialect, false, &resolver)
            .without_formats()
            .validate(&meta, schema)
            .unwrap_or_default();
        let lines: Vec<String> = problems
            .iter()
            .map(|problem| format!("data{} {}", problem.instance_path, problem.message))
            .collect();
        lines.join(", ")
    }
}

/// What ajv throws while compiling a schema whose keyword has a value it cannot use.
fn compile_problem(schema: &DocNode) -> Option<String> {
    for located in nodes::raw(schema) {
        if located.node.get("format").is_some_and(|format| format.kind != Kind::String) {
            return Some("format value must be [\"string\"]".to_owned());
        }
        let pattern = located.node.string("pattern");
        if let Some(Err(error)) = pattern.map(JavaRegex::new) {
            return Some(format!(
                "Invalid regular expression: /{}/: {}",
                pattern.unwrap_or_default(),
                describe(error.reason())
            ));
        }
    }
    None
}

fn describe(reason: &str) -> String {
    let lower = reason.to_ascii_lowercase();
    if lower.contains("without closing") || lower.contains("unclosed group") {
        "Unterminated group".to_owned()
    } else if lower.contains("target of repeat") || lower.contains("nothing to repeat") || lower.contains("quantifier") {
        "Nothing to repeat".to_owned()
    } else if lower.contains("unopened") || lower.contains("without opening") || lower.contains("unmatched") {
        "Unmatched ')'".to_owned()
    } else if lower.contains("character class") {
        "Unterminated character class".to_owned()
    } else {
        reason.to_owned()
    }
}
