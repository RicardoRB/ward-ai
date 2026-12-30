//! The entry files and tags that the dead-code rules take as knip documents them: what they keep
//! silent and, beside each, what they still report (#1415).

#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_rules.rs"]
mod rule_fixtures_rules;

use rule_fixtures_rules::{read_rules, rule_paths};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher, RuleEngine};
use ward_analysis_engine::domain::rule::ProjectFiles;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::application::NODE_RULE_FILES;
use ward_lang_node::application::checks::node_providers;
use ward_lang_node::infrastructure::fragment::parse_fragment;
use ward_lang_node::infrastructure::matcher::NodeRuleMatcher;
use ward_lang_node::infrastructure::support::{javascript_support, typescript_support};

/// The `path:line` of each finding of `rule` on a project of `files`; the files that are not
/// sources are its manifests.
fn found(rule: &str, files: &[(&str, &str)]) -> Vec<String> {
    let registry = CheckRegistry::new(node_providers(parse_fragment)).expect("registry");
    let matcher = NodeRuleMatcher::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let engine = RuleEngine::new(Arc::new(matcher));
    let supports = [typescript_support(Arc::new(TypeScriptFrontend)), javascript_support(Arc::new(JavaScriptFrontend))];
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
    let id = format!("ward:typescript/{rule}");
    let rules: Vec<_> = read_rules(&rule_paths(&resources, NODE_RULE_FILES.iter().map(|(name, _)| *name)))
        .into_iter()
        .filter(|candidate| candidate.id().to_string() == id)
        .collect();
    assert_eq!(rules.len(), 1, "{id}");
    let mut units = Vec::new();
    let mut texts = Vec::new();
    for (path, text) in files {
        if path.ends_with(".ts") {
            units.push(SourceUnit::new(*path, AnalysisLanguage::TypeScript, *text).expect("unit"));
        } else {
            texts.push(((*path).to_owned(), (*text).to_owned()));
        }
    }
    let existing: BTreeSet<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
    let project = ProjectFiles::with_existing(texts.into_iter().collect(), existing.into_iter().collect());
    engine
        .run_project_with_files(&units, &supports, &rules, &project)
        .iter()
        .map(|finding| format!("{}:{}", finding.file().unwrap_or_default(), finding.line().unwrap_or(0)))
        .collect()
}

const MANIFEST: (&str, &str) = ("package.json", "{\"name\":\"app\"}");
const LOADED: (&str, &str) = ("src/w.ts", "export const w = 1;\n");

/// Whether `src/w.ts` is unused when `src/index.ts` is `entry`.
fn loaded_by(entry: &str) -> bool {
    found("knip-files", &[MANIFEST, ("src/index.ts", entry), LOADED]).is_empty()
}

#[test]
fn a_file_loaded_other_than_by_import_is_used() {
    for entry in [
        "read(new URL('./w.ts', import.meta.url));\n",
        "new Worker(new URL('w.ts', import.meta.url));\n",
        "read(require.resolve('./w'));\n",
        "read(import.meta.resolve('./w'));\n",
        "import { createRequire } from 'node:module';\nread(createRequire(import.meta.url).resolve('./w'));\n",
        "import { createRequire } from 'module';\ncreateRequire(import.meta.url)('./w');\n",
        "import { createRequire } from 'node:module';\nconst load = createRequire(import.meta.url);\nload('./w');\n",
        "import module from 'node:module';\nmodule.register('./w.ts', import.meta.url);\n",
        "import { register } from 'node:module';\nregister('./w.ts');\n",
        "new Worker(path.join(__dirname, 'w.ts'));\n",
        "import { fork } from 'node:child_process';\nfork(path.join(__dirname, 'w.ts'));\n",
        "import cp from 'child_process';\ncp.spawn('node', [path.join(__dirname, 'w.ts')]);\n",
        "import { execSync } from 'node:child_process';\nexecSync('node src/w.ts');\n",
        "import { $ } from 'execa';\nawait $`node src/w.ts`;\n",
    ] {
        assert!(loaded_by(entry), "{entry}");
    }
}

#[test]
fn a_specifier_that_loads_no_file_keeps_it_unused() {
    for entry in [
        "read(new URL('./w.ts'));\n",
        "read(new URL('./w.ts', base));\n",
        "read(cache.resolve('./w'));\n",
        "read(createRequire(import.meta.url).resolve('./w'));\n",
        "registry.register('./w.ts');\n",
        "fork(path.join(__dirname, 'w.ts'));\n",
        "read(path.join(__dirname, 'w.ts'));\n",
        "import { fork } from 'node:child_process';\nfork(path.join(root, 'w.ts'));\n",
        "const command = 'node src/w.ts';\n",
    ] {
        assert!(!loaded_by(entry), "{entry}");
    }
}

#[test]
fn an_imported_subpath_reaches_its_targets() {
    let manifest = ("package.json", "{\"name\":\"app\",\"imports\":{\"#w\":\"./src/w.ts\",\"#all/*\":\"./src/*.ts\"}}");
    for entry in ["import { w } from '#w';\nread(w);\n", "import { w } from '#all/w';\nread(w);\n"] {
        assert_eq!(found("knip-files", &[manifest, ("src/index.ts", entry), LOADED]), Vec::<String>::new(), "{entry}");
    }
    let unused = found("knip-files", &[manifest, ("src/index.ts", "read();\n"), LOADED]);
    assert_eq!(unused, ["src/w.ts:1"]);
}

#[test]
fn main_and_cli_are_entries_at_the_root_and_in_src_only() {
    let files = [
        MANIFEST,
        ("main.ts", "export const a = 1;\n"),
        ("src/cli.ts", "export const b = 1;\n"),
        ("packages/x/package.json", "{\"name\":\"x\"}"),
        ("packages/x/src/main.ts", "export const c = 1;\n"),
        ("src/feature/main.ts", "export const d = 1;\n"),
        ("src/mainly.ts", "export const e = 1;\n"),
    ];
    assert_eq!(found("knip-files", &files), ["src/feature/main.ts:1", "src/mainly.ts:1"]);
}

const LIBRARY: (&str, &str) = ("src/lib.ts", "export const one = 1;\nexport type T = string;\n");

#[test]
fn what_an_entry_re_exports_as_a_whole_is_public() {
    for entry in ["export * from './lib';\n", "export * as lib from './lib';\n"] {
        let files = [MANIFEST, ("src/index.ts", entry), LIBRARY];
        assert_eq!(found("knip-exports", &files), Vec::<String>::new(), "{entry}");
        assert_eq!(found("knip-types", &files), Vec::<String>::new(), "{entry}");
    }
}

#[test]
fn a_gathered_namespace_counts_as_used_only_when_its_name_is_imported() {
    let barrel = ("src/barrel.ts", "export * as lib from './lib';\n");
    let used = [MANIFEST, ("src/index.ts", "import { lib } from './barrel';\nsend(lib);\n"), barrel, LIBRARY];
    assert_eq!(found("knip-exports", &used), Vec::<String>::new());
    let unused = [MANIFEST, ("src/index.ts", "import './barrel';\n"), barrel, LIBRARY];
    assert_eq!(found("knip-exports", &unused), ["src/barrel.ts:1", "src/lib.ts:1"]);
}

#[test]
fn a_public_or_beta_tag_keeps_an_export() {
    let entry = ("src/index.ts", "import './lib';\n");
    for tag in ["/** @public */", "/** @beta */", "// @public", "/* @beta */", "/** Read this.\n * @public\n */"] {
        let library = format!("{tag}\nexport const a = 1;\n{tag}\nexport type B = string;\nexport const c = 2;\n");
        let files = [MANIFEST, entry, ("src/lib.ts", library.as_str())];
        let line = 2 * tag.lines().count() + 3;
        assert_eq!(found("knip-exports", &files), [format!("src/lib.ts:{line}")], "{tag}");
        assert_eq!(found("knip-types", &files), Vec::<String>::new(), "{tag}");
    }
}

#[test]
fn another_tag_or_a_trailing_comment_keeps_no_export() {
    let entry = ("src/index.ts", "import './lib';\n");
    for library in [
        "/** @internal */\nexport const a = 1;\n",
        "/** @experimental */\nexport const a = 1;\n",
        "/** Not for the @public. */\nexport const a = 1;\n",
        "read(); // @public\nexport const a = 1;\n",
    ] {
        let files = [MANIFEST, entry, ("src/lib.ts", library)];
        assert_eq!(found("knip-exports", &files), ["src/lib.ts:2"], "{library}");
    }
}

#[test]
fn an_override_that_names_a_catalog_entry_uses_it() {
    let workspace = ("pnpm-workspace.yaml", "catalog:\n  a: 1\n  b: 2\n  c: 3\n  d: 4\noverrides:\n  'x>a@1': 'catalog:'\n  c: 3.0.0\n");
    let manifest = ("package.json", "{\"name\":\"app\",\"pnpm\":{\"overrides\":{\"b\":\"catalog:\"}},\"resolutions\":{\"d\":\"catalog:\"}}");
    assert_eq!(found("knip-catalog", &[workspace, manifest, ("src/index.ts", "read();\n")]), ["pnpm-workspace.yaml:4"]);
}
