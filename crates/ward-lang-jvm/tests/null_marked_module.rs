//! A `@NullMarked` module marks every package of its own source root, so the rules that ask for the
//! annotation stay silent there and keep reporting the source roots the module does not cover.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::libraries::modern_java::{NullMarkedCheck, NullMarkedSite};

const CLASS: &str = "package app;\nimport org.jspecify.annotations.Nullable;\nfinal class Name {\n  @Nullable String field;\n}\n";
const INFO: &str = "package app;\n";

/// The files that the check of `site` reports over a module and a test source set, the module
/// written as `module`.
fn reported(site: NullMarkedSite, module: &str) -> Vec<String> {
    over(site, &[
        ("m/src/main/java/module-info.java", module),
        ("m/src/main/java/app/package-info.java", INFO),
        ("m/src/main/java/app/Name.java", CLASS),
        ("m/src/test/java/app/package-info.java", INFO),
        ("m/src/test/java/app/NameTest.java", CLASS),
    ])
}

fn over(site: NullMarkedSite, files: &[(&str, &str)]) -> Vec<String> {
    let trees = files
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit");
            ((*path).to_owned(), JavaFrontend.parse(&unit).tree)
        })
        .collect::<BTreeMap<_, _>>();
    NullMarkedCheck::new(site, "unmarked".to_owned()).project(&trees).into_iter().map(|found| found.path).collect()
}

const MARKED: &str = "@org.jspecify.annotations.NullMarked\nmodule app {}\n";
const UNMARKED: &str = "module app {}\n";

#[test]
fn a_marked_module_covers_the_packages_of_its_source_root_only() {
    assert_eq!(reported(NullMarkedSite::PackageInfo, MARKED), ["m/src/test/java/app/package-info.java"]);
    assert_eq!(reported(NullMarkedSite::Class, MARKED), ["m/src/test/java/app/NameTest.java"]);
}

#[test]
fn a_null_marked_annotation_of_the_project_marks_no_module() {
    let own = "import app.NullMarked;\n\n@NullMarked\nmodule app {}\n";
    assert_eq!(reported(NullMarkedSite::PackageInfo, own).len(), 2);
    let imported = "import org.jspecify.annotations.NullMarked;\n\n@NullMarked\nmodule app {}\n";
    assert_eq!(reported(NullMarkedSite::PackageInfo, imported).len(), 1);
}

#[test]
fn a_package_that_opts_out_of_a_marked_module_is_still_reported() {
    let files = [
        ("m/src/main/java/module-info.java", MARKED),
        ("m/src/main/java/app/package-info.java", "@org.jspecify.annotations.NullUnmarked\npackage app;\n"),
        ("m/src/main/java/app/Name.java", CLASS),
    ];
    assert_eq!(over(NullMarkedSite::PackageInfo, &files), ["m/src/main/java/app/package-info.java"]);
    assert_eq!(over(NullMarkedSite::Class, &files), ["m/src/main/java/app/Name.java"]);
}

#[test]
fn an_unmarked_module_covers_nothing() {
    assert_eq!(reported(NullMarkedSite::PackageInfo, UNMARKED).len(), 2);
    assert_eq!(reported(NullMarkedSite::Class, UNMARKED).len(), 2);
}
