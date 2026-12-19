//! The architecture rules of a check: its `layers`, `cycles` and `independence` tables and the
//! rules of the architecture file.
use super::AnalysisGate;
use crate::application::analysis::ArchitectureFile;
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity};
use ward_analysis_engine::application::rule::{architecture, CYCLES, INDEPENDENCE, LAYERS};
use ward_analysis_engine::domain::rule::architecture::{self as general, ArchitectureRule, ConstraintKind};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

impl AnalysisGate {
    /// The rules of the check's `layers`, `cycles` and `independence` tables, as 0.12.x builds them.
    pub(super) fn architecture_rules(&self) -> Vec<RuleDefinition> {
        let settings = &self.settings;
        let rule = |id: &str, body: String| RuleDefinition::new(id, ENGINE_LANGUAGES, RuleCapability::Scopes, AnalysisSeverity::Error, body);
        let mut rules = Vec::new();
        if !settings.layers.is_empty() {
            log::debug!("event=architecture-boundaries count={}", settings.layers.len());
            rules.push(rule(LAYERS, architecture::layers_body(&settings.layers)));
        }
        if !settings.cycle_roots.is_empty() {
            rules.push(rule(CYCLES, settings.cycle_roots.join(",")));
        }
        if !settings.independence.is_empty() {
            rules.push(rule(INDEPENDENCE, architecture::tables_body(&settings.independence)));
        }
        rules.into_iter().filter_map(Result::ok).collect()
    }
}

/// One rule per family of the architecture file's rules (dependencies, naming, location), as
/// 0.12.x's `ArchitectureRun.definitions` builds them.
pub(super) fn general_rules(architecture: &ArchitectureFile) -> Vec<RuleDefinition> {
    if !architecture.rules.is_empty() {
        log::debug!("event=architecture-rules file={} rules={}", architecture.name, architecture.rules.len());
    }
    [general::DEPENDENCIES, general::NAMING, general::LOCATION, general::UNIQUENESS]
        .into_iter()
        .filter_map(|id| {
            let own: Vec<ArchitectureRule> = architecture.rules.iter().filter(|rule| ConstraintKind::rule_id(rule.kind) == id).cloned().collect();
            (!own.is_empty()).then(|| RuleDefinition::new(id, ENGINE_LANGUAGES, RuleCapability::Scopes, AnalysisSeverity::Error, general::encode(&own)).ok())?
        })
        .collect()
}

const ENGINE_LANGUAGES: [AnalysisLanguage; 8] = [AnalysisLanguage::Java, AnalysisLanguage::Python, AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript, AnalysisLanguage::Swift, AnalysisLanguage::CSharp, AnalysisLanguage::Kotlin, AnalysisLanguage::Rust];
