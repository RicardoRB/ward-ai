//! Duplicate code: options, clone detection over token lists, and the duplicated share.
use super::common::{FixedFrontend, branch, engine, support, unit};
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, Span, SyntaxNode};
use ward_analysis_engine::domain::duplicates::{
    DuplicateCodeOptions, DuplicatedShare, Interner, Token, compact, detect, tokens_of,
};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

fn token(value: &str, offset: usize) -> Token {
    Token {
        value: value.to_owned(),
        span: Span::new(1, offset + 1, 1, offset + 2, offset, offset + 1).expect("span"),
    }
}

fn file(values: &[&str]) -> Vec<Token> {
    values.iter().enumerate().map(|(i, v)| token(v, i)).collect()
}

fn files(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<Token>> {
    entries
        .iter()
        .map(|(path, values)| ((*path).to_owned(), file(values)))
        .collect()
}

#[test]
fn options_default_and_read_from_the_body() {
    let defaults = DuplicateCodeOptions::parse("check = \"duplicate-code\"").expect("defaults");
    assert_eq!(defaults.min_tokens, 100);
    assert_eq!(defaults.max_duplicated_percent, 100);
    assert!(!defaults.ignore_literals);
    let body = "min-tokens = 4\nignore-literals = true\nignore-identifiers = true\nignore-annotations = true\nmax-duplicated-percent = 10";
    let set = DuplicateCodeOptions::parse(body).expect("options");
    assert_eq!(set.min_tokens, 4);
    assert!(set.ignore_literals && set.ignore_identifiers && set.ignore_annotations);
    assert_eq!(set.max_duplicated_percent, 10);
}

#[test]
fn options_reject_bad_numbers() {
    assert!(DuplicateCodeOptions::parse("min-tokens = 0").is_err());
    assert!(DuplicateCodeOptions::parse("min-tokens = many").is_err());
    assert!(DuplicateCodeOptions::parse("max-duplicated-percent = 101").is_err());
}

#[test]
fn a_run_shared_by_two_files_is_one_clone_extended_to_its_full_length() {
    let all = files(&[
        ("a.py", &["x", "a", "b", "c", "d", "e"]),
        ("b.py", &["y", "a", "b", "c", "d", "z"]),
    ]);
    let clones = detect(&all, 3);
    assert_eq!(clones.len(), 1);
    assert_eq!(clones[0].length, 4);
    assert_eq!(clones[0].copies[0].path, "a.py");
    assert_eq!(clones[0].copies[1].path, "b.py");
}

#[test]
fn nothing_repeats_below_the_minimum() {
    let all = files(&[("a.py", &["a", "b", "c"]), ("b.py", &["a", "b", "d"])]);
    assert!(detect(&all, 3).is_empty());
}

#[test]
fn a_run_that_overlaps_itself_is_no_clone_but_a_disjoint_repeat_is() {
    let overlapping = files(&[("a.py", &["a", "a", "a", "a", "a", "a"])]);
    assert!(detect(&overlapping, 2).is_empty());
    let apart = files(&[("a.py", &["a", "b", "c", "x", "a", "b", "c"])]);
    let clones = detect(&apart, 3);
    assert_eq!(clones.len(), 1);
    assert_eq!(clones[0].copies.len(), 2);
}

#[test]
fn the_share_counts_each_covered_token_once() {
    let all = files(&[
        ("a.py", &["x", "a", "b", "c", "d"]),
        ("b.py", &["a", "b", "c", "d", "z"]),
    ]);
    let clones = detect(&all, 4);
    let share = DuplicatedShare::of(&all, &clones);
    assert_eq!((share.duplicated_tokens(), share.total_tokens()), (8, 10));
    assert_eq!(share.percent(), 80);
    assert!(share.exceeds(79));
    assert!(!share.exceeds(80));
    assert_eq!(DuplicatedShare::of(&BTreeMap::new(), &[]).percent(), 0);
}

fn leaf(kind: &str, text: &str, offset: usize) -> SyntaxNode {
    let mut node = SyntaxNode::leaf(
        kind.to_owned(),
        Span::new(1, offset + 1, 1, offset + 2, offset, offset + 1).expect("span"),
    );
    node.fields.insert("text", text.to_owned());
    node
}

#[test]
fn tokens_skip_comments_and_abstract_literals_and_identifiers_when_asked() {
    let mut root = SyntaxNode::leaf("file", Span::new(1, 1, 1, 9, 0, 8).expect("span"));
    let mut decorator = SyntaxNode::leaf("decorator", Span::new(1, 1, 1, 2, 0, 1).expect("span"));
    decorator.children.push(leaf("NAME", "app", 0));
    root.children = vec![
        decorator,
        leaf("comment", "# note", 1),
        leaf("NAME", "total", 2),
        leaf("NUMBER", "42", 3),
        leaf("NEWLINE", "  ", 4),
    ].into();
    let plain = DuplicateCodeOptions::parse("").expect("options");
    let values: Vec<String> = tokens_of(&root, AnalysisLanguage::Python, &plain)
        .into_iter()
        .map(|t| t.value)
        .collect();
    assert_eq!(values.len(), 4);
    assert_eq!(values[3], "NEWLINE");
    let loose = DuplicateCodeOptions::parse(
        "ignore-literals = true\nignore-identifiers = true\nignore-annotations = true",
    )
    .expect("options");
    let values: Vec<String> = tokens_of(&root, AnalysisLanguage::Python, &loose)
        .into_iter()
        .map(|t| t.value)
        .collect();
    assert_eq!(values, vec!["<identifier>", "<literal>", "NEWLINE"]);
    let other = tokens_of(&root, AnalysisLanguage::Rust, &loose);
    assert_eq!(other.len(), 4);
}

#[test]
fn java_package_and_import_lines_are_never_tokens_and_its_literals_and_annotations_follow_the_options() {
    let mut root = SyntaxNode::leaf("file", Span::new(1, 1, 1, 9, 0, 8).expect("span"));
    let mut import = SyntaxNode::leaf("importDeclaration", Span::new(1, 1, 1, 2, 0, 1).expect("span"));
    import.children.push(leaf("IDENTIFIER", "java", 0));
    let mut annotation = SyntaxNode::leaf("annotation", Span::new(1, 1, 1, 2, 0, 1).expect("span"));
    annotation.children.push(leaf("IDENTIFIER", "Deprecated", 1));
    root.children = vec![import, annotation, leaf("IDENTIFIER", "total", 2), leaf("DECIMAL_LITERAL", "42", 3)].into();
    let plain = DuplicateCodeOptions::parse("").expect("options");
    assert_eq!(tokens_of(&root, AnalysisLanguage::Java, &plain).len(), 3);
    let loose = DuplicateCodeOptions::parse("ignore-literals = true\nignore-identifiers = true\nignore-annotations = true").expect("options");
    let values: Vec<String> = tokens_of(&root, AnalysisLanguage::Java, &loose).into_iter().map(|t| t.value).collect();
    assert_eq!(values, vec!["<identifier>", "<literal>"]);
}

#[test]
fn kotlin_package_and_import_lines_are_never_tokens() {
    let mut root = SyntaxNode::leaf("kotlinFile", Span::new(1, 1, 1, 9, 0, 8).expect("span"));
    let header = |kind: &'static str| {
        let mut node = SyntaxNode::leaf(kind, Span::new(1, 1, 1, 2, 0, 1).expect("span"));
        node.children.push(leaf("Identifier", "java", 0));
        node
    };
    root.children = vec![header("packageHeader"), header("importList"), leaf("Identifier", "total", 2)].into();
    let plain = DuplicateCodeOptions::parse("").expect("options");
    assert_eq!(tokens_of(&root, AnalysisLanguage::Kotlin, &plain).len(), 1);
}

#[test]
fn compacted_files_report_their_length_and_whether_they_are_empty() {
    let compacted = compact(&files(&[("a.py", &["a", "b"]), ("b.py", &[])]));
    assert_eq!(compacted["a.py"].len(), 2);
    assert!(!compacted["a.py"].is_empty());
    assert_eq!(compacted["b.py"].len(), 0);
    assert!(compacted["b.py"].is_empty());
    assert!(Interner::default().file(&[]).is_empty());
}

/// A Python file whose tokens are `values` on one line, one per column.
fn python_file(frontend: FixedFrontend, path: &str, values: &[&str]) -> FixedFrontend {
    let leaves = values
        .iter()
        .enumerate()
        .map(|(index, value)| leaf("OP", value, index))
        .collect();
    frontend.with(path, branch("file", leaves), Vec::new())
}

fn duplicate_rule(options: &str) -> RuleDefinition {
    RuleDefinition::new(
        "ward:python/duplicate-code",
        [AnalysisLanguage::Python],
        RuleCapability::Syntax,
        AnalysisSeverity::Error,
        format!("check = \"duplicate-code\"\n{options}"),
    )
    .expect("rule")
}

#[test]
fn the_duplicate_rule_reports_each_clone_and_the_share_over_every_file_of_the_language() {
    let mut frontend = FixedFrontend::default();
    frontend = python_file(frontend, "a.py", &["x", "a", "b", "c", "d", "e"]);
    frontend = python_file(frontend, "b.py", &["y", "a", "b", "c", "d", "z"]);
    frontend = python_file(frontend, "c.py", &["p", "q", "r", "s", "t", "u"]);
    let frontend = Arc::new(frontend);
    let units = ["a.py", "b.py", "c.py"].map(|path| unit(path, AnalysisLanguage::Python, "x"));
    let rule = duplicate_rule("min-tokens = 3\nmax-duplicated-percent = 10");
    let found = engine().run_duplicates(
        &units,
        &[support(AnalysisLanguage::Python, &frontend)],
        &[rule],
    );
    let shown: Vec<_> = found
        .iter()
        .map(|f| (f.file(), f.line(), f.column(), f.message()))
        .collect();
    assert_eq!(
        shown,
        [
            (
                Some("a.py"),
                Some(1),
                Some(2),
                "duplicated code of 4 tokens, also found at 1 other place(s)"
            ),
            (
                Some("a.py"),
                Some(1),
                Some(1),
                "duplicated code covers 44% of the tokens (8 of 18), above the maximum of 10%"
            ),
        ]
    );
    let steps: Vec<_> = found[0]
        .path()
        .iter()
        .map(|step| (step.file.as_deref(), step.span.start_column(), step.message.as_str()))
        .collect();
    assert_eq!(
        steps,
        [
            (Some("a.py"), 2, "copy 1 of 2 of the duplicated code"),
            (Some("b.py"), 2, "copy 2 of 2 of the duplicated code"),
        ]
    );
}
