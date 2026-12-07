//! The knip checks over imports written through the `paths` and `baseUrl` aliases of a tsconfig.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};
use ward_frontend::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::project::unlisted::UnlistedImportCheck;
use ward_lang_node::domain::checks::project::unresolved::UnresolvedImportCheck;
use ward_lang_node::domain::checks::project::unused_files::UnusedFileCheck;

const MESSAGE: &str = "{value}";
const PACKAGE: &str = r#"{"name":"app","main":"src/index.ts"}"#;
const TSCONFIG: &str = "tsconfig.json";
const ALIAS_ALL: &str = r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"]}}}"#;
const INDEX: &str = "src/index.ts";
const LIB: &str = "src/lib/b.ts";
const EXPORT_B: &str = "export const b = 1;";
const LEFT_PAD: &str = "left-pad";

fn trees(sources: &[(&str, &str)]) -> BTreeMap<String, SyntaxNode> {
    sources
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::TypeScript, *text).expect("unit");
            ((*path).to_owned(), TypeScriptFrontend.parse(&unit).tree)
        })
        .collect()
}

fn files(manifests: &[(&str, &str)]) -> ProjectFiles {
    ProjectFiles::new(manifests.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect())
}

fn run(
    check: &dyn ProjectCheck,
    sources: &[(&str, &str)],
    manifests: &[(&str, &str)],
) -> Vec<ProjectMatch> {
    check.project_with_files(&trees(sources), &files(manifests))
}

fn unlisted(sources: &[(&str, &str)], manifests: &[(&str, &str)]) -> Vec<String> {
    let check = UnlistedImportCheck::new(MESSAGE.to_owned());
    run(&check, sources, manifests).into_iter().map(|found| found.message).collect()
}

fn unresolved(sources: &[(&str, &str)], manifests: &[(&str, &str)]) -> Vec<String> {
    let check = UnresolvedImportCheck::new(MESSAGE.to_owned());
    run(&check, sources, manifests).into_iter().map(|found| found.message).collect()
}

fn unused_files(sources: &[(&str, &str)], manifests: &[(&str, &str)]) -> Vec<String> {
    let check = UnusedFileCheck::new(MESSAGE.to_owned());
    run(&check, sources, manifests).into_iter().map(|found| found.path).collect()
}

fn manifests(tsconfig: &str) -> Vec<(&str, &str)> {
    vec![("package.json", PACKAGE), (TSCONFIG, tsconfig)]
}

fn sources(import_line: &str) -> Vec<(&'static str, String)> {
    vec![(INDEX, format!("{import_line}\nconsole.log(b);")), (LIB, EXPORT_B.to_owned())]
}

fn borrowed<'s>(sources: &'s [(&'static str, String)]) -> Vec<(&'static str, &'s str)> {
    sources.iter().map(|(path, text)| (*path, text.as_str())).collect()
}

#[test]
fn a_wildcard_alias_is_neither_unlisted_nor_leaves_its_file_unused() {
    let owned = sources("import { b } from '@/lib/b';");
    let sources = borrowed(&owned);
    let manifests = manifests(ALIAS_ALL);
    assert!(unlisted(&sources, &manifests).is_empty());
    assert!(unused_files(&sources, &manifests).is_empty());
    assert!(unresolved(&sources, &manifests).is_empty());
}

#[test]
fn a_specific_alias_next_to_the_wildcard_resolves_to_its_own_target() {
    let tsconfig = r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"],"@/components/*":["./ui/*"]}}}"#;
    let sources = [
        (INDEX, "import { c } from '@/components/c';\nconsole.log(c);"),
        ("ui/c.ts", "export const c = 1;"),
    ];
    assert!(unlisted(&sources, &manifests(tsconfig)).is_empty());
    assert!(unused_files(&sources, &manifests(tsconfig)).is_empty());
}

#[test]
fn an_alias_with_several_targets_uses_the_first_that_exists() {
    let tsconfig = r#"{"compilerOptions":{"paths":{"@/*":["./generated/*","./src/*"]}}}"#;
    let owned = sources("import { b } from '@/lib/b';");
    let sources = borrowed(&owned);
    assert!(unlisted(&sources, &manifests(tsconfig)).is_empty());
    assert!(unused_files(&sources, &manifests(tsconfig)).is_empty());
}

#[test]
fn base_url_resolves_a_bare_import_of_a_project_folder() {
    let tsconfig = r#"{"compilerOptions":{"baseUrl":"src"}}"#;
    let owned = sources("import { b } from 'lib/b';");
    let sources = borrowed(&owned);
    assert!(unlisted(&sources, &manifests(tsconfig)).is_empty());
    assert!(unused_files(&sources, &manifests(tsconfig)).is_empty());
}

#[test]
fn a_tsconfig_with_comments_and_an_extended_base_supplies_the_paths() {
    let manifests = [
        ("package.json", PACKAGE),
        (
            TSCONFIG,
            "// app config\n{\n  \"extends\": \"./tsconfig.base\", /* shared */\n  \"compilerOptions\": { \"strict\": true, },\n}\n",
        ),
        ("tsconfig.base.json", ALIAS_ALL),
    ];
    let owned = sources("import { b } from '@/lib/b';");
    let sources = borrowed(&owned);
    assert!(unlisted(&sources, &manifests).is_empty());
    assert!(unused_files(&sources, &manifests).is_empty());
}

#[test]
fn a_workspace_package_uses_its_own_tsconfig() {
    let manifests = [
        ("packages/web/package.json", PACKAGE),
        ("packages/web/tsconfig.json", ALIAS_ALL),
        ("packages/ui/package.json", PACKAGE),
    ];
    let sources = [
        ("packages/web/src/index.ts", "import { b } from '@/lib/b';\nconsole.log(b);"),
        ("packages/web/src/lib/b.ts", EXPORT_B),
        ("packages/ui/src/index.ts", "import { x } from '@/lib/x';\nconsole.log(x);"),
    ];
    assert_eq!(unlisted(&sources, &manifests), ["@/lib"]);
}

#[test]
fn an_alias_with_no_file_is_unresolved_and_not_unlisted() {
    let owned = sources("import { b } from '@/missing';");
    let sources = borrowed(&owned);
    assert!(unlisted(&sources, &manifests(ALIAS_ALL)).is_empty());
    assert_eq!(unresolved(&sources, &manifests(ALIAS_ALL)), ["@/missing"]);
}

#[test]
fn a_package_nobody_lists_stays_unlisted_beside_an_alias() {
    let sources = [
        (INDEX, "import { b } from '@/lib/b';\nimport l from 'left-pad';\nconsole.log(b, l);"),
        (LIB, EXPORT_B),
    ];
    assert_eq!(unlisted(&sources, &manifests(ALIAS_ALL)), [LEFT_PAD]);
    assert!(unresolved(&sources, &manifests(ALIAS_ALL)).is_empty());
}

#[test]
fn a_file_nobody_imports_stays_unused_beside_an_alias() {
    let mut owned = sources("import { b } from '@/lib/b';");
    owned.push(("src/orphan.ts", "export const o = 1;".to_owned()));
    let sources = borrowed(&owned);
    assert_eq!(unused_files(&sources, &manifests(ALIAS_ALL)), ["src/orphan.ts"]);
}

#[test]
fn a_catch_all_pattern_does_not_make_every_package_an_alias() {
    let tsconfig = r#"{"compilerOptions":{"paths":{"*":["./types/*"]}}}"#;
    let owned = sources("import l from 'left-pad';");
    let sources = borrowed(&owned);
    assert_eq!(unlisted(&sources, &manifests(tsconfig)), [LEFT_PAD]);
    assert!(unresolved(&sources, &manifests(tsconfig)).is_empty());
}
