//! Runs an OpenAPI rule as a check over the whole run. A rule's answer can depend on referenced
//! files, so it is a project check: it builds the document of each entry file (a file with an
//! `openapi` key) from every tree of the run, once per run, never per unit. A document that does
//! not load runs no rule; the gate reports why.
use crate::domain::document::from_trees;
use crate::domain::rule::{OpenApiFinding, OpenApiRule};
use crate::domain::yaml::syntax;
use std::collections::{BTreeMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const ENTRY_KEY: &str = "openapi";

/// One OpenAPI rule as a project check.
pub struct OpenApiProjectCheck {
    rule: OpenApiRule,
}

impl OpenApiProjectCheck {
    /// The check of `rule`.
    #[must_use]
    pub fn new(rule: OpenApiRule) -> Self {
        Self { rule }
    }

    fn run(&self, entry: &str, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let loaded = from_trees(entry, trees);
        loaded
            .document
            .map(|document| (self.rule)(&document).into_iter().map(into_match).collect())
            .unwrap_or_default()
    }
}

impl ProjectCheck for OpenApiProjectCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let mut seen = HashSet::new();
        let mut matches: Vec<ProjectMatch> = Vec::new();
        for (path, tree) in trees {
            if is_entry(tree) {
                for found in self.run(path, trees) {
                    if seen.insert(key(&found)) {
                        matches.push(found);
                    }
                }
            }
        }
        matches.sort_by(order);
        matches
    }
}

fn key(found: &ProjectMatch) -> String {
    format!("{}\u{0}{:?}\u{0}{}", found.path, found.span, found.message)
}

fn order(left: &ProjectMatch, right: &ProjectMatch) -> std::cmp::Ordering {
    let position = |found: &ProjectMatch| {
        found
            .span
            .map_or((0, 0), |span| (span.start_line(), span.start_column()))
    };
    left.path
        .cmp(&right.path)
        .then_with(|| position(left).cmp(&position(right)))
        .then_with(|| left.message.cmp(&right.message))
}

fn into_match(finding: OpenApiFinding) -> ProjectMatch {
    ProjectMatch {
        path: finding.file,
        span: Some(finding.span),
        message: finding.message,
    }
}

fn is_entry(root: &SyntaxNode) -> bool {
    root.kind == syntax::OBJECT
        && root.children.iter().any(|entry| {
            entry
                .children
                .first()
                .and_then(|key| key.fields.get(syntax::VALUE))
                .is_some_and(|name| name == ENTRY_KEY)
        })
}
