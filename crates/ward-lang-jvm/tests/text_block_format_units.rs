//! `ward format` and `text-block-google-style-formatting` agree: a formatted source is never
//! reported by the rule.

use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::format::java::JavaFormatter;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::layout::text_block::text_block_format;

fn reported(source: &str) -> usize {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    text_block_format()(&tree, &unit).len()
}

fn formatted(source: &str) -> String {
    match JavaFormatter.format(source, &FormatOptions::default()) {
        FormatResult::Formatted(text) => text,
        FormatResult::Unchanged => source.to_owned(),
        FormatResult::Refused { reason, .. } => panic!("refused: {reason}"),
    }
}

#[test]
fn a_formatted_text_block_argument_is_not_reported() {
    let cases = [
        "class A {\n  void f() {\n    assertThat(s).contains(\n        \"\"\"\n        text\n        \"\"\"\n    );\n  }\n}\n",
        "class A {\n  void f() {\n    assertThat(s).contains(\"\"\"\n        text\n        \"\"\");\n  }\n}\n",
        "class A {\n  void f() {\n    g(1, \"\"\"\n        text\n        \"\"\", 2);\n  }\n}\n",
        "class A {\n  String t =\n      \"\"\"\n      text\n      \"\"\";\n}\n",
    ];
    for source in cases {
        let once = formatted(source);
        assert_eq!(reported(&once), 0, "{once}");
        assert_eq!(formatted(&once), once, "second run changes {once}");
    }
}
