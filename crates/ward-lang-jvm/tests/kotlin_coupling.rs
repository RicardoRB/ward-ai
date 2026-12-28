//! `class-data-abstraction-coupling` counts a class of another file or of the JDK only when the type
//! facts resolve the call to its constructor, which the fixtures run without.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::kotlin::syntax_rows::class_data_abstraction_coupling;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

fn unit(path: &str, source: &str) -> SourceUnit {
    SourceUnit::new(path, AnalysisLanguage::Kotlin, source).expect("unit")
}

fn postfix_spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    if node.kind == "postfixUnaryExpression" {
        out.push(node.span);
    }
    node.children.iter().for_each(|child| postfix_spans(child, out));
}

/// The values the rule reports, with the limit `max`, for `source` beside the file `other`.
fn counted(source: &str, other: &str, max: usize) -> Vec<String> {
    let main = unit("Main.kt", source);
    let parsed = KotlinFrontend.parse(&main).tree;
    let trees = BTreeMap::from([
        ("Main.kt".to_owned(), parsed.clone()),
        ("Other.kt".to_owned(), KotlinFrontend.parse(&unit("Other.kt", other)).tree),
    ]);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = KotlinTypeFacts::new(library, Arc::new(JavaFrontend)).of(trees, &BTreeMap::new());
    let mut spans = Vec::new();
    postfix_spans(&parsed, &mut spans);
    let types = facts.facts_of(&main, &spans, &BTreeSet::from([FactKind::Call]));
    class_data_abstraction_coupling(max, "{value} of {max}".to_owned())
        .matches_typed(&parsed, &main, &types)
        .into_iter()
        .map(|found| found.message)
        .collect()
}

const OTHER: &str = "package shop\nclass Cart\nclass Order(val total: Int)\nfun Basket(): Cart = Cart()\n";

#[test]
fn a_class_of_another_file_or_of_the_jdk_that_is_constructed_is_counted() {
    let source = "package shop\nimport java.io.File\nimport java.util.TreeMap\nclass Shop {\n    val cart = Cart()\n    val order = Order(1)\n    val home = File(\"home\")\n    val prices = TreeMap<String, Int>()\n}\n";
    assert_eq!(counted(source, OTHER, 3), ["4 of 3"]);
}

#[test]
fn a_capitalized_function_or_an_unknown_name_constructs_nothing() {
    let source = "package shop\nimport library.Button\nclass Shop {\n    fun open() {\n        Basket()\n        Button()\n        Unknown()\n        Order(2)\n    }\n}\n";
    assert_eq!(counted(source, OTHER, 0), ["1 of 0"]);
}
