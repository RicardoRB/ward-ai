//! Kotlin and Java files link to the files that declare what they import, name and call, across
//! the two languages, and a main source does not see a test source.

use ward_analysis_api::domain::ir::{AnalysisLanguage, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::dependency::{JavaFileSummarizer, JvmDependencyResolver, JvmSourceRoot, KotlinFileSummarizer};

fn summary(path: &str, text: &str) -> FileSummary {
    let unit = SourceUnit::new(path, AnalysisLanguage::Kotlin, text).expect("unit");
    KotlinFileSummarizer.summarize(&unit, &KotlinFrontend.parse(&unit).tree)
}

fn root(directory: &str, test: bool) -> JvmSourceRoot {
    JvmSourceRoot { directory: directory.to_owned(), module: String::new(), test }
}

fn edges(files: &[FileSummary]) -> Vec<(String, String)> {
    let roots = vec![root("src/main/kotlin", false), root("src/test/kotlin", true)];
    JvmDependencyResolver::new(roots).resolve(files).into_iter().map(|edge| (edge.from, edge.to)).collect()
}

#[test]
fn imports_aliases_and_member_calls_link_files_once() {
    let files = [
        summary("src/main/kotlin/a/Model.kt", "package a\n\nclass Model\n"),
        summary("src/main/kotlin/a/Helpers.kt", "package a\n\nfun helper() = 1\n"),
        summary("src/main/kotlin/b/Use.kt", "package b\n\nimport a.Model as M\nimport a.*\n\nfun use(): M = M().also { helper() }\n"),
    ];
    let found = edges(&files);
    assert_eq!(found, [("src/main/kotlin/b/Use.kt".to_owned(), "src/main/kotlin/a/Model.kt".to_owned()), ("src/main/kotlin/b/Use.kt".to_owned(), "src/main/kotlin/a/Helpers.kt".to_owned())]);
    assert!(files[1].declared.iter().any(|symbol| symbol.name == "a.HelpersKt"));
}

#[test]
fn a_main_source_does_not_see_a_test_source_and_a_script_declares_nothing() {
    let files = [summary("src/test/kotlin/a/Fixture.kt", "package a\n\nclass Fixture\n"), summary("src/main/kotlin/a/Wrong.kt", "package a\n\nval f = Fixture()\n"), summary("src/test/kotlin/a/Uses.kt", "package a\n\nval g = Fixture()\n")];
    assert_eq!(edges(&files), [("src/test/kotlin/a/Uses.kt".to_owned(), "src/test/kotlin/a/Fixture.kt".to_owned())]);
    let script = summary("build.gradle.kts", "plugins { }\n");
    assert!(script.declared.is_empty() && script.imports.is_empty());
}

#[test]
fn a_jvm_name_annotation_names_the_facade() {
    let file = summary("src/main/kotlin/a/util.kt", "@file:JvmName(\"Utilities\")\npackage a\n\nfun f() = 1\n");
    assert!(file.declared.iter().any(|symbol| symbol.name == "a.Utilities"));
    let plain = summary("src/main/kotlin/a/util.kt", "package a\n\nval x = 1\n");
    assert!(plain.declared.iter().any(|symbol| symbol.name == "a.UtilKt"));
}

fn java(path: &str, text: &str) -> FileSummary {
    let unit = SourceUnit::new(path, AnalysisLanguage::Java, text).expect("unit");
    JavaFileSummarizer.summarize(&unit, &JavaFrontend.parse(&unit).tree)
}

fn jvm_edges(files: &[FileSummary]) -> Vec<(String, String)> {
    let roots = vec![root("src/main/java", false), root("src/main/kotlin", false)];
    JvmDependencyResolver::new(roots).resolve(files).into_iter().map(|edge| (edge.from, edge.to)).collect()
}

fn pair(from: &str, to: &str) -> (String, String) {
    (from.to_owned(), to.to_owned())
}

#[test]
fn java_and_kotlin_files_link_to_each_other() {
    let files = [
        java("src/main/java/a/Price.java", "package a;\n\npublic class Price {\n  public static final Price ZERO = new Price();\n}\n"),
        summary("src/main/kotlin/b/Cart.kt", "package b\n\nimport a.Price\n\nclass Cart(val total: Price)\n"),
        java("src/main/java/c/Checkout.java", "package c;\n\nimport b.Cart;\n\nclass Checkout {\n  Cart cart;\n}\n"),
    ];
    assert_eq!(
        jvm_edges(&files),
        [pair("src/main/kotlin/b/Cart.kt", "src/main/java/a/Price.java"), pair("src/main/java/c/Checkout.java", "src/main/kotlin/b/Cart.kt")]
    );
}

#[test]
fn java_names_resolve_in_the_lookup_order_of_the_language() {
    let files = [
        java("src/main/java/a/Price.java", "package a;\n\npublic class Price {\n  public static Price zero() { return null; }\n}\n"),
        java("src/main/java/a/Money.java", "package a;\n\nclass Money {\n  Price price;\n}\n"),
        java("src/main/java/b/Wildcard.java", "package b;\n\nimport a.*;\n\nclass Wildcard {\n  Price price;\n}\n"),
        java("src/main/java/b/Statics.java", "package b;\n\nimport static a.Price.zero;\n\nclass Statics {\n  Object p = zero();\n}\n"),
        java("src/main/java/b/Qualified.java", "package b;\n\nclass Qualified {\n  a.Price price;\n}\n"),
        java("src/main/java/b/Own.java", "package b;\n\nimport a.*;\n\nclass Own {\n  class Price {}\n  Price price;\n}\n"),
    ];
    let found = jvm_edges(&files);
    let money = pair("src/main/java/a/Money.java", "src/main/java/a/Price.java");
    let wildcard = pair("src/main/java/b/Wildcard.java", "src/main/java/a/Price.java");
    let statics = pair("src/main/java/b/Statics.java", "src/main/java/a/Price.java");
    let qualified = pair("src/main/java/b/Qualified.java", "src/main/java/a/Price.java");
    assert_eq!(found, [money, wildcard, statics, qualified]);
    assert!(files[5].declared.iter().any(|symbol| symbol.name == "b.Own.Price"));
}
