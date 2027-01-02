//! Direct cases of `equals-wrong-thing` that follow the accessors of the file (#1027).

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::equality::mismatched_members::equals_wrong_thing;

fn reports(source: &str) -> usize {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    equals_wrong_thing()(&tree, &unit).len()
}

fn class_with(accessor: &str, comparison: &str) -> String {
    format!(
        "class A {{ private String name; private String other; {accessor}
  public boolean equals(Object o) {{ A that = (A) o; return {comparison}; }} }}"
    )
}

#[test]
fn equals_follows_accessors_that_return_the_same_field() {
    let accessor = "String value() { return name; }";
    assert_eq!(
        reports(&class_with(accessor, "name.equals(that.value())")),
        0
    );
    assert_eq!(
        reports(&class_with(accessor, "this.name.equals(that.value())")),
        0
    );
}

#[test]
fn equals_still_reports_accessors_of_another_field() {
    let accessor = "String value() { return other; }";
    assert_eq!(
        reports(&class_with(accessor, "name.equals(that.value())")),
        1
    );
    assert_eq!(reports(&class_with("", "name.equals(that.other)")), 1);
}
