//! The catalog format of the reader of `rule_reference`: rows, status files and rejections.
use crate::infrastructure::analysis::rule_reference::{Row, Status, TOOLS, UNLISTED_REASON, catalog, check_unique, parse, parse_with, read, status_files, testdata};
use std::collections::BTreeMap;
use super::implemented;
use std::collections::BTreeSet;

use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::rule::RulePreset;

// The catalog format, from RuleCatalogReaderTest.

const VALID: &str = r##"
[[rule]]
name = "method-length"
category = "sizes"
presets = ["standard", "strict"]
status = { java = "planned", kotlin = "implemented", python = "not-applicable" }
issues = { java = "#284" }
not-applicable = { python = "no methods" }
ids = { kotlin = "ward:kotlin/function-length" }
checkstyle = ["MethodLength"]
eslint = ["max-lines-per-function"]
"##;

#[test]
fn a_row_gives_its_status_ids_presets_and_counterparts() {
    let rows = parse("test.toml", VALID);
    let row = &rows[0];
    assert_eq!(row.name, "method-length");
    assert_eq!(row.category, "sizes");
    assert_eq!(row.presets, BTreeSet::from([RulePreset::Standard, RulePreset::Strict]));
    assert_eq!(*row.status(AnalysisLanguage::Java), Status::Planned("#284".to_owned()));
    assert_eq!(row.reason(AnalysisLanguage::Python), "no methods");
    assert_eq!(row.languages(implemented), vec![AnalysisLanguage::Kotlin]);
    assert_eq!(row.id_for(AnalysisLanguage::Kotlin), "ward:kotlin/function-length");
    assert_eq!(row.id_for(AnalysisLanguage::Java), "ward:java/method-length");
    assert_eq!(row.counterparts["checkstyle"], vec!["MethodLength".to_owned()]);
    assert_eq!(row.page, "test");
}

#[test]
fn a_language_that_a_row_omits_does_not_apply() {
    let rows = parse("test.toml", VALID);
    assert_eq!(*rows[0].status(AnalysisLanguage::Swift), Status::NotApplicable);
    assert_eq!(rows[0].reason(AnalysisLanguage::Swift), UNLISTED_REASON);
    assert_eq!(
        rows[0].languages(|status| *status == Status::NotApplicable),
        vec![
            AnalysisLanguage::TypeScript,
            AnalysisLanguage::JavaScript,
            AnalysisLanguage::Python,
            AnalysisLanguage::Swift,
            AnalysisLanguage::Rust,
            AnalysisLanguage::CSharp,
            AnalysisLanguage::OpenApi,
            AnalysisLanguage::Android,
        ]
    );
}

#[test]
fn the_shipped_catalog_loads_every_row_and_finds_rows_by_name() {
    let headers: usize = read(&testdata().join("catalog/files.txt"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|stem| {
            read(&testdata().join(format!("catalog/{stem}.toml")))
                .lines()
                .filter(|line| line.trim() == "[[rule]]")
                .count()
        })
        .sum();
    let rows = catalog();
    assert_eq!(rows.len(), headers);
    assert!(rows.iter().any(|row| row.name == "method-length"));
    assert!(!rows.iter().any(|row| row.name == "no-such-rule"));
}

#[test]
fn every_tool_of_the_roadmaps_is_listed_once() {
    let tools: BTreeSet<&str> = TOOLS.iter().map(|(tool, _)| *tool).collect();
    assert_eq!(tools.len(), TOOLS.len());
}

// What makes a row or a catalog unusable, from RuleCatalogRejectionTest and CatalogModelTest.

#[test]
#[should_panic(expected = "a planned rule must name its issue")]
fn a_planned_row_without_an_issue_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\ncategory = \"c\"\nstatus = { java = \"planned\" }\n");
}

#[test]
#[should_panic(expected = "a planned rule must name its issue")]
fn a_planned_row_whose_issue_is_not_a_number_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"planned\" }\nissues = { java = \"12\" }\n");
}

#[test]
#[should_panic(expected = "a not-applicable rule must give a reason")]
fn a_not_applicable_row_without_a_reason_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"not-applicable\" }\n");
}

#[test]
#[should_panic(expected = "a not-applicable rule must give a reason")]
fn a_not_applicable_row_with_a_blank_reason_fails() {
    parse(
        "test.toml",
        "[[rule]]\nname = \"x\"\nstatus = { java = \"not-applicable\" }\nnot-applicable = { java = \" \" }\n",
    );
}

#[test]
#[should_panic(expected = "only a not-applicable rule gives a reason")]
fn a_planned_row_with_a_reason_fails() {
    parse(
        "test.toml",
        "[[rule]]\nname = \"x\"\nstatus = { java = \"planned\" }\nissues = { java = \"#1\" }\nnot-applicable = { java = \"why\" }\n",
    );
}

#[test]
#[should_panic(expected = "only a planned rule names an issue")]
fn an_implemented_row_that_names_an_issue_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"implemented\" }\nissues = { java = \"#1\" }\n");
}

#[test]
#[should_panic(expected = "'issues' names kotlin with no status")]
fn an_issue_for_a_language_without_a_status_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"implemented\" }\nissues = { kotlin = \"#1\" }\n");
}

#[test]
#[should_panic(expected = "unknown status for java")]
fn an_unknown_status_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"done\" }\n");
}

#[test]
#[should_panic(expected = "not an engine language")]
fn an_unknown_language_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { cobol = \"planned\" }\n");
}

#[test]
#[should_panic(expected = "unknown key 'sonar'")]
fn a_counterpart_of_an_unknown_tool_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nsonar = [\"S1\"]\n");
}

#[test]
#[should_panic(expected = "is not standard or strict")]
fn an_unknown_preset_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\npresets = [\"loose\"]\n");
}

#[test]
#[should_panic(expected = "must be lower-case words")]
fn a_bad_name_fails() {
    parse("test.toml", "[[rule]]\nname = \"Bad_Name\"\n");
}

#[test]
#[should_panic(expected = "must be ward:java/<name>")]
fn an_id_of_another_language_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nids = { java = \"ward:kotlin/x\" }\n");
}

#[test]
#[should_panic(expected = "'name' must be a non-blank string")]
fn a_blank_name_fails() {
    parse("test.toml", "[[rule]]\nname = \"\"\n");
}

#[test]
#[should_panic(expected = "is not valid TOML")]
fn an_invalid_file_fails() {
    parse("test.toml", "[[rule]\n");
}

#[test]
#[should_panic(expected = "must be a list of strings")]
fn a_counterpart_that_is_not_a_list_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\neslint = \"max-len\"\n");
}

const PLANNED_ROW: &str = "[[rule]]\nname = \"method-length\"\ncategory = \"sizes\"\nstatus = { java = \"planned\" }\nissues = { java = \"#284\" }\ncheckstyle = [\"MethodLength\"]\n";

#[test]
#[should_panic(expected = "Rule name 'method-length' is in the catalog twice")]
fn two_rows_with_the_same_name_fail() {
    check_unique(&parse("test.toml", &format!("{PLANNED_ROW}\n{PLANNED_ROW}")));
}

#[test]
#[should_panic(expected = "The checkstyle rule 'MethodLength' is in the catalog twice")]
fn two_rows_with_the_same_upstream_rule_fail() {
    let text = format!("{PLANNED_ROW}\n[[rule]]\nname = \"other\"\ncheckstyle = [\"MethodLength\"]\n");
    check_unique(&parse("test.toml", &text));
}

// The status files, from CatalogStatusFilesTest.

fn entry(status: &str, issue: &str) -> (String, String) {
    (status.to_owned(), issue.to_owned())
}

fn with_statuses(row: &str, statuses: &[(AnalysisLanguage, (String, String))]) -> Vec<Row> {
    let external = BTreeMap::from([("x".to_owned(), statuses.iter().cloned().collect())]);
    parse_with("test.toml", &format!("[[rule]]\nname = \"x\"\n{row}\n"), &external, &BTreeMap::new())
}

#[test]
fn status_files_give_the_status_of_each_language() {
    let rows = with_statuses(
        "not-applicable = { swift = \"no\" }",
        &[
            (AnalysisLanguage::Java, entry("implemented", "")),
            (AnalysisLanguage::Python, entry("planned", "#12")),
            (AnalysisLanguage::Swift, entry("not-applicable", "")),
        ],
    );
    assert_eq!(*rows[0].status(AnalysisLanguage::Java), Status::Implemented);
    assert_eq!(*rows[0].status(AnalysisLanguage::Python), Status::Planned("#12".to_owned()));
    assert_eq!(rows[0].reason(AnalysisLanguage::Swift), "no");
}

#[test]
#[should_panic(expected = "the status of java is in the row and in a status file")]
fn a_language_in_the_row_and_in_a_status_file_is_rejected() {
    with_statuses("status = { java = \"implemented\" }", &[(AnalysisLanguage::Java, entry("implemented", ""))]);
}

#[test]
#[should_panic(expected = "'not-applicable' names swift with no status")]
fn a_reason_for_a_language_without_status_is_rejected() {
    with_statuses("not-applicable = { swift = \"no\" }", &[(AnalysisLanguage::Java, entry("implemented", ""))]);
}

#[test]
#[should_panic(expected = "has no row 'missing' but a status file names it")]
fn a_status_file_that_names_an_unknown_row_is_rejected() {
    let external = BTreeMap::from([(
        "missing".to_owned(),
        BTreeMap::from([(AnalysisLanguage::Java, entry("implemented", ""))]),
    )]);
    parse_with("test.toml", PLANNED_ROW, &external, &BTreeMap::new());
}

#[test]
#[should_panic(expected = "'scope' must be \"text\" and the row needs a status")]
fn a_text_row_without_a_text_status_is_rejected() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nscope = \"text\"\n");
}

#[test]
fn a_missing_status_file_says_nothing() {
    assert!(status_files("no-such-catalog-file").is_empty());
}

#[test]
fn the_status_files_of_a_catalog_file_are_read() {
    let statuses = status_files("checkstyle-sizes");
    assert_eq!(statuses["file-length"][&AnalysisLanguage::Java], entry("implemented", ""));
}

// The security catalog, from SecurityCatalogTest.
