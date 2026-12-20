//! The refinements of the rules that suggest a standard method read the literal bounds and the shapes
//! they match (moved from unit tests, which may not reach the frontend from the domain layer).
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::fact_lints::{
    BOOL_ASSERT, CLAMP_BOUNDS, GET_THEN_CHECK, INSTANT_ELAPSED, IO_AMOUNT, PEEKABLE_BINDING, Refine, Verdict,
};

fn collect<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    node.children.iter().for_each(|child| collect(child, kind, found));
}

/// What `refine` says about each node of `kind` in `source`, in source order, with no type facts.
fn verdict(source: &str, kind: &str, refine: Refine) -> Vec<Option<Verdict>> {
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    let mut nodes = Vec::new();
    collect(&tree, kind, &mut nodes);
    let facts = UnitTypeFacts::default();
    nodes.into_iter().map(|node| refine(node, &facts)).collect()
}

/// Whether `value.max(low).min(high)` is a clamp that does not panic, as the rule reads the two bounds.
fn ordered(low: &str, high: &str) -> bool {
    let source = format!("fn f() {{ value.max({low}).min({high}); }}");
    let decided: Vec<Verdict> = verdict(&source, "expression", CLAMP_BOUNDS).into_iter().flatten().collect();
    assert_eq!(decided.len(), 1, "{low} {high}");
    decided[0] == Verdict::Accept
}

#[test]
fn a_literal_bound_is_read_with_its_sign_and_suffix() {
    assert!(ordered("10", "10") && !ordered("11", "10"));
    assert!(ordered("-5", "-5") && !ordered("-4", "-5") && ordered("-5", "-4"));
    assert!(ordered("1000", "1_000u32") && ordered("1_000u32", "1000") && !ordered("1001", "1_000u32"));
    assert!(ordered("0.5", "0.5") && !ordered("0.6", "0.5"));
    assert!(ordered("-1.5", "-1.5f64") && !ordered("-1.4", "-1.5f64") && ordered("-1.6", "-1.5f64"));
    assert!(ordered("1000.0", "1e3") && ordered("1e3", "1000.0") && !ordered("1000.1", "1e3"));
}

#[test]
fn a_bound_that_is_not_a_plain_literal_is_not_a_number() {
    for bound in ["limit", "lo + 1", "-limit", "i32::MAX", "0x10"] {
        assert!(!ordered("0", bound), "{bound}");
        assert!(!ordered(bound, "99"), "{bound}");
    }
}

#[test]
fn bounds_are_in_order_when_the_lower_is_not_above_the_upper() {
    assert!(ordered("0", "10") && ordered("4", "4") && !ordered("10", "0"));
    assert!(ordered("0.0", "1.0") && !ordered("1.0", "0.0"));
    assert!(!ordered("0", "1.0") && !ordered("0.0", "1"));
}

#[test]
fn clamp_bounds_are_checked_without_facts_and_the_other_refinements_reject_without_them() {
    let clamp = verdict("fn f() { a.max(0).min(9); b.min(0).max(9); }", "expression", CLAMP_BOUNDS);
    assert!(clamp.contains(&Some(Verdict::Accept)) && clamp.contains(&Some(Verdict::Reject)));
    let lookups = verdict("fn f() { m.get(1).is_some(); }", "expression", GET_THEN_CHECK);
    assert_eq!(lookups.into_iter().flatten().collect::<Vec<_>>(), [Verdict::Reject]);
    let asserts = verdict("fn f() { assert_eq!(a, true); }", "macroInvocationSemi", BOOL_ASSERT);
    assert_eq!(asserts, [Some(Verdict::Reject)]);
    let peekable = verdict("fn f() { let it = x.peekable(); }", "letStatement", PEEKABLE_BINDING);
    assert_eq!(peekable, [Some(Verdict::Reject)]);
    let amount = verdict("fn f() { r.read(&mut b)?; }", "expressionStatement", IO_AMOUNT);
    assert_eq!(amount, [Some(Verdict::Reject)]);
    let instant = verdict("fn f() { Instant::now() - d; }", "expression", INSTANT_ELAPSED);
    assert_eq!(instant.into_iter().flatten().collect::<Vec<_>>(), [Verdict::Reject]);
}

#[test]
fn a_node_that_is_not_the_shape_is_left_to_the_next_node_of_its_span() {
    assert_eq!(verdict("fn f() { x.is_some(); }", "expressionStatement", IO_AMOUNT), [None]);
    assert_eq!(verdict("fn f() { let a = 1; }", "letStatement", BOOL_ASSERT), [None]);
}
