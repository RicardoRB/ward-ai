//! What a rule run over TypeScript or JavaScript files knows besides the tree: scopes with the
//! globals of the language, the control flow that dataflow and taint rules read, and the
//! manifests the project checks read.

use crate::domain::flow::NodeControlFlow;
use crate::domain::project::implicit::config_file_names;
use crate::domain::scopes::NodeScopes;
use crate::infrastructure::builtins::NodeBuiltins;
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::rule::RuleCapability;

/// The manifests of [`node_manifests`] that configure nothing: they only name files the project
/// runs, so the rules over the whole project alone read them.
pub const NAMING_FILES: [&str; 2] = ["README.md", "index.html"];

/// The configs read as text for what they declare (no-undef knows their globals), besides the
/// config files of the implicit-use table, and the README files whose code blocks name the files a
/// project runs.
const MANIFESTS: [&str; 30] = [
    "package.json",
    // what other configs extend; the reader of the scopes matches no `tsconfig.*.json` pattern
    "tsconfig.base.json",
    "README.md",
    "deno.json",
    "deno.jsonc",
    "deno.*.json",
    "pnpm-workspace.yaml",
    "turbo.json",
    "turbo.jsonc",
    "index.html",
    "biome.json",
    "biome.jsonc",
    ".eslintrc",
    ".mocharc.json",
    ".mocharc.js",
    ".mocharc.cjs",
    "vitest.workspace.ts",
    "vitest.workspace.js",
    // the `kit.alias` of SvelteKit names project paths, not packages
    "svelte.config.js",
    "svelte.config.mjs",
    "svelte.config.cjs",
    "svelte.config.ts",
    // read for the packages and files they run: MDX and CSS imports, CI workflows and composite
    // actions, Git hooks, shell scripts
    "*.mdx",
    "*.css",
    ".github/workflows/*.yml",
    ".github/workflows/*.yaml",
    ".github/actions/*/action.yml",
    ".github/actions/*/action.yaml",
    "*.sh",
    ".husky/*",
];

/// The manifest names the TypeScript and JavaScript project checks read.
#[must_use]
pub fn node_manifests() -> BTreeSet<String> {
    let mut names = config_file_names();
    names.extend(MANIFESTS.map(str::to_owned));
    names
}

/// The support of the TypeScript frontend; its project checks also read the JavaScript files.
#[must_use]
pub fn typescript_support(frontend: Arc<dyn LanguageFrontend>) -> FrontendSupport {
    support(AnalysisLanguage::TypeScript, frontend, NodeBuiltins::typescript(), NodeControlFlow::new())
        .with_project_languages([AnalysisLanguage::JavaScript])
}

/// The support of the JavaScript frontend.
#[must_use]
pub fn javascript_support(frontend: Arc<dyn LanguageFrontend>) -> FrontendSupport {
    support(AnalysisLanguage::JavaScript, frontend, NodeBuiltins::javascript(), NodeControlFlow::without_project())
}

fn support(
    language: AnalysisLanguage,
    frontend: Arc<dyn LanguageFrontend>,
    builtins: NodeBuiltins,
    flow: NodeControlFlow,
) -> FrontendSupport {
    FrontendSupport::new(language, frontend)
        .with_scopes(Arc::new(NodeScopes::new(Arc::new(builtins))))
        .with_flow(Arc::new(flow))
        .with_capabilities([
            RuleCapability::Symbols,
            RuleCapability::Cfg,
            RuleCapability::Dataflow,
            RuleCapability::Taint,
            RuleCapability::Scopes,
        ])
        .with_manifests(node_manifests())
}
