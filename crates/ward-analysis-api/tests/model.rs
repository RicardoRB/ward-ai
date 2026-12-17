//! The rules of the small value types, and the types that have behaviour of their own.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptionType, FormatOptions, FormatResult,
};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, AnalysisSeverity, BasicBlock, Confidence, ControlFlowBuilder,
    ControlFlowGraph, FindingDetail, FlowEdge, FlowEdgeKind, SourceUnit, Span, SyntaxNode,
    TextFile,
};
use ward_analysis_api::domain::types::{
    ConstantValue, FactKind, Nullness, SpanFacts, TypeComponent, TypeRef, UnitTypeFacts,
    nullness_of,
};

fn span() -> Span {
    Span::new(1, 1, 1, 2, 0, 1).unwrap()
}

#[test]
fn paths_with_backslashes_are_refused() {
    assert!(SourceUnit::new("a\\b.py", AnalysisLanguage::Python, "").is_err());
    let unit = SourceUnit::new("a/b.py", AnalysisLanguage::Python, "x").unwrap();
    assert_eq!((unit.path(), unit.language(), unit.text()), ("a/b.py", AnalysisLanguage::Python, "x"));
    assert!(TextFile::new("a\\b", "x").is_err());
}

#[test]
fn text_file_lowercases_ascii_only_and_checks_the_length() {
    let file = TextFile::new("a.txt", "AbÇ").unwrap();
    assert_eq!(file.lower(), "abÇ");
    assert!(file.has_path());
    assert!(!TextFile::new(TextFile::NO_PATH, "x").unwrap().has_path());
    assert!(TextFile::with_lower("a", "abc", "ab").is_err());
    assert_eq!((file.path(), file.text()), ("a.txt", "AbÇ"));
}

#[test]
fn findings_need_a_one_based_position_and_keep_their_parts() {
    let detail = || FindingDetail {
        rule_id: "r".into(),
        severity: AnalysisSeverity::Note,
        message: "m".into(),
    };
    assert!(AnalysisFinding::new(detail(), None, Some((0, 1))).is_err());
    assert!(AnalysisFinding::new(detail(), None, Some((1, 0))).is_err());
    let finding = AnalysisFinding::new(detail(), Some("f".into()), Some((2, 3)))
        .unwrap()
        .with_help_uri("u")
        .with_flow(Vec::new(), Some(Confidence::Possible), vec!["a".into()]);
    assert_eq!((finding.rule_id(), finding.message(), finding.file()), ("r", "m", Some("f")));
    assert_eq!((finding.line(), finding.column(), finding.help_uri()), (Some(2), Some(3), Some("u")));
    assert_eq!(finding.severity(), AnalysisSeverity::Note);
    assert_eq!(finding.confidence(), Some(Confidence::Possible));
    assert_eq!((finding.assumptions(), finding.path().len()), (&["a".to_owned()][..], 0));
}

#[test]
fn confidence_keys_round_trip() {
    for confidence in [Confidence::Proven, Confidence::Possible] {
        assert_eq!(Confidence::by_key(confidence.key()), Some(confidence));
    }
    assert_eq!(Confidence::by_key("sure"), None);
}

#[test]
fn a_graph_needs_two_distinct_blocks_at_their_own_index() {
    let blocks = || vec![BasicBlock::plain(0, vec![], vec![]), BasicBlock::plain(1, vec![], vec![])];
    assert!(ControlFlowGraph::new("m", span(), blocks(), 0, 1).is_ok());
    assert!(ControlFlowGraph::new("m", span(), blocks(), 1, 1).is_err());
    assert!(ControlFlowGraph::new("m", span(), blocks(), 0, 2).is_err());
    let misnumbered = vec![BasicBlock::plain(0, vec![], vec![]), BasicBlock::plain(5, vec![], vec![])];
    assert!(ControlFlowGraph::new("m", span(), misnumbered, 0, 1).is_err());
    let graph = ControlFlowGraph::new("m", span(), blocks(), 0, 1).unwrap();
    assert_eq!((graph.body(), graph.entry(), graph.exit(), graph.blocks().len()), ("m", 0, 1, 2));
    assert_eq!(graph.span(), span());
}

#[test]
fn branch_adds_true_and_false_edges_and_edges_are_not_repeated() {
    let mut builder = ControlFlowBuilder::new();
    let (yes, no) = (builder.new_block(), builder.new_block());
    builder.add(SyntaxNode::leaf("condition", span()), false);
    builder.branch(yes, no);
    builder.edge(0, yes, FlowEdgeKind::True);
    let graph = builder.build("m", span()).unwrap();
    let successors = &graph.blocks()[0].successors;
    assert!(successors.contains(&FlowEdge { target: yes, kind: FlowEdgeKind::True }));
    assert_eq!(successors.iter().filter(|edge| edge.target == yes).count(), 1);
}

#[test]
fn yield_outside_a_switch_is_an_error() {
    let mut builder = ControlFlowBuilder::new();
    let error = builder.jumps().yield_to().unwrap_err();
    assert_eq!(error.to_string(), "yield outside a switch expression");
}

#[test]
fn a_catch_has_no_handler_of_its_own_without_a_finally() {
    let mut builder = ControlFlowBuilder::new();
    builder.tries().push_try(true, false);
    builder.tries().end_try_body();
    builder.tries().begin_catch();
    let catch_block = builder.current();
    builder.add(SyntaxNode::leaf("call", span()), true);
    builder.tries().end_catch();
    builder.tries().begin_finally();
    builder.tries().pop_try();
    let graph = builder.build("m", span()).unwrap();
    assert!(
        graph.blocks()[catch_block]
            .successors
            .iter()
            .all(|edge| edge.kind != FlowEdgeKind::Exception)
    );
}

#[test]
fn nullness_takes_the_own_annotation_before_the_scope() {
    let own = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(nullness_of(&own(&["org.jspecify.annotations.Nullable"]), &own(&[])), Nullness::Nullable);
    assert_eq!(nullness_of(&own(&["dev.ward.kotlin.NonNull"]), &own(&[])), Nullness::NonNull);
    let scope = own(&["org.springframework.lang.NonNullApi"]);
    assert_eq!(nullness_of(&own(&["x.Other"]), &scope), Nullness::NonNull);
    assert_eq!(
        nullness_of(&own(&["javax.annotation.CheckForNull"]), &scope),
        Nullness::Nullable
    );
    assert_eq!(nullness_of(&[], &own(&["org.jspecify.annotations.NullUnmarked"])), Nullness::Unknown);
    assert_eq!(nullness_of(&own(&["x"]), &own(&["y"])), Nullness::Unknown);
}

#[test]
fn type_facts_are_found_by_exact_span_then_by_start() {
    let exact = Span::new(1, 2, 1, 5, 1, 4).unwrap();
    let other_end = Span::new(1, 2, 1, 9, 1, 8).unwrap();
    let int = TypeRef::of("int").unwrap();
    let text = TypeRef::of("java.lang.String").unwrap();
    let facts = BTreeMap::from([
        (UnitTypeFacts::key(&exact), SpanFacts { ty: Some(int.clone()), ..SpanFacts::default() }),
        (
            UnitTypeFacts::start_key(&exact),
            SpanFacts {
                ty: Some(text.clone()),
                constant: Some(ConstantValue::Long(1)),
                annotations: vec!["org.jetbrains.annotations.NotNull".into()],
                ..SpanFacts::default()
            },
        ),
    ]);
    let unit = UnitTypeFacts::new(facts);
    assert_eq!(unit.type_of(&exact), Some(&int));
    assert_eq!(unit.type_of(&other_end), Some(&text));
    assert_eq!(unit.constant(&other_end), Some(&ConstantValue::Long(1)));
    assert_eq!(unit.nullness(&other_end), Nullness::NonNull);
    let nowhere = Span::new(9, 9, 9, 9, 0, 0).unwrap();
    assert_eq!(unit.type_of(&nowhere), None);
    assert!(unit.shape_of(&nowhere).is_none() && unit.call_target(&nowhere).is_none());
    assert!(unit.members_of(&nowhere).is_none());
    assert_eq!(unit.nullness(&nowhere), Nullness::Unknown);
}

#[test]
fn type_references_need_a_name() {
    assert!(TypeRef::of("  ").is_err());
    let mut array = TypeRef::of("int").unwrap();
    array.array_depth = 2;
    assert_eq!(array.display(), "int[][]");
    assert!(!TypeComponent::default().known());
    assert!(BTreeSet::from([FactKind::Type]).contains(&FactKind::Type));
}

#[test]
fn format_options_check_their_default_and_their_values() {
    assert!(FormatOption::new("width", FormatOptionType::Integer, "wide", vec![]).is_err());
    assert!(FormatOption::new("mode", FormatOptionType::Text, "c", vec!["a".into(), "b".into()]).is_err());
    let width = FormatOption::new("width", FormatOptionType::Integer, "100", vec![]).unwrap();
    assert!(width.accepts("-5") && !width.accepts("1.5"));
    let flag = FormatOption::new("tabs", FormatOptionType::Boolean, "false", vec![]).unwrap();
    assert!(flag.accepts("true") && !flag.accepts("yes"));
    let mode = FormatOption::new("mode", FormatOptionType::Text, "a", vec!["a".into(), "b".into()]).unwrap();
    assert!(mode.accepts("b") && !mode.accepts("c"));
    assert_eq!((mode.key(), mode.default_value(), mode.allowed_values().len()), ("mode", "a", 2));
    assert_eq!(mode.option_type(), FormatOptionType::Text);
    let options = FormatOptions::defaults(&[width, flag]);
    assert_eq!(options.integer("width").unwrap(), 100);
    assert_eq!(options.get("tabs").unwrap(), "false");
    assert!(options.get("missing").is_err());
    assert!(options.integer("tabs").is_err());
    assert_eq!(FormatResult::Unchanged, FormatResult::Unchanged);
}

#[test]
fn certainty_defaults_to_high_and_its_keys_round_trip() {
    use ward_analysis_api::domain::ir::Certainty;
    let detail = FindingDetail { rule_id: "ward:x/y".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
    let finding = AnalysisFinding::new(detail, None, None).expect("finding");
    assert_eq!(finding.certainty(), Certainty::High);
    assert_eq!(finding.with_certainty(Certainty::Low).certainty(), Certainty::Low);
    for certainty in [Certainty::High, Certainty::Low] {
        assert_eq!(Certainty::by_key(certainty.key()), Some(certainty));
    }
    assert_eq!(Certainty::by_key("medium"), None);
}
