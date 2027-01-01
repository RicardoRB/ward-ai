//! `class-data-abstraction-coupling` counts a class of another file or of the JDK only when the type
//! facts resolve the call to its constructor, which the fixtures run without.
use ward_analysis_api::domain::types::FactKind;
use ward_lang_jvm::domain::checks::kotlin::syntax_rows::class_data_abstraction_coupling;

#[path = "common/kotlin_project.rs"]
mod kotlin_project;

/// The values the rule reports, with the limit `max`, for `source` beside the file `other`.
fn counted(source: &str, other: &str, max: usize) -> Vec<String> {
    let check = class_data_abstraction_coupling(max, "{value} of {max}".to_owned());
    kotlin_project::beside(&check, source, other, &[FactKind::Call]).into_iter().map(|found| found.message).collect()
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
