//! Direct cases of the checks that read the control-flow graphs of a unit.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_analysis_engine::domain::check::{FlowView, RuleCheck, UnitViews};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::control_flow::non_terminating_loop::NonTerminatingLoopCheck;
use ward_lang_jvm::domain::flow::JavaControlFlow;

fn loop_lines(body: &str) -> Vec<usize> {
    let text = format!("class A {{\n{body}\n}}\n");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let views = UnitViews {
        types: None,
        scopes: None,
        flow: Some(FlowView {
            graphs: JavaControlFlow.lower(&unit, &tree).graphs,
            related: Default::default(),
            files: Default::default(),
            taint: std::sync::Arc::default(),
        }),
        ..UnitViews::default()
    };
    let check = NonTerminatingLoopCheck::new("trapped".to_owned());
    assert!(check.matches(&tree, &unit).is_empty());
    check
        .matches_viewed(&tree, &unit, &views)
        .iter()
        .filter_map(|hit| hit.span.map(|span| span.start_line()))
        .collect()
}

#[test]
fn a_loop_with_no_way_out_is_reported_at_its_head() {
    assert_eq!(
        loop_lines("void f() {\nwhile (true) {\nint a = 1;\n}\n}"),
        vec![3]
    );
    // An empty loop head has no node, so the first node of the body is the place.
    assert_eq!(
        loop_lines("void f() {\nfor (;;) {\nint a = 1;\n}\n}"),
        vec![4]
    );
}

#[test]
fn a_loop_that_can_leave_or_calls_something_is_not_reported() {
    assert!(loop_lines("void f(boolean b) {\nwhile (b) {\nint a = 1;\n}\n}").is_empty());
    assert!(loop_lines("void f() {\nwhile (true) {\nif (g()) break;\n}\n}").is_empty());
    assert!(loop_lines("void f() {\nwhile (true) {\nreturn;\n}\n}").is_empty());
    assert!(loop_lines("void f() {\nwhile (true) {\ng();\n}\n}").is_empty());
    assert!(loop_lines("void f() {\nwhile (true) {\nnew Object();\n}\n}").is_empty());
}

#[test]
fn a_unit_without_graphs_is_not_reported() {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, "class A {}").expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let check = NonTerminatingLoopCheck::new("trapped".to_owned());
    assert!(
        check
            .matches_viewed(&tree, &unit, &UnitViews::default())
            .is_empty()
    );
}
