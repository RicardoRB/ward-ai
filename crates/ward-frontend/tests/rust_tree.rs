//! The Rust syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file
//! gives one syntax finding.

mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::rust::RustFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

// The syntax fixtures of the Java module, read in place: a `.rs` copy under `crates` would be
// analysed by the crates' own `ward` gate.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-frontend-antlr/src/test/resources/syntax/rust")
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.rs", AnalysisLanguage::Rust, text).unwrap()
}

fn tree(text: &str) -> String {
    let parsed = RustFrontend.parse(&unit(text));
    assert!(parsed.diagnostics.is_empty(), "{text}");
    let mut out = String::new();
    dump(&parsed.tree, 0, &mut out);
    out
}

#[test]
fn every_syntax_fixture_gives_the_java_tree() {
    let mut names: Vec<_> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 11);
    for name in names {
        let text = fs::read_to_string(fixtures().join(&name)).unwrap();
        let golden =
            fs::read_to_string(root().join("golden/rust").join(format!("{name}.tree"))).unwrap();
        assert_eq!(tree(&text), golden, "{name}");
    }
}

#[test]
fn a_token_carries_its_text() {
    let parsed = RustFrontend.parse(&unit("fn f() -> u8 { 1 }\n"));
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    assert_eq!(
        leaves,
        ["", "fn", "f", "(", ")", "->", "u8", "{", "1", "}", "<EOF>"]
    );
}

fn collect(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields.get("text").cloned().unwrap_or_default());
    }
    for child in &node.children {
        collect(child, out);
    }
}

#[test]
fn the_arguments_of_a_std_macro_are_expressions() {
    let dumped = tree("fn f(n: u8) { println!(\"{n}\", n = n + 1); }\n");
    assert!(dumped.contains("macroNamedArgument"), "{dumped}");
    let other = tree("fn f() { my_macro!(a + 1); }\n");
    assert!(!other.contains("macroNamedArgument"), "{other}");
    assert!(other.contains("tokenTreeToken"), "{other}");
}

#[test]
fn a_comment_sits_before_the_node_after_it() {
    let dumped = tree("// lead\nfn f() {}\n");
    assert!(dumped.starts_with("crate 2:1-2:1\n  comment 1:1-1:7\n"), "{dumped}");
}

#[test]
fn a_file_with_a_syntax_error_gives_one_finding_and_no_tree() {
    let parsed = RustFrontend.parse(&unit("fn f( {\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("m.rs"));
    assert!(finding.line().is_some());
    assert!(parsed.tree.children.is_empty());
}

#[test]
fn a_nul_byte_does_not_stop_the_parse() {
    let parsed = RustFrontend.parse(&unit("const S: &str = \"\0\";\n"));
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn a_generic_close_glued_to_an_equals_sign_is_a_syntax_error_as_in_the_java_lexer() {
    // `RustLexer.g4` reads `>=`, so `Vec<u8>=` has no parse; `a..=b` and `&&x` still parse.
    let glued = RustFrontend.parse(&unit("fn main(){let v:Vec<u8>=vec![];}\n"));
    assert_eq!(glued.diagnostics.len(), 1);
    assert_eq!(glued.diagnostics[0].line(), Some(1));
    assert_eq!(glued.diagnostics[0].column(), Some(23));
    let fine = RustFrontend.parse(&unit("fn f(a:&&u8,s:&[u8]){let _=&s[..=1];}\n"));
    assert!(fine.diagnostics.is_empty());
}

fn corpus_sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            corpus_sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

// The trees of the pinned Rust corpora under `target/rust-corpus/`, written to `target/rust-corpus-trees/` with the
// names a Java `SpikeTreeDumpTest` run over the same folders writes, for `diff -r`. Skipped when the folder is absent.
#[test]
fn writes_the_trees_of_the_pinned_corpora() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let corpus = target.join("rust-corpus");
    if !corpus.is_dir() {
        return;
    }
    for folder in ["ripgrep-15.2.0", "tokio-tokio-1.54.1"] {
        let root = corpus.join(folder);
        let mut files = Vec::new();
        corpus_sources(&root, &mut files);
        for file in files {
            let parsed = RustFrontend.parse(&unit(&fs::read_to_string(&file).unwrap()));
            let mut out = String::new();
            dump(&parsed.tree, 0, &mut out);
            let name = format!("{folder}/{}.tree", file.strip_prefix(&root).unwrap().display());
            let path = target.join("rust-corpus-trees").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, out).unwrap();
        }
    }
}
