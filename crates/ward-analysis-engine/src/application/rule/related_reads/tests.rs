//! #1431: the comparison of the reads with the key is not vacuous. Checks added here on purpose
//! read of a related file what no key holds, and each read fails by name.

use crate::application::rule::related::tests::{DeclaresItsFile, Edges, Words};
use crate::application::rule::{FrontendSupport, ObservedRead, RuleEngine};
use crate::domain::rule::{CompiledRule, RuleCapability, RuleDefinition, RuleMatch, RuleMatcher, RuleRunResult};
use crate::domain::views::UnitViews;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, AnalysisSeverity, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisFailed, DependencySupport, LanguageFrontend, ParseResult, ScopeAnalysis};
use ward_analysis_api::domain::scope::UnitScopes;

fn span(at: usize) -> Span {
    Span::new(1, at + 1, 1, at + 2, at, at + 1).expect("span")
}

/// A program of one leaf.
struct Leaf;

impl LanguageFrontend for Leaf {
    fn parse(&self, _: &SourceUnit) -> ParseResult {
        let mut tree = SyntaxNode::leaf("program", span(0));
        tree.children = vec![SyntaxNode::leaf("name", span(3))].into();
        ParseResult { tree, diagnostics: Vec::new() }
    }
}

/// Scopes that know the classes of the project, as no TypeScript analysis does.
struct ProjectWide;

impl ScopeAnalysis for ProjectWide {
    fn analyze(&self, _: &SourceUnit, _: &SyntaxNode) -> Arc<UnitScopes> {
        Arc::new(UnitScopes::new(Vec::new(), Vec::new()))
    }

    fn builtins(&self, _: &BTreeSet<String>) -> BTreeSet<String> {
        BTreeSet::new()
    }

    fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([("A".to_owned(), vec!["B".to_owned()])])
    }

    fn project_modules(&self) -> BTreeMap<String, BTreeSet<String>> {
        BTreeMap::from([(String::new(), BTreeSet::from(["b".to_owned()]))])
    }
}

/// A rule whose body says what it reads of the files around its unit.
struct Reading(RuleDefinition);

impl Reading {
    fn read(&self, views: &UnitViews) -> Option<String> {
        let flow = views.flow.as_ref()?;
        let files = &flow.files;
        // `b.ts` imports nothing.
        if files.is_empty() {
            return None;
        }
        let name_of = || TreeRead(files.tree(0).children.iter().next().map_or(0, |name| name.span.start_offset()));
        match self.0.body() {
            "paths" => Some(files.paths().collect()),
            "declared" => Some(files.declared_names(0).into_iter().collect()),
            "text" => files.units().next().map(|unit| unit.text().to_owned()),
            "tree" => Some(views.work.once(name_of).0.min(0).to_string()),
            "places" => Some(files.tree(0).span.start_offset().to_string()),
            // What the check of `tree` computed from the tree, read without asking for it.
            "shared" => Some(views.work.once(name_of).0.to_string()),
            "graphs" => Some(flow.related.iter().count().to_string()),
            "bases" => views.scopes.as_ref().map(|scopes| scopes.project_class_bases().len().to_string()),
            "modules" => views.scopes.as_ref().map(|scopes| scopes.project_modules().len().to_string()),
            _ => None,
        }
    }
}

struct TreeRead(usize);

impl CompiledRule for Reading {
    fn definition(&self) -> &RuleDefinition {
        &self.0
    }

    fn matches(&self, _: &SyntaxNode, _: &SourceUnit) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Ok(Vec::new())
    }

    fn matches_viewed(&self, _: &SyntaxNode, _: &SourceUnit, views: &UnitViews) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Ok(self.read(views).map(|read| RuleMatch::at(span(0), format!("read {read}"))).into_iter().collect())
    }
}

struct Matcher;

impl RuleMatcher for Matcher {
    fn compile(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        Ok(Box::new(Reading(definition.clone())))
    }
}

/// Runs the checks of `bodies` over `a.ts`, which imports `b.ts`; the run and the reads it noted.
fn run(capability: RuleCapability, bodies: &[&str]) -> (RuleRunResult, Vec<ObservedRead>) {
    let language = AnalysisLanguage::TypeScript;
    let reads = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&reads);
    let dependencies = DependencySupport { language, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(vec![("a.ts", "b.ts")])) };
    let engine = RuleEngine::new(Arc::new(Matcher))
        .with_dependencies(vec![dependencies])
        .watching_related_reads(Arc::new(move |read: &ObservedRead| noted.lock().expect("reads").push(read.clone())));
    let frontend = FrontendSupport::new(language, Arc::new(Leaf)).with_flow(Arc::new(Words)).with_scopes(Arc::new(ProjectWide)).with_capabilities([RuleCapability::Scopes, RuleCapability::Cfg, RuleCapability::Taint]);
    let units = [("a.ts", "main run"), ("b.ts", "run load")].map(|(path, text)| SourceUnit::new(path, language, text).expect("unit"));
    let rule = |capability, body: &str| RuleDefinition::new(&format!("ward:typescript/{body}"), [language], capability, AnalysisSeverity::Error, body).expect("rule");
    let mut rules: Vec<RuleDefinition> = bodies.iter().map(|body| rule(capability, body)).collect();
    // The engine reads the related files for a taint rule, as a run of the bundled rules has.
    if capability != RuleCapability::Taint {
        rules.push(rule(RuleCapability::Taint, "paths"));
    }
    let result = engine.run(&units, &[frontend], &rules);
    let reads = reads.lock().expect("reads").clone();
    (result, reads)
}

#[test]
fn what_the_key_holds_is_read_and_noted_by_check_unit_file_and_item() {
    let (result, reads) = run(RuleCapability::Taint, &["paths", "declared", "tree", "graphs"]);
    let messages: Vec<&str> = result.findings().iter().filter(|finding| finding.file() == Some("a.ts")).map(AnalysisFinding::message).collect();
    assert_eq!(messages.len(), 4, "{messages:?}");
    let noted: Vec<(&str, &str, &str, &str)> = reads.iter().map(|read| (read.check.as_str(), read.unit.as_str(), read.file.as_str(), read.item)).collect();
    assert_eq!(
        noted,
        [
            ("ward:typescript/paths", "a.ts", "b.ts", "path"),
            ("ward:typescript/declared", "a.ts", "b.ts", "declared names"),
            ("ward:typescript/tree", "a.ts", "b.ts", "syntax tree"),
            ("ward:typescript/graphs", "a.ts", "", "control-flow graphs"),
        ]
    );
}

#[test]
#[should_panic(expected = "related reads: check ward:typescript/text of a.ts read the text of the related file b.ts, which the key of a.ts does not hold")]
fn a_check_that_reads_the_text_of_a_related_file_fails_by_name() {
    let _ = run(RuleCapability::Taint, &["text"]);
}

#[test]
#[should_panic(expected = "related reads: check ward:typescript/places of a.ts read the places of the nodes of a related file (b.ts)")]
fn a_check_that_reads_where_a_node_of_a_related_tree_is_fails_by_name() {
    let _ = run(RuleCapability::Taint, &["places"]);
}

#[test]
#[should_panic(expected = "related reads: check ward:typescript/shared of a.ts read the places of the nodes of a related file (b.ts)")]
fn a_check_that_reads_places_through_the_work_of_another_check_fails_by_name() {
    let _ = run(RuleCapability::Taint, &["tree", "shared"]);
}

#[test]
#[should_panic(expected = "related reads: check ward:typescript/graphs of a.ts read the control-flow graphs of the project")]
fn a_check_of_no_taint_rule_that_reads_related_graphs_fails_by_name() {
    let _ = run(RuleCapability::Cfg, &["graphs"]);
}

#[test]
#[should_panic(expected = "related reads: check ward:typescript/bases of a.ts read the class bases of the project")]
fn a_typescript_check_that_reads_the_class_bases_of_the_project_fails_by_name() {
    let _ = run(RuleCapability::Scopes, &["bases"]);
}

#[test]
#[should_panic(expected = "related reads: check ward:typescript/modules of a.ts read the module names of the project")]
fn a_typescript_check_that_reads_the_module_names_of_the_project_fails_by_name() {
    let _ = run(RuleCapability::Scopes, &["modules"]);
}
