//! A Kotlin `import b.*` brings the classes of `b`, however its line ends, and ranks below an
//! explicit import and the file's own package.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

fn parsed(path: &str, language: AnalysisLanguage, source: &str) -> (SourceUnit, SyntaxNode) {
    let unit = SourceUnit::new(path, language, source).expect("unit");
    let tree = match language {
        AnalysisLanguage::Java => JavaFrontend.parse(&unit).tree,
        _ => KotlinFrontend.parse(&unit).tree,
    };
    (unit, tree)
}

fn postfix_spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    if node.kind == "postfixUnaryExpression" {
        out.push(node.span);
    }
    node.children.iter().for_each(|child| postfix_spans(child, out));
}

/// The type of each call of `source`, a class body beside the other files of the project.
fn call_types(source: &str) -> Vec<String> {
    let (main, tree) = parsed("src/a/Main.kt", AnalysisLanguage::Kotlin, source);
    let kotlin = [
        ("src/a/Own.kt", "package a\nclass Shared\n"),
        ("src/b/Cart.kt", "package b\nclass Cart\nclass Shared\nclass Named\n"),
        ("src/c/Named.kt", "package c\nclass Named\n"),
    ];
    let mut trees: BTreeMap<String, SyntaxNode> =
        kotlin.iter().map(|(path, text)| ((*path).to_owned(), parsed(path, AnalysisLanguage::Kotlin, text).1)).collect();
    trees.insert("src/a/Main.kt".to_owned(), tree.clone());
    let java_text = "package j;\npublic class Order {}\n";
    let java = BTreeMap::from([("src/j/Order.java".to_owned(), parsed("src/j/Order.java", AnalysisLanguage::Java, java_text).1)]);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = KotlinTypeFacts::new(library, Arc::new(JavaFrontend)).of(trees, &java);
    let mut spans = Vec::new();
    postfix_spans(&tree, &mut spans);
    let types = facts.facts_of(&main, &spans, &BTreeSet::from([FactKind::Type]));
    spans.iter().filter_map(|span| types.type_of(span).map(|found| found.name.clone())).collect()
}

const BODY: &str = "class Main {\n    fun run() {\n        Cart()\n        Order()\n        TreeMap<String, Int>()\n    }\n}\n";
const FOUND: [&str; 3] = ["b.Cart", "j.Order", "java.util.TreeMap"];

#[test]
fn a_star_import_resolves_classes_of_kotlin_java_and_the_jdk() {
    let header = "package a\nimport b.*\nimport j.*\nimport java.util.*\n";
    assert_eq!(call_types(&format!("{header}{BODY}")), FOUND);
}

#[test]
fn a_star_import_is_read_however_its_line_ends() {
    for header in [
        "package a\nimport b.*;\nimport j.*;\nimport java.util.*;\n",
        "package a\nimport b.* // carts\nimport j.* /* orders */\nimport java.util.*\n",
        "package a\r\nimport b.*\r\nimport j.*\r\nimport java.util.*\r\n",
        "package a\nimport b.*; import j.*; import java.util.*\n",
    ] {
        assert_eq!(call_types(&format!("{header}{BODY}")), FOUND, "{header:?}");
    }
    let last = "package a\nclass Main {\n    fun run() {\n        Cart()\n    }\n}\n";
    assert!(call_types(last).is_empty(), "no import, no class of another package");
}

#[test]
fn an_explicit_import_and_the_own_package_win_over_a_star_import() {
    let source = "package a\nimport b.*\nimport c.Named\nclass Main {\n    fun run() {\n        Named()\n        Shared()\n    }\n}\n";
    assert_eq!(call_types(source), ["c.Named", "a.Shared"]);
}
