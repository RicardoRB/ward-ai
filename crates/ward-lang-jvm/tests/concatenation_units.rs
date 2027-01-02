//! `concatenation-in-append` where the facts name the called method but not the type of the `+`,
//! which the native facts do not give: only a `+` with a string literal side is then reported.
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::{CallTarget, SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::strings::concatenation_in_append::concatenation_in_append;

const BUILDER: &str = "java.lang.StringBuilder";

/// How many findings the call `call` of `source` gives, with a target and no types.
fn findings(source: &str, call: &str) -> usize {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree: SyntaxNode = JavaFrontend.parse(&unit).tree;
    let target = CallTarget {
        declaring_type: Some(TypeRef {
            name: BUILDER.to_owned(),
            arguments: Vec::new(),
            array_depth: 0,
            primitive: false,
        }),
        name: "append".to_owned(),
        ..CallTarget::default()
    };
    let facts: BTreeMap<String, SpanFacts> = visits(&tree, &|kind| kind == "expression")
        .into_iter()
        .filter(|visit| text(visit.node) == call)
        .map(|visit| {
            let known = SpanFacts {
                call: Some(Box::new(target.clone())),
                ..SpanFacts::default()
            };
            (UnitTypeFacts::key(&visit.node.span), known)
        })
        .collect();
    assert_eq!(facts.len(), 1, "{call}");
    let find = concatenation_in_append(
        BTreeSet::from([BUILDER.to_owned()]),
        BTreeSet::from(["append".to_owned()]),
    );
    find(&tree, &UnitTypeFacts::new(facts)).len()
}

#[test]
fn an_unknown_type_is_a_string_only_with_a_literal_side() {
    let literal = r#"class A { void m() { sb.append("a" + missing); } }"#;
    assert_eq!(findings(literal, r#"sb.append("a"+missing)"#), 1);
    let names = "class A { void m() { sb.append(first + second); } }";
    assert_eq!(findings(names, "sb.append(first+second)"), 0);
}
