//! The Kotlin syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file
//! gives one syntax finding. `WARD_KOTLIN_GOLDEN=1` compares every `.kt` under the fixed folder
//! `target/corpus/out/kotlin` with the dump of the same relative path under `target/corpus/golden`.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

// Kotlin fixtures sit under src/test/resources, which the `ward` gate skips.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/test/resources/kotlin")
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.kt", AnalysisLanguage::Kotlin, text).unwrap()
}

fn tree_of(text: &str) -> Result<String, String> {
    let parsed = KotlinFrontend.parse(&unit(text));
    if let Some(finding) = parsed.diagnostics.first() {
        return Err(format!(
            "syntax error at {:?}:{:?}",
            finding.line(),
            finding.column()
        ));
    }
    let mut out = String::new();
    dump(&parsed.tree, 0, &mut out);
    Ok(out)
}

/// The first line where two dumps differ, with a little context.
fn first_difference(actual: &str, golden: &str) -> String {
    let a: Vec<&str> = actual.lines().collect();
    let g: Vec<&str> = golden.lines().collect();
    let at = a
        .iter()
        .zip(&g)
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(g.len()));
    let from = at.saturating_sub(4);
    format!(
        "line {}\n--- golden\n{}\n--- ours\n{}",
        at + 1,
        g[from..(at + 3).min(g.len())].join("\n"),
        a[from..(at + 3).min(a.len())].join("\n")
    )
}

#[test]
fn every_syntax_fixture_gives_the_antlr_tree() {
    let mut names: Vec<_> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 20);
    let mut failures = Vec::new();
    for name in names {
        let text = fs::read_to_string(fixtures().join(&name)).unwrap();
        let golden =
            fs::read_to_string(root().join("golden/kotlin").join(format!("{name}.tree"))).unwrap();
        match tree_of(&text) {
            Ok(actual) if actual == golden => {}
            Ok(actual) => failures.push(format!("{name}: {}", first_difference(&actual, &golden))),
            Err(why) => failures.push(format!("{name}: {why}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "kt") {
            out.push(path);
        }
    }
}

#[test]
fn every_kotlin_file_of_a_dump_folder_gives_its_tree() {
    if std::env::var_os("WARD_KOTLIN_GOLDEN").is_none() {
        return;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus");
    let (input, goldens) = (base.join("out/kotlin"), base.join("golden"));
    let mut files = Vec::new();
    sources(&input, &mut files);
    files.sort();
    let mut failures = Vec::new();
    for file in &files {
        let relative = file.strip_prefix(&input).unwrap().display().to_string();
        let golden_path = goldens.join(format!("{relative}.tree"));
        let golden = fs::read_to_string(golden_path).unwrap();
        let text = fs::read_to_string(file).unwrap();
        match tree_of(&text) {
            Ok(actual) if actual == golden => {}
            Ok(actual) => failures.push(format!(
                "{relative}: {}",
                first_difference(&actual, &golden)
            )),
            Err(_) if golden.contains("\n  error ") => {}
            Err(why) => failures.push(format!("{relative}: {why}")),
        }
    }
    eprintln!("{} of {} files differ", failures.len(), files.len());
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn a_token_carries_its_text() {
    let parsed = KotlinFrontend.parse(&unit("val x = 1\n"));
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    assert_eq!(leaves, ["val", "x", "=", "1", "\n", "<EOF>"]);
}

fn collect(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() && node.fields.contains_key("text") {
        out.push(node.fields["text"].clone());
    }
    for child in &node.children {
        collect(child, out);
    }
}

#[test]
fn a_file_with_a_syntax_error_gives_one_finding_and_no_tree() {
    let parsed = KotlinFrontend.parse(&unit("fun f( {\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("m.kt"));
    assert!(finding.line().is_some());
    assert!(parsed.tree.children.is_empty());
}

#[test]
fn a_character_no_lexer_rule_matches_gives_one_finding() {
    let parsed = KotlinFrontend.parse(&unit("val x = 1\nval y = \\\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].line(), Some(2));
    assert_eq!(parsed.diagnostics[0].column(), Some(9));
}

#[test]
fn nested_generic_types_parse_in_linear_time() {
    let depth = 40;
    let text = format!("val x: {}Z{} = y\n", "A<".repeat(depth), ">".repeat(depth));
    let started = std::time::Instant::now();
    assert!(tree_of(&text).is_ok());
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn an_annotated_function_type_parses_where_a_type_may_stand() {
    let header = "annotation class Marker\n";
    let cases = [
        "fun render(content: @Marker () -> Unit) { content() }\n",
        "fun render(content: (@Marker () -> Unit)?) {}\n",
        "val content: @Marker () -> Unit = {}\n",
        "fun make(): @Marker (Int) -> Unit = {}\n",
        "val make = fun(): @Marker () -> Unit = {}\n",
    ];
    for case in cases {
        let tree = tree_of(&format!("{header}{case}")).unwrap_or_else(|e| panic!("{case}: {e}"));
        assert!(tree.contains("functionType"), "{case}: {tree}");
    }
}

#[test]
fn an_annotation_with_arguments_before_a_declaration_keeps_them() {
    let tree = tree_of("annotation class Marker(val v: Int)\n@Marker (1) fun f() {}\n").unwrap();
    assert!(tree.contains("valueArguments"), "{tree}");
}

#[test]
fn a_syntax_error_next_to_an_annotated_function_type_is_still_reported() {
    let parsed = KotlinFrontend.parse(&unit("fun render(content: @Marker () -> Unit, {) {}\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
}

#[test]
fn an_annotation_array_argument_takes_a_trailing_comma() {
    let text = "annotation class Tags(val v: Array<String>)\n@Tags(\n  [\n    \"a\",\n    \"b\",\n  ],\n)\nfun f() {}\n";
    let tree = tree_of(text).unwrap();
    assert!(tree.contains("collectionLiteral"), "{tree}");
}

#[test]
fn a_lone_comma_in_an_array_literal_is_a_syntax_error() {
    let parsed = KotlinFrontend.parse(&unit("@Tags([,]) fun f() {}\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
}

#[test]
fn an_if_without_else_in_a_when_branch_leaves_else_to_the_when() {
    let text = "fun f(h: String?, a: Boolean, s: MutableList<String>) {\n  when (h) {\n    null -> if (!a) return\n    else -> s.add(h)\n  }\n}\n";
    let tree = tree_of(text).unwrap();
    assert_eq!(tree.matches("whenEntry").count(), 2, "{tree}");
    let inline = "fun g(x: Int?) = when (x) { null -> if (true) 1 else 2\n else -> 3 }\n";
    let tree = tree_of(inline).unwrap();
    assert_eq!(tree.matches("whenEntry").count(), 2, "{tree}");
}

#[test]
fn a_semicolon_ends_the_else_branch_of_a_when() {
    let text = "fun f(x: Int) = when (x) {\n    1 -> 2\n    else -> 3;\n}\n";
    let tree = tree_of(text).unwrap();
    assert_eq!(tree.matches("whenEntry").count(), 2, "{tree}");
}

#[test]
fn a_companion_object_is_its_own_node() {
    let tree = tree_of("class A {\n    companion object Named : B {\n        val x = 1\n    }\n}\n").expect("parses");
    assert!(tree.contains("companionObject"), "{tree}");
}

#[test]
fn a_file_without_a_preamble_has_an_empty_preamble_on_its_first_token() {
    let dump = tree_of("\n\nfun f() {}\n").unwrap();
    let preamble: Vec<_> = dump.lines().filter(|line| line.contains("preamble")).collect();
    assert_eq!(preamble, ["  preamble 3:1-3:1"]);
}
