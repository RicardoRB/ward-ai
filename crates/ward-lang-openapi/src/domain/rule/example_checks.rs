//! Checks values against schemas for one run of an example rule and collects the findings.
use super::schema_problems::SchemaProblems;
use super::{OpenApiFinding, findings};
use crate::domain::document::{DocNode, OpenApiDocument};
use crate::domain::schema::{Dialect, JsonSchemaValidator, Pointers, Relax, SchemaMessages};
use std::collections::HashSet;

const CONTAINERS: [&str; 3] = ["content", "headers", "parameters"];

/// The findings of one run of an example rule.
pub(super) struct ExampleChecks<'a> {
    document: &'a OpenApiDocument,
    findings: Vec<OpenApiFinding>,
}

impl<'a> ExampleChecks<'a> {
    pub(super) fn new(document: &'a OpenApiDocument) -> Self {
        Self {
            document,
            findings: Vec::new(),
        }
    }

    /// Adds a finding of the rule itself.
    pub(super) fn add(&mut self, finding: OpenApiFinding) {
        self.findings.push(finding);
    }

    /// The findings so far.
    pub(super) fn into_findings(self) -> Vec<OpenApiFinding> {
        self.findings
    }

    /// Checks `value`, which a document wrote as the `property` of a node.
    pub(super) fn validate(&mut self, schema: &DocNode, value: &DocNode, property: &str, relax: Relax) {
        if self.cyclic(schema, &mut HashSet::new()) {
            return;
        }
        if let Some(problem) = SchemaProblems::new(self.document).of(schema) {
            self.findings.push(findings::at(value, problem));
            return;
        }
        let document = self.document;
        let resolver = move |holder: &DocNode| document.target(holder).map(|target| document.resolve(target).clone());
        let dialect = if document.is_version31() { Dialect::Draft2020 } else { Dialect::Draft4 };
        let Ok(errors) = JsonSchemaValidator::new(dialect, false, &resolver)
            .relaxing(relax)
            .validate(schema, value)
        else {
            return;
        };
        for message in SchemaMessages::format(&errors, value, &[property.to_owned()]) {
            let target = closest(value, &message.path);
            self.findings.push(findings::at(&target, message.text));
        }
    }

    /// Tells whether the schema contains itself, which Spectral leaves as an unresolved ref.
    fn cyclic<'n>(&'n self, node: &'n DocNode, on_path: &mut HashSet<&'n DocNode>) -> bool {
        let resolved = self.document.resolve(node);
        if !on_path.insert(resolved) {
            return true;
        }
        let found = resolved.children().into_iter().any(|child| self.cyclic(child, on_path));
        on_path.remove(resolved);
        found
    }
}

/// The node at `path` below `root`, or the deepest one that exists.
fn closest(root: &DocNode, path: &[String]) -> DocNode {
    let mut current = root.clone();
    for raw in path {
        match Pointers::child(&current, &raw.replace("~1", "/").replace("~0", "~")) {
            Some(next) => current = next,
            None => break,
        }
    }
    current
}

/// Tells whether the node is below a section whose examples a rule reads.
pub(super) fn inside(path: &[String], schemas_too: bool) -> bool {
    let in_schemas = schemas_too
        && path.len() > 2
        && path[0] == "components"
        && path[1] == "schemas";
    in_schemas
        || path[..path.len().saturating_sub(1)]
            .iter()
            .any(|name| CONTAINERS.contains(&name.as_str()))
}

/// What a request or a response may leave out of `required`, by where the node is.
pub(super) fn relax(path: &[String]) -> Relax {
    if starts(path, &["components", "requestBodies"])
        || starts(path, &["paths", "*", "*", "requestBody"])
    {
        Relax::ReadOnly
    } else if starts(path, &["components", "responses"])
        || starts(path, &["paths", "*", "*", "responses"])
    {
        Relax::WriteOnly
    } else {
        Relax::None
    }
}

fn starts(path: &[String], prefix: &[&str]) -> bool {
    path.len() >= prefix.len()
        && prefix
            .iter()
            .zip(path)
            .all(|(expected, actual)| *expected == "*" || expected == actual)
}
