//! A class takes the nullness scope of the `package-info.java` of its own source root, as javac
//! compiles `src/test/java` with the `package-info` of that source set.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const MARKED: &str = "org.jspecify.annotations.NullMarked";
const MAIN_INFO: &str = "m/src/main/java/app/package-info.java";
const TEST_INFO: &str = "m/src/test/java/app/package-info.java";
const MAIN_CLASS: &str = "m/src/main/java/app/Main.java";
const TEST_CLASS: &str = "m/src/test/java/app/HelperTest.java";
const CLASS_TEXT: &str = "package app;\nclass Name {\n  String field;\n}\n";

/// The scopes of `String field;` in the file at `path`, over a module whose two source sets
/// declare the package `app`; the test one has `test_info` for its `package-info`.
fn scopes(path: &str, test_info: &str) -> Vec<String> {
    let files = [
        (MAIN_INFO, "@org.jspecify.annotations.NullMarked\npackage app;\n"),
        (TEST_INFO, test_info),
        (MAIN_CLASS, CLASS_TEXT),
        (TEST_CLASS, CLASS_TEXT),
    ];
    let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit")).collect();
    let trees = units.iter().map(|unit| (unit.path().to_owned(), JavaFrontend.parse(unit).tree)).collect::<BTreeMap<_, _>>();
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new());
    let start = CLASS_TEXT.find("String field;").expect("field");
    let span = Span::from_byte_range(CLASS_TEXT, start..start + "String field;".len()).expect("span");
    let unit = units.iter().find(|unit| unit.path() == path).expect("unit");
    facts.facts_of(unit, &[span], &BTreeSet::from_iter([FactKind::Annotations])).at(&span).more.scopes.clone()
}

#[test]
fn a_main_class_takes_the_scope_of_the_main_package_info() {
    assert_eq!(scopes(MAIN_CLASS, "package app;\n"), [MARKED]);
}

#[test]
fn a_test_class_does_not_take_the_scope_of_the_main_package_info() {
    assert!(scopes(TEST_CLASS, "/** Tests. */\npackage app;\n").is_empty());
}

#[test]
fn a_test_class_takes_the_scope_of_the_test_package_info() {
    assert_eq!(scopes(TEST_CLASS, "@org.jspecify.annotations.NullMarked\npackage app;\n"), [MARKED]);
}
