//! Compiles a rule whose body is a TOML description of one check.
use crate::domain::regex::Patterns;
use super::body::RuleBody;
use super::generic::{FORBIDDEN_NODE, forbidden_node};
use super::modifiers::{ModifierTables, NoModifierTables};
use super::registry::{BuiltCheck, CheckRegistry};
use crate::domain::check::{MetricCheck, ModifierTable, UnitViews, has_generated_header};
use crate::domain::rule::{
    CompiledRule, FactNeed, FileSummaries, ProjectFiles, ProjectMatch, RuleConfigurationError,
    RuleDefinition, RuleMatch, RuleMatcher,
};
use crate::domain::flow::taint::{FileSurface, ProjectShared, RoundStore};
use std::collections::BTreeMap;
use std::hash::Hasher;
use std::sync::Arc;
#[cfg(any(test, feature = "verify-shared"))]
use ward_analysis_api::domain::ir::ControlFlowGraph;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::AnalysisFailed;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The body key that leaves out files whose leading comments declare them generated.
const SKIP_GENERATED: &str = "skip-generated";

/// The body key that sets what the rule does with a match in test code: `skip` drops it, `keep`
/// (the default) reports it, labelled as test scope. The language's own `is_test_code` decides
/// what test code is, so every rule of a language shares one definition (#1349).
const TEST_CODE: &str = "test-code";

/// Reads the `test-code` key of `body` and removes it; whether matches in test code are dropped.
fn skips_test_code(body: &mut RuleBody) -> Result<bool, RuleConfigurationError> {
    match body.take_string(TEST_CODE).as_deref() {
        None | Some("keep") => Ok(false),
        Some("skip") => Ok(true),
        Some(other) => Err(RuleConfigurationError::new(format!("{TEST_CODE} must be keep or skip, not '{other}'"))),
    }
}

/// Compiles rules whose body is `check = "<name>"` and that check's parameters. The body format is
/// owned here, so the engine never reads it.
pub struct DeclarativeRuleMatcher {
    registry: CheckRegistry,
    modifiers: Arc<dyn ModifierTables>,
    /// The regexes of the rules that runs hold.
    patterns: Arc<Patterns>,
}

impl DeclarativeRuleMatcher {
    /// A matcher over the checks of `registry` and no modifier tables.
    #[must_use]
    pub fn new(registry: CheckRegistry) -> Self {
        Self::with_modifiers(registry, Arc::new(NoModifierTables))
    }

    /// A matcher that reads modifier names through `modifiers`.
    #[must_use]
    pub fn with_modifiers(registry: CheckRegistry, modifiers: Arc<dyn ModifierTables>) -> Self {
        Self {
            registry,
            modifiers,
            patterns: Arc::default(),
        }
    }

    /// A declarative body is TOML; a metric body (`measure=lines; ...`) is the format of the
    /// Python rules. A body that is neither is reported with the declarative error.
    fn build(&self, definition: &RuleDefinition, patterns: Option<&Arc<Patterns>>) -> Result<BuiltCheck, RuleConfigurationError> {
        self.declarative(definition, patterns).or_else(|declarative| {
            MetricCheck::parse(definition.body())
                .map(|check| BuiltCheck::Unit(Box::new(check)))
                .map_err(|_| declarative)
        })
    }

    fn declarative(&self, definition: &RuleDefinition, patterns: Option<&Arc<Patterns>>) -> Result<BuiltCheck, RuleConfigurationError> {
        let mut body = RuleBody::parse(definition.body())?;
        if let Some(patterns) = patterns {
            body.share(Arc::clone(patterns));
        }
        body.take_flag(SKIP_GENERATED);
        skips_test_code(&mut body)?;
        let name = body.required("check").map_err(|e| e.for_check(""))?;
        if name == FORBIDDEN_NODE {
            let table = self.table_of(definition);
            return forbidden_node(&body, table)
                .map(|check| BuiltCheck::Unit(Box::new(check)))
                .map_err(|error| error.for_check(&name));
        }
        let factory = self
            .registry
            .find(&name)
            .ok_or_else(|| RuleConfigurationError::new(format!("unknown check '{name}'")))?;
        factory
            .create_with(&body, &self.table_of(definition))
            .map_err(|error| error.for_check(&name))
    }

    /// A generic check reads modifiers through the table of the language when the rule covers one.
    fn table_of(&self, definition: &RuleDefinition) -> ModifierTable {
        match definition.languages().iter().collect::<Vec<_>>().as_slice() {
            [language] => self.modifiers.for_language(**language),
            _ => ModifierTable::none(),
        }
    }
}

impl RuleMatcher for DeclarativeRuleMatcher {
    fn compile(
        &self,
        definition: &RuleDefinition,
    ) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        self.compiled(definition, None)
    }

    fn compile_held(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        self.compiled(definition, Some(&self.patterns))
    }
}

impl DeclarativeRuleMatcher {
    fn compiled(&self, definition: &RuleDefinition, patterns: Option<&Arc<Patterns>>) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        let check = self
            .build(definition, patterns)
            .map_err(|error| AnalysisFailed::new(error.to_string()))?;
        let skip_generated = RuleBody::parse(definition.body())
            .is_ok_and(|mut body| body.take_flag(SKIP_GENERATED));
        let skip_test_code = RuleBody::parse(definition.body()).is_ok_and(|mut body| skips_test_code(&mut body).unwrap_or(false));
        Ok(Box::new(CheckedRule {
            definition: definition.clone(),
            check,
            skip_generated,
            skip_test_code,
        }))
    }
}

/// A rule whose matches come from one check.
struct CheckedRule {
    definition: RuleDefinition,
    check: BuiltCheck,
    skip_generated: bool,
    skip_test_code: bool,
}

impl CheckedRule {
    /// Whether the rule leaves `unit` out because it declares itself generated.
    fn skips(&self, unit: &SourceUnit) -> bool {
        self.skip_generated && has_generated_header(unit.text())
    }
}

impl CompiledRule for CheckedRule {
    fn definition(&self) -> &RuleDefinition {
        &self.definition
    }

    fn matches(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Ok(match &self.check {
            BuiltCheck::Unit(_) if self.skips(unit) => Vec::new(),
            BuiltCheck::Unit(check) => check.matches(root, unit),
            BuiltCheck::Project(_) => Vec::new(),
        })
    }

    fn skips_test_code(&self) -> bool {
        self.skip_test_code
    }

    fn needs(&self) -> FactNeed {
        match &self.check {
            BuiltCheck::Unit(check) => check.needs(),
            BuiltCheck::Project(_) => FactNeed::none(),
        }
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Ok(match &self.check {
            BuiltCheck::Unit(_) if self.skips(unit) => Vec::new(),
            BuiltCheck::Unit(check) => check.matches_typed(root, unit, types),
            BuiltCheck::Project(_) => Vec::new(),
        })
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Ok(match &self.check {
            BuiltCheck::Unit(_) if self.skips(unit) => Vec::new(),
            BuiltCheck::Unit(check) => check.matches_viewed(root, unit, views),
            BuiltCheck::Project(_) => Vec::new(),
        })
    }

    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        types: &UnitTypeFacts,
        views: &UnitViews,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Ok(match &self.check {
            BuiltCheck::Unit(_) if self.skips(unit) => Vec::new(),
            BuiltCheck::Unit(check) => check.matches_typed_viewed(root, unit, types, views),
            BuiltCheck::Project(_) => Vec::new(),
        })
    }

    fn prepare_project(&self, shared: &ProjectShared, rounds: Option<&RoundStore<'_>>) {
        if let BuiltCheck::Unit(check) = &self.check {
            check.prepare_project(shared, rounds);
        }
    }

    #[cfg(any(test, feature = "verify-shared"))]
    fn assert_project_pass(&self, full: &[ControlFlowGraph]) {
        let BuiltCheck::Unit(check) = &self.check else { return };
        let difference = check.project_difference(full);
        assert!(difference.is_none(), "the project pass of rule {} over slim graphs differs from that over full graphs: {difference:?}", self.definition().id());
    }

    fn write_surface(&self, surface: &FileSurface<'_>, hasher: &mut dyn Hasher) {
        if let BuiltCheck::Unit(check) = &self.check {
            check.write_surface(surface, hasher);
        }
    }

    fn write_reads(&self, surface: &FileSurface<'_>, hasher: &mut dyn Hasher) -> bool {
        match &self.check {
            BuiltCheck::Unit(check) => check.write_reads(surface, hasher),
            BuiltCheck::Project(_) => false,
        }
    }

    fn is_project(&self) -> bool {
        matches!(self.check, BuiltCheck::Project(_))
    }

    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        match &self.check {
            BuiltCheck::Project(check) => check.project(trees),
            BuiltCheck::Unit(_) => Vec::new(),
        }
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        match &self.check {
            BuiltCheck::Project(check) => check.project_with_files(trees, files),
            BuiltCheck::Unit(_) => Vec::new(),
        }
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        match &self.check {
            BuiltCheck::Project(check) => check.summaries(),
            BuiltCheck::Unit(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::check::{ProjectCheck, RuleCheck};
    use crate::domain::rule::RuleCapability;
    use std::collections::BTreeMap;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, Span};

    /// Matches once on the tree alone and twice when it is given the views too.
    struct Viewing;

    impl RuleCheck for Viewing {
        fn matches(&self, root: &SyntaxNode, _: &SourceUnit) -> Vec<RuleMatch> {
            vec![RuleMatch::at(root.span, "alone".to_owned())]
        }

        fn matches_typed_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, _: &UnitTypeFacts, _: &UnitViews) -> Vec<RuleMatch> {
            [self.matches(root, unit), self.matches(root, unit)].concat()
        }
    }

    struct Silent;

    impl ProjectCheck for Silent {
        fn project(&self, _: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
            Vec::new()
        }
    }

    /// How many matches the typed and viewed run of `check` gives on a file holding `text`.
    fn viewed(check: BuiltCheck, skip_generated: bool, text: &str) -> usize {
        let definition = RuleDefinition::new("ward:java/x", [AnalysisLanguage::Java], RuleCapability::Types, AnalysisSeverity::Error, "").expect("rule");
        let rule = CheckedRule { definition, check, skip_generated, skip_test_code: false };
        let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
        let root = SyntaxNode::leaf("x", Span::new(1, 1, 1, 2, 0, 1).expect("span"));
        let views = UnitViews::default();
        rule.matches_typed_viewed(&root, &unit, &UnitTypeFacts::default(), &views).expect("matches").len()
    }

    #[test]
    fn a_rule_gives_its_check_the_views_of_the_unit_unless_it_leaves_the_unit_out() {
        let generated = "// Code generated by a tool. DO NOT EDIT.\n";
        assert_eq!(viewed(BuiltCheck::Unit(Box::new(Viewing)), true, "class A {}"), 2);
        assert_eq!(viewed(BuiltCheck::Unit(Box::new(Viewing)), true, generated), 0);
        assert_eq!(viewed(BuiltCheck::Unit(Box::new(Viewing)), false, generated), 2);
        assert_eq!(viewed(BuiltCheck::Project(Box::new(Silent)), false, "class A {}"), 0);
    }
}
