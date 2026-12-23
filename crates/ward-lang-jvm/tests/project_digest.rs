//! The project digest of the Java and Kotlin type facts, which the cache key of every file that
//! reads another file's declarations holds (#1201): it changes with a declaration and stays with an
//! edit inside a method body.

use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::{JavaTypeFacts, JvmLibrary, KotlinTypeFacts};

/// A library with no class to read: the digest reads only the project's own declarations. It knows
/// that `java.lang.Object` exists, so that the parameter of an `equals` resolves.
struct NoLibrary;

impl JvmLibrary for NoLibrary {
    fn class_bytes(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn exists(&self, name: &str) -> bool {
        name == "java.lang.Object"
    }
}

fn trees(frontend: &dyn LanguageFrontend, language: AnalysisLanguage, path: &str, text: &str) -> BTreeMap<String, SyntaxNode> {
    let unit = SourceUnit::new(path, language, text).expect("unit");
    BTreeMap::from([(path.to_owned(), frontend.parse(&unit).tree)])
}

fn java_digest(text: &str) -> String {
    let java = trees(&JavaFrontend, AnalysisLanguage::Java, "src/shop/Cart.java", text);
    JavaTypeFacts::new(Arc::new(NoLibrary), Arc::new(KotlinFrontend)).of(java, &BTreeMap::new()).project_digest()
}

fn kotlin_digest(text: &str) -> String {
    let kotlin = trees(&KotlinFrontend, AnalysisLanguage::Kotlin, "src/shop/Cart.kt", text);
    KotlinTypeFacts::new(Arc::new(NoLibrary), Arc::new(JavaFrontend)).of(kotlin, &BTreeMap::new()).project_digest()
}

#[test]
fn the_java_project_digest_changes_with_a_declaration_and_not_with_a_body() {
    let base = java_digest("package shop;\nclass Cart {\n  int total() { return 1; }\n}\n");
    assert!(!base.is_empty());
    assert_eq!(java_digest("package shop;\nclass Cart {\n  int total() { return 2; }\n}\n"), base, "a body edit");
    assert_ne!(java_digest("package shop;\nclass Cart {\n  long total() { return 1; }\n}\n"), base, "a return type");
    assert_ne!(java_digest("package shop;\nclass Cart {\n  int total() { return 1; }\n  int size;\n}\n"), base, "a field");
    assert_ne!(java_digest("package shop;\nclass Cart {\n  int total() { return 1; }\n  int total(int... more) { return 1; }\n}\n"), base, "an overload");
}

#[test]
fn the_java_project_digest_changes_when_a_method_starts_or_stops_always_throwing() {
    let base = java_digest("package shop;\nfinal class Cart {\n  static void stop() { log(); }\n}\n");
    let throwing = java_digest("package shop;\nfinal class Cart {\n  static void stop() { throw new IllegalStateException(); }\n}\n");
    assert_ne!(throwing, base);
}

#[test]
fn the_java_project_digest_follows_what_an_equals_does_and_no_other_body() {
    let cart = |equals: &str, total: &str| {
        java_digest(&format!("package shop;\nclass Cart {{\n  int total() {{ return {total}; }}\n  public boolean equals(Object o) {{ {equals} }}\n}}\n"))
    };
    let identity = cart("return this == o;", "1");
    assert_eq!(cart("return o == this;", "1"), identity, "the same comparison");
    assert_eq!(cart("return this == o;", "2"), identity, "another body");
    assert_ne!(cart("return o instanceof Cart;", "1"), identity, "a comparison of content");
}

/// #1373: what a method gives, which `close-resource` reads from other files, is a declaration
/// of the digest; the rest of a body is not.
#[test]
fn the_java_project_digest_holds_what_a_method_gives() {
    let cart = |body: &str| java_digest(&format!("package shop;\nclass Cart {{\n  Cart items;\n  Cart items() {{ {body} }}\n}}\n"));
    let lent = cart("return items;");
    assert_eq!(cart("System.gc(); return this.items;"), lent, "the field is still what it gives");
    assert_ne!(cart("return new Cart();"), lent, "a new object");
}

#[test]
fn the_kotlin_project_digest_changes_with_a_declaration_and_not_with_a_body() {
    let base = kotlin_digest("package shop\nclass Cart {\n  fun total(): Int { return 1 }\n}\n");
    assert!(!base.is_empty());
    assert_eq!(kotlin_digest("package shop\nclass Cart {\n  fun total(): Int { return 2 }\n}\n"), base, "a body edit");
    assert_ne!(kotlin_digest("package shop\nclass Cart {\n  fun total(): Long { return 1 }\n}\n"), base, "a return type");
}

#[test]
fn facts_that_know_no_project_have_an_empty_digest() {
    assert_eq!(JavaTypeFacts::new(Arc::new(NoLibrary), Arc::new(KotlinFrontend)).project_digest(), "");
    assert_eq!(KotlinTypeFacts::new(Arc::new(NoLibrary), Arc::new(JavaFrontend)).project_digest(), "");
}

#[test]
fn the_java_project_digest_covers_the_access_and_the_package_that_overriding_reads() {
    let base = java_digest("package shop;\nclass Cart {\n  void total() {}\n}\n");
    assert_ne!(java_digest("package shop;\nclass Cart {\n  public void total() {}\n}\n"), base, "an access");
    assert_ne!(java_digest("package other;\nclass Cart {\n  void total() {}\n}\n"), base, "a package");
}

#[test]
fn the_java_project_digest_covers_what_a_method_hands_out() {
    let field = java_digest("package shop;\nclass Cart {\n  int held;\n  int item() { return held; }\n}\n");
    let other = java_digest("package shop;\nclass Cart {\n  int held;\n  int item() { return Shop.current(); }\n}\n");
    assert_ne!(field, other, "a body that stops handing out a field");
}
