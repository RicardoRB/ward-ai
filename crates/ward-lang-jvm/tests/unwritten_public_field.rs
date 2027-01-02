//! The project check of `unwritten-public-field` over several files.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::fields::unwritten_public_field::UnwrittenPublicField;

const HOLDER: &str = "public class Holder {\n  public String name;\n  public int count;\n}\n";

fn trees(files: &[(&str, &str)]) -> BTreeMap<String, SyntaxNode> {
    files
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit");
            ((*path).to_owned(), JavaFrontend.parse(&unit).tree)
        })
        .collect()
}

fn places(files: &[(&str, &str)]) -> Vec<(String, usize, usize, String)> {
    UnwrittenPublicField::new("{value} is never written".to_owned())
        .project(&trees(files))
        .into_iter()
        .map(|m| {
            let span = m.span.expect("span");
            (m.path, span.start_line(), span.start_column(), m.message)
        })
        .collect()
}

#[test]
fn a_read_in_another_file_is_reported_when_no_file_writes_the_field() {
    let user = "class User {\n  int f(Holder h) { return h.name.length(); }\n}\n";
    let found = places(&[("Holder.java", HOLDER), ("User.java", user)]);
    assert_eq!(
        found,
        vec![("User.java".to_owned(), 2, 30, "name is never written".to_owned())]
    );
}

#[test]
fn a_write_in_another_file_clears_the_field_everywhere() {
    let writer = "class Writer {\n  void set(Holder h) { h.name = \"x\"; }\n}\n";
    let user = "class User {\n  int f(Holder h) { return h.name.length(); }\n}\n";
    assert!(places(&[("Holder.java", HOLDER), ("User.java", user), ("Writer.java", writer)]).is_empty());
}

#[test]
fn a_null_write_and_a_this_qualified_read_do_not_count() {
    let writer = "class Writer {\n  void clear(Holder h) { h.name = null; }\n}\n";
    let own = "class Own {\n  Holder h;\n  int f() { return this.name.length(); }\n}\n";
    let found = places(&[("Holder.java", HOLDER), ("Writer.java", writer), ("Own.java", own)]);
    assert!(found.is_empty());
}

#[test]
fn a_primitive_an_annotated_and_a_private_field_are_left_alone() {
    let holder = "public class H {\n  public int count;\n  @Inject public String a;\n  private String b;\n  int f() { return count + a.length() + b.length(); }\n}\n";
    assert!(places(&[("H.java", holder)]).is_empty());
}
