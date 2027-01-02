//! Direct cases of the module directive and module import order checks.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::imports::module_order::{
    ModulePlacement, module_directive_order, module_import_order,
};
use ward_lang_jvm::domain::checks::finder_checks::FindBoxed;

fn run(find: FindBoxed, source: &str) -> Vec<(usize, String)> {
    let unit = SourceUnit::new("module-info.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit)
        .into_iter()
        .map(|hit| (hit.span.start_line(), hit.value))
        .collect()
}

fn order() -> Vec<String> {
    ["requires", "exports"].map(str::to_owned).to_vec()
}

#[test]
fn a_directive_before_a_lower_ranked_one_is_misordered() {
    let source = "module m {\n  exports a;\n\n  requires b;\n}";
    assert_eq!(
        run(module_directive_order(order(), true), source),
        [(4, "requires".to_owned())]
    );
}

#[test]
fn blocks_need_exactly_one_blank_line_and_none_inside() {
    let glued = "module m {\n  requires a;\n  exports b;\n}";
    assert_eq!(run(module_directive_order(order(), true), glued).len(), 1);
    assert!(run(module_directive_order(order(), false), glued).is_empty());
    let split = "module m {\n  requires a;\n\n  requires b;\n}";
    assert_eq!(run(module_directive_order(order(), true), split).len(), 1);
}

#[test]
fn a_repeated_block_is_reported_and_unlisted_kinds_are_ignored() {
    let repeated = "module m {\n  requires a;\n\n  exports b;\n\n  requires c;\n}";
    assert_eq!(run(module_directive_order(order(), true), repeated).len(), 1);
    let unlisted = "module m {\n  requires a;\n  uses b;\n}";
    assert!(run(module_directive_order(order(), true), unlisted).is_empty());
}

#[test]
fn module_imports_follow_the_configured_side_and_sort_by_name() {
    let low = "import java.util.List;\nimport module java.base;\nclass A {}";
    assert_eq!(
        run(module_import_order(ModulePlacement::Top, false), low),
        [(2, "java.base".to_owned())]
    );
    assert!(run(module_import_order(ModulePlacement::Bottom, false), low).is_empty());
    let unsorted = "import module b.x;\nimport module a.x;\nclass A {}";
    assert_eq!(run(module_import_order(ModulePlacement::Top, false), unsorted).len(), 1);
}

#[test]
fn separation_between_module_and_other_imports_is_checked_when_asked() {
    let glued = "import module java.base;\nimport java.util.List;\nclass A {}";
    assert_eq!(run(module_import_order(ModulePlacement::Top, true), glued).len(), 1);
    assert!(run(module_import_order(ModulePlacement::Top, false), glued).is_empty());
}
