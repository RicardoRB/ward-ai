//! The TypeScript, TSX, JavaScript, JSX and Flow syntax fixtures give the tree of the Java
//! `SpikeTreeDumpTest`, and a broken file gives one syntax finding.
//!
//! `WARD_TREE_GOLDEN=1` compares every source under `target/ts-tree-golden/in` with its `golden` instead
//! and prints the first difference of each file (used to compare the rule fixtures while the
//! shape pass grows).

mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn fixtures(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/test/resources")
        .join(folder)
}

/// The dump of `text`, parsed as the unit `name` would be.
fn tree(name: &str, text: &str) -> Result<String, String> {
    let typescript = name.ends_with(".ts") || name.ends_with(".tsx");
    let language = if typescript {
        AnalysisLanguage::TypeScript
    } else {
        AnalysisLanguage::JavaScript
    };
    let unit = SourceUnit::new(name, language, text).map_err(|e| e.to_string())?;
    let parsed = if typescript {
        TypeScriptFrontend.parse(&unit)
    } else {
        JavaScriptFrontend.parse(&unit)
    };
    if let Some(finding) = parsed.diagnostics.first() {
        return Err(format!("syntax error at {:?}", finding.line()));
    }
    let mut out = String::new();
    dump(&parsed.tree, 0, &mut out);
    Ok(out)
}

/// The first line where two dumps differ, with the lines before it.
fn first_difference(actual: &str, expected: &str) -> String {
    let a: Vec<&str> = actual.lines().collect();
    let e: Vec<&str> = expected.lines().collect();
    let at = a
        .iter()
        .zip(&e)
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(e.len()));
    let from = at.saturating_sub(4);
    format!(
        "line {}\n  expected:\n{}\n  actual:\n{}",
        at + 1,
        e[from..(at + 3).min(e.len())].join("\n"),
        a[from..(at + 3).min(a.len())].join("\n")
    )
}

fn compare(folder: &str) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(fixtures(folder))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut failures = Vec::new();
    for name in names {
        let text = fs::read_to_string(fixtures(folder).join(&name)).unwrap();
        let golden = fs::read_to_string(
            root()
                .join("golden")
                .join(folder)
                .join(format!("{name}.tree")),
        )
        .unwrap();
        match tree(&name, &text) {
            Ok(actual) if actual == golden => {}
            Ok(actual) => failures.push(format!(
                "{folder}/{name}: {}",
                first_difference(&actual, &golden)
            )),
            Err(e) => failures.push(format!("{folder}/{name}: {e}")),
        }
    }
    failures
}

/// Fixtures that tree-sitter-typescript 0.23.2 or tree-sitter-javascript 0.25.0 does not parse, so the shape pass never sees them;
/// each needs a known-gap repair like those of the Java frontend. A fixture that starts to match
/// fails the test until it leaves this list.
const GRAMMAR_GAPS: &[(&str, &str)] = &[
    (
        "javascript/import-attributes.js",
        "`export { x } from \"m\" with { ... }`",
    ),
    (
        "typescript/class-members-no-semicolon.ts",
        "an index signature after a field without `;`",
    ),
    (
        "typescript/import-attributes.ts",
        "`export { x } from \"m\" with { ... }`",
    ),
    (
        "typescript/import-equals-forms.ts",
        "`export import x = require(...)`",
    ),
];

#[test]
fn every_typescript_syntax_fixture_gives_the_java_tree() {
    let failures: Vec<String> = [
        "typescript",
        "tsx",
        "javascript",
        "jsx",
        "flow",
        "flow-unmarked",
    ]
    .iter()
    .flat_map(|f| compare(f))
    .collect();
    let open: Vec<&String> = failures
        .iter()
        .filter(|f| {
            !GRAMMAR_GAPS
                .iter()
                .any(|(name, _)| f.starts_with(&format!("{name}: syntax error")))
        })
        .collect();
    assert!(
        open.is_empty(),
        "{} files differ:\n{}",
        open.len(),
        open.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    );
    for (name, gap) in GRAMMAR_GAPS {
        assert!(
            failures.iter().any(|f| f.starts_with(&format!("{name}:"))),
            "{name} now matches ({gap}): remove it from GRAMMAR_GAPS"
        );
    }
}

#[test]
fn typeof_import_is_a_type_argument_of_a_call() {
    let sources = [
        "export async function f(orig: <T>() => Promise<T>) {\n  return { ...(await orig<typeof import(\"./b\")>()) };\n}\n",
        "export async function f(orig: <T>() => Promise<T>) {\n  return { ...(await orig<\n    typeof import(\"./b\")\n  >()) };\n}\n",
        "export const v = orig<typeof import(\"./b\").name>();\n",
        "export const w = orig<typeof   import (\"./b\").a.b>();\n",
    ];
    for name in ["m.ts", "m.tsx"] {
        for source in sources {
            let dump = tree(name, source).unwrap_or_else(|e| panic!("{name}: {e} in\n{source}"));
            assert!(dump.contains("importType"), "{name}: no importType in\n{source}");
            assert!(dump.contains("'import'"), "{name}: no import token in\n{source}");
            assert!(dump.contains("typeArguments"), "{name}: no type arguments in\n{source}");
        }
    }
    let unit = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, "orig<typeof import(\"./b\">();\n").unwrap();
    assert_eq!(TypeScriptFrontend.parse(&unit).diagnostics.len(), 1);
    let named = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, "const typeofimport = 1;\nconst x = typeofimport;\n").unwrap();
    assert!(TypeScriptFrontend.parse(&named).diagnostics.is_empty());
}

#[test]
fn an_import_type_may_take_type_arguments() {
    let sources = [
        "let a: import('./m').Shape<string>;\n",
        "type B = import(\"@scope/m-1\").Ns.Shape<string, number>;\n",
        "let c: Array<import('./m').Shape<string>>;\n",
        "let d: import ( './m' ).Shape<string>[];\n",
        "export function e(x: import('./m').Shape<{ k: string }>): void {}\n",
    ];
    for name in ["m.ts", "m.tsx"] {
        for source in sources {
            let dump = tree(name, source).unwrap_or_else(|e| panic!("{name}: {e} in\n{source}"));
            assert!(dump.contains("importType"), "{name}: no importType in\n{source}");
            assert!(dump.contains("StringLiteral"), "{name}: no string in\n{source}");
            assert!(dump.contains("typeGeneric"), "{name}: no type arguments in\n{source}");
        }
    }
    let broken = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, "let a: import('./m').Shape<string;\n").unwrap();
    assert_eq!(TypeScriptFrontend.parse(&broken).diagnostics.len(), 1);
    // A dynamic import in an expression keeps its tree when the fallback parse hides an import type.
    let first_line = |dump: &str| dump.lines().filter(|l| l.contains(" 1:")).skip(2).map(str::to_owned).collect::<Vec<_>>();
    let alone = tree("m.ts", "import('./m').then((m) => m.x);\n").unwrap();
    let beside = tree("m.ts", "import('./m').then((m) => m.x);\nlet n: import('./m').Shape<string>;\n").unwrap();
    assert_eq!(first_line(&beside), first_line(&alone));
}

#[test]
fn a_typescript_file_with_a_syntax_error_gives_one_finding_and_no_tree() {
    let unit = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, "const x = ;\n").unwrap();
    let parsed = TypeScriptFrontend.parse(&unit);
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].rule_id(), "syntax");
    assert!(parsed.tree.children.is_empty());
}

/// With `WARD_TREE_GOLDEN` set, compares the sources under `target/ts-tree-golden`; a development aid.
#[test]
fn the_sources_of_a_golden_folder_give_their_trees() {
    if std::env::var_os("WARD_TREE_GOLDEN").is_none() {
        return;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ts-tree-golden");
    let (mut same, mut total, mut report) = (0, 0, Vec::new());
    let mut pending = vec![dir.join("golden")];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let relative = path.strip_prefix(dir.join("golden")).unwrap();
            let source = dir.join("in").join(relative.with_extension(""));
            let Ok(text) = fs::read_to_string(&source) else {
                continue;
            };
            let golden = fs::read_to_string(&path).unwrap();
            total += 1;
            let name = source.file_name().unwrap().to_string_lossy().into_owned();
            let result = tree(&name, &text);
            if let Ok(actual) = &result {
                let out = dir.join("actual").join(relative);
                fs::create_dir_all(out.parent().unwrap()).unwrap();
                fs::write(out, actual).unwrap();
            }
            match result {
                Ok(actual) if actual == golden => same += 1,
                Ok(actual) => report.push(format!(
                    "{}: {}",
                    relative.display(),
                    first_difference(&actual, &golden)
                )),
                Err(e) => report.push(format!("{}: {e}", relative.display())),
            }
        }
    }
    report.sort();
    fs::write(dir.join("report.txt"), report.join("\n\n")).unwrap();
    eprintln!("{same}/{total} identical");
}

#[test]
fn an_import_equals_declaration_gives_the_import_equals_node() {
    let dumped = tree("m.ts", "import fs = require(\"fs\");\n").expect("parsed");
    assert!(dumped.contains("importEqualsDeclaration") && dumped.contains("'require'"), "{dumped}");
}

#[test]
fn assignment_and_power_nest_to_the_right_in_typescript_and_javascript() {
    for name in ["m.ts", "m.js"] {
        for (source, right) in [("a = b = c;\n", "singleExpression 1:5-1:9"), ("a ** b ** c;\n", "singleExpression 1:6-1:11"), ("a += b -= c;\n", "singleExpression 1:6-1:11")] {
            let dump = tree(name, source).unwrap_or_else(|e| panic!("{name}: {e}"));
            // The outer expression holds `a`, the operator and the right operand, which holds the rest.
            assert!(dump.contains(&format!("              {right}\n")), "{name}: {source} is not nested to the right:\n{dump}");
        }
    }
}
