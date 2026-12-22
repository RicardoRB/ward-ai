//! What the engine asks of the `manual-clamp` and `zombie-processes` checks (#1327, #1329): the node
//! kinds, the run without compiler facts, the message and the certainty.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::fact_lints::{known_clamp, zombie_processes};

/// A shape check of one kind that reports every node of it with low certainty.
struct Every(&'static str);

fn walk(node: &SyntaxNode, kind: &str, found: &mut Vec<RuleMatch>) {
    if node.kind == kind {
        found.push(RuleMatch::at(node.span, "m").with_certainty(Certainty::Low));
    }
    node.children.iter().for_each(|child| walk(child, kind, found));
}

impl RuleCheck for Every {
    fn node_kinds(&self) -> BTreeSet<String> {
        BTreeSet::from([self.0.to_owned()])
    }

    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        walk(root, self.0, &mut found);
        found
    }
}

fn untyped(check: &dyn RuleCheck, source: &str) -> Vec<RuleMatch> {
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).expect("unit");
    check.matches(&RustFrontend.parse(&unit).tree, &unit)
}

#[test]
fn a_clamp_of_literal_bounds_is_certain_and_only_float_bounds_speak_of_nan() {
    let check = known_clamp(Box::new(Every("expression")));
    let whole = untyped(&*check, "fn f(x: i32) -> i32 { x.max(1).min(9) }");
    assert_eq!(whole.iter().map(|found| (found.message.as_str(), found.certainty)).collect::<Vec<_>>(), [("m", Certainty::High)]);
    let float = untyped(&*check, "fn f(x: f64) -> f64 { x.max(1.0).min(9.0) }");
    assert_eq!(float.len(), 1);
    assert!(float[0].message.starts_with("m, which keeps a NaN value"), "{}", float[0].message);
}

#[test]
fn a_child_dropped_in_a_nested_function_is_reported_once_and_without_facts() {
    let check = zombie_processes(Box::new(Every("letStatement")), "m".to_owned());
    assert_eq!(check.node_kinds(), BTreeSet::from(["letStatement".to_owned()]));
    let source = "fn outer() {\n    fn inner() {\n        std::process::Command::new(\"z\").spawn();\n    }\n}\n";
    let lines: Vec<_> = untyped(&*check, source).iter().filter_map(|found| found.span.map(|span| span.start_line())).collect();
    assert_eq!(lines, [3]);
}

/// The lines `zombie-processes` reports in the body of one function, with no compiler facts and over a
/// shape check of `kind`.
fn dropped(kind: &'static str, body: &str) -> Vec<usize> {
    let check = zombie_processes(Box::new(Every(kind)), "m".to_owned());
    let source = format!("fn f() {{\n{body}\n}}\n");
    untyped(&*check, &source).iter().filter_map(|found| found.span.map(|span| span.start_line())).collect()
}

#[test]
fn without_facts_a_command_made_in_the_function_is_followed_to_its_spawn() {
    let made = "let mut c = Command::new(\"z\");";
    assert_eq!(dropped("none", &format!("{made}\nc.arg(\"a\");\nc.spawn();")), [4]);
    assert_eq!(dropped("none", &format!("{made}\nc.kill_on_drop(false);\nc.spawn();")), [4]);
    assert!(dropped("none", &format!("{made}\nc.kill_on_drop(true);\nc.spawn();")).is_empty(), "killed on drop");
    assert!(dropped("none", &format!("{made}\nconfigure(&mut c);\nc.spawn();")).is_empty(), "handed out");
    assert!(dropped("none", "let c = build();\nc.spawn();").is_empty(), "not made here");
    assert!(dropped("none", "let other = Command::new(\"z\");\nc.spawn();").is_empty(), "another name is made here");
}

#[test]
fn a_statement_that_binds_a_struct_built_with_a_question_mark_binds_no_child() {
    assert!(dropped("letStatement", "let h = Holder { c: Command::new(\"z\") }?;").is_empty());
    assert_eq!(dropped("letStatement", "let h = Command::new(\"z\")?;"), [2], "the shape check decides what is no struct");
}
