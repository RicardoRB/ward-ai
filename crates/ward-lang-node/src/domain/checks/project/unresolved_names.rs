//! Reports a named import of a project file that names nothing the file exports, as Biome reports an
//! unresolved import of a name: `import { fooo } from "./foo"` when `./foo` has no `fooo`. A specifier
//! that resolves to no file is the business of `knip-unresolved`.
//!
//! A name counts as exported when it is written anywhere in the file as an identifier or a string
//! (a declaration, a destructuring, a generator, a list entry), so only a name the file never writes
//! is reported. A file with no sound answer is skipped: one that uses CommonJS (`module` or
//! `exports`), writes `export =`, documents a `@typedef` or `@callback` (which export a type to
//! TypeScript importers), or star-re-exports a module that is not a file of the project.

use super::reported;
use super::symbols::Project;
use crate::domain::project::modules::{STAR_EXPORT, scan};
use crate::domain::project::tokens::{IDENTIFIER, STRING, Tokens, signed, unquote};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const OPAQUE_TAGS: [&str; 2] = ["@typedef", "@callback"];

/// The check; `{value}` of the message is the imported name.
#[derive(Debug, Clone)]
pub struct UnresolvedNameCheck {
    message: String,
}

impl UnresolvedNameCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for UnresolvedNameCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let project = Project::new(trees, files);
        let mut found = Vec::new();
        for from in trees.keys() {
            for import in project.named_imports(from) {
                let mut seen = BTreeSet::new();
                if Provides::of(&project, import.target, &import.name.member, &mut seen) == Provides::No {
                    found.push(reported(from, import.name.span, &self.message, &import.name.member));
                }
            }
        }
        found
    }
}

/// Whether a file can export a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Provides {
    No,
    Maybe,
}

impl Provides {
    fn of<'t>(project: &Project<'t>, path: &'t str, name: &str, seen: &mut BTreeSet<&'t str>) -> Self {
        if !seen.insert(path) {
            return Self::No;
        }
        let tree = &project.trees[path];
        if writes(tree, name) || is_opaque(tree) {
            log::debug!("event=export_assumed_present file={path} name={name}");
            return Self::Maybe;
        }
        for export in scan(tree).exports {
            let Some(source) = export.name.strip_prefix(STAR_EXPORT) else { continue };
            match project.target(path, source) {
                Some(next) if Self::of(project, next, name, seen) == Self::No => {}
                _ => return Self::Maybe,
            }
        }
        Self::No
    }
}

/// Whether the file writes `name` as a word or a string literal.
fn writes(tree: &SyntaxNode, name: &str) -> bool {
    let tokens = Tokens::of(tree);
    (0..signed(tokens.len())).any(|i| {
        // a keyword such as `infer` or `type` can be an exported name, so any token of that text counts
        (tokens.kind(i) != STRING && tokens.text(i) == name) || (tokens.kind(i) == STRING && unquote(tokens.text(i)) == name)
    })
}

/// Whether the file's exports cannot be read from its names alone.
fn is_opaque(tree: &SyntaxNode) -> bool {
    let tokens = Tokens::of(tree);
    let commonjs = (0..signed(tokens.len()))
        .any(|i| tokens.kind(i) == IDENTIFIER && matches!(tokens.text(i), "module" | "exports"));
    let assigned = (0..signed(tokens.len())).any(|i| tokens.is_keyword(i, "export") && tokens.text(i + 1) == "=");
    commonjs || assigned || documents_types(tree)
}

fn documents_types(node: &SyntaxNode) -> bool {
    (node.kind == "comment"
        && node.fields.get("text").is_some_and(|text| OPAQUE_TAGS.iter().any(|tag| text.contains(tag))))
        || node.children.iter().any(documents_types)
}
