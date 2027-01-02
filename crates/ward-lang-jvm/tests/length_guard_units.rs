//! Direct cases of `inverted-length-guard` (#938), run on inline sources.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::strings::inverted_length_guard::inverted_length_guard;

const RETURN_S: &str = "    return s;\n";

fn run(body: &str) -> Vec<String> {
    let source = format!("final class C {{\n  String t(String s, int n) {{\n{body}  }}\n}}\n");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    inverted_length_guard()(&tree, &unit)
        .iter()
        .map(|hit| format!("{}:{}", hit.span.start_line(), hit.span.start_column()))
        .collect()
}

#[test]
fn a_call_in_the_branch_of_a_shorter_string_is_reported() {
    assert_eq!(
        run(&format!("    if (s.length() < n) return s.substring(n);\n{RETURN_S}")),
        ["3:32"]
    );
    assert_eq!(run("    return n > s.length() ? s.substring(n) : s;\n").len(), 1);
    assert_eq!(
        run("    if (s.length() >= n) return s; else return s.substring(n);\n").len(),
        1
    );
    assert_eq!(
        run(&format!("    if (s.length() <= n) return \"\" + s.charAt(n);\n{RETURN_S}")).len(),
        1
    );
}

#[test]
fn a_local_that_holds_the_length_counts_as_the_length() {
    let held = "    int k = s.length();\n";
    let guard = "    if (k < n) return s.substring(n);\n";
    assert_eq!(run(&format!("{held}{guard}{RETURN_S}")).len(), 1);
    assert!(run(&format!("{held}    k = 1;\n{guard}{RETURN_S}")).is_empty());
    assert!(run(&format!("    int k;\n{guard}{RETURN_S}")).is_empty());
}

#[test]
fn correct_guards_other_calls_and_changed_names_are_not_reported() {
    let none = |condition: &str| {
        assert!(run(&format!("    if ({condition}\n{RETURN_S}")).is_empty(), "{condition}");
    };
    none("s.length() >= n) return s.substring(n);");
    none("s.length() <= n) return s.substring(n);");
    none("s.length() < n || n > 1) return s.substring(n);");
    none("s.length() < n) return s.substring(n + 1);");
    none("s.length() < n) { n = 0; return s.substring(n); }");
    none("s.length() == n) return s.substring(n);");
    none("s.trim().length() < n) return s.trim().substring(n);");
    none("n < n) return s.substring(n);");
}
