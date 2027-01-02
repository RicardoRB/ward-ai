//! A Kotlin file checked beside another file of its project, with the native facts of the JDK.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::finder_checks::TypedHitCheck;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

pub fn unit(path: &str, source: &str) -> SourceUnit {
    SourceUnit::new(path, AnalysisLanguage::Kotlin, source).expect("unit")
}

fn spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    out.push(node.span);
    node.children.iter().for_each(|child| spans(child, out));
}

/// What `check` reports in `source` beside the file `other`, given the facts `kinds`.
pub fn beside(check: &TypedHitCheck, source: &str, other: &str, kinds: &[FactKind]) -> Vec<RuleMatch> {
    let main = unit("Main.kt", source);
    let parsed = KotlinFrontend.parse(&main).tree;
    let trees = BTreeMap::from([
        ("Main.kt".to_owned(), parsed.clone()),
        ("Other.kt".to_owned(), KotlinFrontend.parse(&unit("Other.kt", other)).tree),
    ]);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = KotlinTypeFacts::new(library, Arc::new(JavaFrontend)).of(trees, &BTreeMap::new());
    let mut all = Vec::new();
    spans(&parsed, &mut all);
    let types: Arc<UnitTypeFacts> = facts.facts_of(&main, &all, &kinds.iter().copied().collect::<BTreeSet<_>>());
    check.matches_typed(&parsed, &main, &types)
}
