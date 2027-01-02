//! The rules that forbid script-like content in the descriptions and titles of a document.
use super::{OpenApiFinding, findings};
use crate::domain::document::{Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("no-eval-in-markdown", no_eval),
    ("no-script-tags-in-markdown", no_script_tags),
];

const KEYS: [&str; 2] = ["description", "title"];

/// `no-eval-in-markdown`: no description or title contains `eval(`.
pub(super) fn no_eval(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    forbidden(document, "eval(", "Markdown descriptions must not have \"eval(\".")
}

/// `no-script-tags-in-markdown`: no description or title contains `<script`.
pub(super) fn no_script_tags(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    forbidden(document, "<script", "Markdown descriptions must not have \"<script>\" tags.")
}

fn forbidden(document: &OpenApiDocument, needle: &str, message: &str) -> Vec<OpenApiFinding> {
    document
        .walk(View::Resolved)
        .into_iter()
        .filter(|node| node.kind == Kind::Object)
        .flat_map(|node| node.entries.iter())
        .filter(|entry| KEYS.contains(&entry.key.as_str()))
        .filter(|entry| entry.value.kind == Kind::String && entry.value.text.contains(needle))
        .map(|entry| findings::at(&entry.value, message))
        .collect()
}
