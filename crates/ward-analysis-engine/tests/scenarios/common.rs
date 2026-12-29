//! Helpers shared by the scenarios: trees by hand, a frontend that returns fixed trees, a cache.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, AnalysisSeverity, FindingDetail, SourceUnit, Span,
    SyntaxNode,
};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ParseResult};
use ward_analysis_engine::application::rule::{
    CachedRun, CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine, StageInputs,
};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

/// A one-line span from column `from` to column `to`, both 1-based and inclusive.
pub fn span(line: usize, from: usize, to: usize) -> Span {
    Span::new(line, from, line, to, from - 1, to).expect("span")
}

/// A token with its text.
pub fn leaf(kind: &str, text: &str, line: usize, column: usize) -> SyntaxNode {
    let mut node = SyntaxNode::leaf(kind.to_owned(), span(line, column, column + text.chars().count() - 1));
    node.fields.insert("text", text.to_owned());
    node
}

/// A node over `children`, spanning from the first to the last of them.
pub fn branch(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
    let first = children.first().expect("a child").span;
    let last = children.last().expect("a child").span;
    let span = Span::new(
        first.start_line(),
        first.start_column(),
        last.end_line(),
        last.end_column(),
        first.start_offset(),
        last.end_offset(),
    )
    .expect("span");
    SyntaxNode {
        kind: kind.to_owned().into(),
        span,
        fields: ward_analysis_api::domain::ir::Fields::default(),
        children: children.into(),
    }
}

pub fn unit(path: &str, language: AnalysisLanguage, text: &str) -> SourceUnit {
    SourceUnit::new(path, language, text).expect("unit")
}

pub fn finding(rule: &str, file: &str, line: usize, message: &str) -> AnalysisFinding {
    let detail = FindingDetail {
        rule_id: rule.to_owned(),
        severity: AnalysisSeverity::Error,
        message: message.to_owned(),
    };
    AnalysisFinding::new(detail, Some(file.to_owned()), Some((line, 1))).expect("finding")
}

/// A frontend that returns the tree and the diagnostics it was given for a path, and counts parses.
#[derive(Default)]
pub struct FixedFrontend {
    results: Mutex<BTreeMap<String, ParseResult>>,
    parses: AtomicUsize,
}

impl FixedFrontend {
    #[must_use]
    pub fn with(self, path: &str, tree: SyntaxNode, diagnostics: Vec<AnalysisFinding>) -> Self {
        self.results
            .lock()
            .expect("lock")
            .insert(path.to_owned(), ParseResult { tree, diagnostics });
        self
    }

    pub fn parses(&self) -> usize {
        self.parses.load(Ordering::SeqCst)
    }
}

impl LanguageFrontend for FixedFrontend {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.parses.fetch_add(1, Ordering::SeqCst);
        self.results.lock().expect("lock")[unit.path()].clone()
    }
}

pub fn support(language: AnalysisLanguage, frontend: &Arc<FixedFrontend>) -> FrontendSupport {
    FrontendSupport::new(language, Arc::clone(frontend) as Arc<dyn LanguageFrontend>)
}

pub fn engine() -> RuleEngine {
    RuleEngine::new(Arc::new(
        DeclarativeRuleMatcher::new(CheckRegistry::empty()),
    ))
}

/// A `forbidden-node` rule over `kinds`; `extra` are more body lines.
pub fn forbidden(
    id: &str,
    language: AnalysisLanguage,
    kinds: &[&str],
    extra: &str,
) -> RuleDefinition {
    let list = kinds
        .iter()
        .map(|k| format!("\"{k}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let body = format!(
        "check = \"forbidden-node\"\nkinds = [{list}]\nmessage = \"found {{value}}\"\n{extra}"
    );
    RuleDefinition::new(
        id,
        [language],
        RuleCapability::Syntax,
        AnalysisSeverity::Error,
        body,
    )
    .expect("rule")
}

/// `engine.run_cached` over `units` with `cache` at `version`, with nothing read besides the units.
pub fn run_cached(engine: &RuleEngine, units: &[SourceUnit], frontends: &[FrontendSupport], rules: &[RuleDefinition], cache: &dyn AnalysisCache, version: &str) -> CachedRun {
    engine.run_cached(&StageInputs { cache, version, release: version, extra: "", units, frontends }, rules)
}

/// A cache in memory.
#[derive(Default)]
pub struct MemoryCache(Mutex<BTreeMap<String, String>>, AtomicUsize);

impl MemoryCache {
    pub fn len(&self) -> usize {
        self.0.lock().expect("lock").len()
    }

    /// Stores what `change` gives in place of each value it gives something for; how many it did.
    pub fn rewrite(&self, change: impl Fn(&str) -> Option<String>) -> usize {
        let mut values = self.0.lock().expect("lock");
        let changed = values.values_mut().filter_map(|value| change(value).map(|new| *value = new));
        changed.count()
    }

    /// How many times a value was stored, rewrites of a key included.
    pub fn writes(&self) -> usize {
        self.1.load(Ordering::SeqCst)
    }
}

impl AnalysisCache for MemoryCache {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().expect("lock").get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0
            .lock()
            .expect("lock")
            .insert(key.to_owned(), value.to_owned());
    }
}

impl MemoryCache {
    /// Replaces every stored value with text that no entry can be read from.
    pub fn corrupt_all(&self) {
        self.0
            .lock()
            .expect("lock")
            .values_mut()
            .for_each(|value| "not json".clone_into(value));
    }
}
