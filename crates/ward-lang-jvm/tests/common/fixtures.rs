//! Shared by the unit tests that run a typed check over a rule fixture and its type facts.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const EVERY_FACT: [FactKind; 8] = [
    FactKind::Type,
    FactKind::Shape,
    FactKind::Call,
    FactKind::Annotations,
    FactKind::Overrides,
    FactKind::Throws,
    FactKind::Constant,
    FactKind::Members,
];

fn spans_of(node: &SyntaxNode, into: &mut BTreeSet<Span>) {
    into.insert(node.span);
    node.children.iter().for_each(|child| spans_of(child, into));
}

/// The facts of `source` of the fixture of `rule`: its `types.json` when it ships one, else the
/// native facts of the JDK that runs the test, asked for every span of the tree.
pub fn facts_of(rule: &str, source: &str) -> UnitTypeFacts {
    if let Some(json) = fixture(rule, "types.json") {
        return parse_type_facts(&json).expect("facts");
    }
    native_facts_of(source)
}

/// The native facts of the JDK that runs the test for every span of `source`.
pub fn native_facts_of(source: &str) -> UnitTypeFacts {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let mut spans = BTreeSet::new();
    spans_of(&tree, &mut spans);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let trees = BTreeMap::from([(unit.path().to_owned(), tree)]);
    let answered = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new()).facts_of(
        &unit,
        &spans.into_iter().collect::<Vec<_>>(),
        &BTreeSet::from(EVERY_FACT),
    );
    (*answered).clone()
}

pub fn fixture(rule: &str, file: &str) -> Option<String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/rules/java")
        .join(rule);
    fs::read_to_string(dir.join(file)).ok()
}

/// The `line:column` of each finding of `find` on the violating fixture of `rule`, given the
/// facts of its `types.json`, or none when `with_facts` is false.
pub fn found<F>(rule: &str, with_facts: bool, find: F) -> Vec<String>
where
    F: Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let source = fixture(rule, "violating.java").expect("violating fixture");
    let facts = if with_facts {
        facts_of(rule, &source)
    } else {
        UnitTypeFacts::default()
    };
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &facts)
        .iter()
        .map(|span| format!("{}:{}", span.start_line(), span.start_column()))
        .collect()
}

/// The lines of `expected.txt` of the fixture of `rule`.
pub fn expected(rule: &str) -> Vec<String> {
    fixture(rule, "expected.txt")
        .expect("expected.txt")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Asserts that `find` reports exactly the expected positions with facts and nothing without.
pub fn assert_typed<F>(rule: &str, find: F)
where
    F: Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let mut got = found(rule, true, &find);
    got.sort();
    let mut want = expected(rule);
    want.sort();
    assert_eq!(got, want, "{rule}");
    assert!(found(rule, false, &find).is_empty(), "{rule} without facts");
}
