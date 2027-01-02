//! Which JSX runtime the analysis of a project says a file uses: Solid, whose JSX creates DOM
//! elements, or a virtual DOM.

use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ProjectContext, ScopeAnalysis, WorkLimit};
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::scopes::NodeScopes;

const SOLID_CONFIG: &str = r#"{ "compilerOptions": { "jsxImportSource": "solid-js" } } // c"#;
const REACT_CONFIG: &str = r#"{ "compilerOptions": { "jsxImportSource": "react" } }"#;
const SOLID_PACKAGE: &str = r#"{ "dependencies": { "solid-js": "^1" } }"#;

fn runtimes(rows: &[(&str, &str)]) -> Arc<dyn ScopeAnalysis> {
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let files = rows.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
    let project = ProjectContext::new(Vec::new(), files, Arc::new(TypeScriptFrontend), Arc::new(WorkLimit::serial()));
    NodeScopes::new(none).for_project(&project).expect("the analysis of the project")
}

fn dom(runtimes: &Arc<dyn ScopeAnalysis>, path: &str, text: &str) -> bool {
    let unit = SourceUnit::new(path, AnalysisLanguage::TypeScript, text).expect("unit");
    runtimes.creates_dom_from_jsx(&unit, &TypeScriptFrontend.parse(&unit).tree)
}

#[test]
fn a_file_that_nothing_describes_builds_a_virtual_dom() {
    assert!(!dom(&runtimes(&[]), "a.tsx", "const a = 1;"));
}

#[test]
fn the_pragma_comment_decides_before_the_imports_and_the_configs() {
    let solid = runtimes(&[("tsconfig.json", SOLID_CONFIG)]);
    assert!(dom(&runtimes(&[]), "a.tsx", "#!/usr/bin/env node\n// x\n/* y */\n/** @jsxImportSource solid-js */\nimport React from 'react';"));
    assert!(dom(&runtimes(&[]), "a.tsx", "/* @jsxImportSource @scope/solid */"));
    assert!(!dom(&solid, "a.tsx", "/** @jsxImportSource react */\nimport { For } from 'solid-js';"));
    assert!(!dom(&solid, "a.tsx", "/** @jsxImportSource @emotion/react */"));
}

#[test]
fn a_pragma_after_the_code_or_in_a_string_is_not_one() {
    let none = runtimes(&[]);
    assert!(!dom(&none, "a.tsx", "const a = 1;\n/** @jsxImportSource solid-js */"));
    assert!(!dom(&none, "a.tsx", "const a = '/** @jsxImportSource solid-js */';"));
    assert!(!dom(&none, "a.tsx", "// @jsxImportSource solid-js"));
}

#[test]
fn the_imports_decide_before_the_configs() {
    let react = runtimes(&[("tsconfig.json", REACT_CONFIG)]);
    let solid = runtimes(&[("tsconfig.json", SOLID_CONFIG)]);
    assert!(dom(&react, "a.tsx", "import { render } from 'solid-js/web';"));
    assert!(dom(&react, "a.tsx", "import type { JSX } from 'solid-js';"));
    assert!(!dom(&solid, "a.tsx", "import { useState } from 'preact/hooks';"));
    assert!(!dom(&solid, "a.tsx", "import React from 'react';\nimport { For } from 'solid-js';"));
    assert!(dom(&solid, "a.tsx", "import x from 'solid-jsx';\nimport y from 'reactive';"));
}

#[test]
fn the_nearest_folder_with_a_jsx_import_source_decides() {
    let both = runtimes(&[
        ("tsconfig.json", SOLID_CONFIG),
        ("web/tsconfig.app.json", REACT_CONFIG),
        ("lib/tsconfig.json", r#"{ "compilerOptions": { "strict": true } }"#),
        ("mixed/tsconfig.a.json", SOLID_CONFIG),
        ("mixed/tsconfig.b.json", REACT_CONFIG),
    ]);
    assert!(dom(&both, "src/a.tsx", ""));
    assert!(dom(&both, "lib/src/a.tsx", ""));
    assert!(!dom(&both, "web/src/a.tsx", ""));
    assert!(!dom(&both, "mixed/a.tsx", ""));
}

#[test]
fn a_config_decides_before_a_package() {
    let both = runtimes(&[("tsconfig.json", REACT_CONFIG), ("a/package.json", SOLID_PACKAGE)]);
    assert!(!dom(&both, "a/src/x.tsx", ""));
}

#[test]
fn a_package_that_depends_on_one_side_decides_for_the_files_under_it() {
    let packages = runtimes(&[
        ("package.json", SOLID_PACKAGE),
        ("plain/package.json", r#"{ "dependencies": { "zod": "^3" } }"#),
        ("react/package.json", r#"{ "peerDependencies": { "react": "^19" } }"#),
        ("both/package.json", r#"{ "dependencies": { "solid-js": "1" }, "devDependencies": { "preact": "10" } }"#),
    ]);
    assert!(dom(&packages, "src/a.tsx", ""));
    assert!(dom(&packages, "plain/a.tsx", ""));
    assert!(!dom(&packages, "react/a.tsx", ""));
    assert!(!dom(&packages, "both/a.tsx", ""));
}

#[test]
fn the_digest_follows_what_the_configs_declare() {
    let digest = |rows: &[(&str, &str)]| runtimes(rows).project_digest();
    assert_eq!(digest(&[("package.json", r#"{ "name": "x" }"#)]), "");
    assert_ne!(digest(&[("tsconfig.json", SOLID_CONFIG)]), digest(&[("tsconfig.json", REACT_CONFIG)]));
    assert_ne!(digest(&[("package.json", SOLID_PACKAGE)]), "");
    assert_ne!(digest(&[("a/package.json", SOLID_PACKAGE)]), digest(&[("b/package.json", SOLID_PACKAGE)]));
}

#[test]
fn a_config_change_changes_the_project_digest_and_what_the_file_builds() {
    let config = |text: &str| runtimes(&[("tsconfig.json", text)]);
    let (solid, react, none) = (config(SOLID_CONFIG), config(REACT_CONFIG), config("{}"));
    assert!(dom(&solid, "src/a.tsx", "") && !dom(&react, "src/a.tsx", "") && !dom(&none, "src/a.tsx", ""));
    assert_ne!(solid.project_digest(), react.project_digest());
    assert_ne!(solid.project_digest(), none.project_digest());
}
