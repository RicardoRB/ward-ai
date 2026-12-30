//! The project model of TypeScript and JavaScript files: modules, imports and exports, and the
//! manifests (`package.json`, `pnpm-workspace.yaml`, tool configs) that name the packages a project
//! declares and uses. Each fact is read from the syntax tree of one file or from the text of one
//! manifest; the project checks join them over the files.
pub mod aliases;
pub mod build_output;
pub mod catalogs;
pub mod commands;
pub mod config_text;
pub mod dynamic_paths;
pub mod entries;
pub mod frameworks;
pub mod implicit;
pub mod imports;
pub mod jsdoc;
pub mod jsonc;
pub mod loads;
pub mod manifest;
pub mod manifests;
pub mod version_range;
pub mod members;
pub mod modules;
pub mod occurrences;
pub mod paths;
pub mod started;
pub mod svelte_aliases;
pub(crate) mod tokens;
pub mod tool_commands;
pub mod usage;

use std::collections::{BTreeMap, BTreeSet};
use tokens::{IDENTIFIER, Tokens, signed};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The configs read as text for the globals they declare, beside the package manifests.
const TEXT_CONFIGS: [&str; 11] = [
    "package.json",
    "pnpm-workspace.yaml",
    "index.html",
    "biome.json",
    "biome.jsonc",
    ".eslintrc",
    ".mocharc.json",
    ".mocharc.js",
    ".mocharc.cjs",
    "vitest.workspace.ts",
    "vitest.workspace.js",
];

/// The manifest names that the TypeScript and JavaScript project checks read, for the
/// `FrontendSupport` of both languages: the package manifests, the pnpm workspace, the configs read
/// for their globals, and every config [`implicit`] reads (a `prefix*suffix` glob for the tsconfig
/// variants).
#[must_use]
pub fn manifest_names() -> BTreeSet<String> {
    TEXT_CONFIGS
        .iter()
        .map(|name| (*name).to_owned())
        .chain(implicit::config_file_names())
        .collect()
}

/// How many times each identifier appears in `tree`, a declaration included.
#[must_use]
pub fn identifier_counts(tree: &SyntaxNode) -> BTreeMap<String, usize> {
    let tokens = Tokens::of(tree);
    let mut counts = BTreeMap::new();
    for i in 0..signed(tokens.len()) {
        if tokens.kind(i) == IDENTIFIER {
            *counts.entry(tokens.text(i).to_owned()).or_insert(0) += 1;
        }
    }
    counts
}
