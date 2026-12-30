//! A `@NullMarked` module covers every class of its source root.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::modern_java::{NullMarkedCheck, NullMarkedSite};

const CLASS: &str = "package app;\nimport org.jspecify.annotations.Nullable;\nclass Name {\n  @Nullable String field;\n}\n";

/// The files reported for a class under the module and one outside it, `module` being the text of
/// the `module-info.java` of the first source root.
fn reported(module: &str) -> Vec<String> {
    let files = [
        ("a/src/main/java/module-info.java", module),
        ("a/src/main/java/app/Name.java", CLASS),
        ("b/src/main/java/app/Name.java", CLASS),
    ];
    let trees = files
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit");
            ((*path).to_owned(), JavaFrontend.parse(&unit).tree)
        })
        .collect::<BTreeMap<_, _>>();
    let check = NullMarkedCheck::new(NullMarkedSite::Class, "unmarked".to_owned());
    check.project(&trees).into_iter().map(|found| found.path).collect()
}

#[test]
fn a_marked_module_covers_the_classes_of_its_source_root_only() {
    let module = "import org.jspecify.annotations.NullMarked;\n\n@NullMarked\nmodule app {\n  requires org.jspecify;\n}\n";
    assert_eq!(reported(module), ["b/src/main/java/app/Name.java"]);
}

#[test]
fn an_unmarked_module_covers_nothing() {
    let module = "/** Not NullMarked. */\nmodule app {\n  requires org.jspecify;\n}\n";
    assert_eq!(reported(module), ["a/src/main/java/app/Name.java", "b/src/main/java/app/Name.java"]);
}
