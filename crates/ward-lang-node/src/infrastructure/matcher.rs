//! Sends each rule to its matcher, as 0.12.x's `LanguageRuleMatcher` does: a rule of TypeScript or
//! JavaScript only goes first to the structural matcher, which reads the metric from the id after
//! its slash and the limit from the body; a rule it cannot build goes to the shared matcher.

use crate::domain::structural::{Metric, Structural, naming};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::AnalysisFailed;
use ward_analysis_engine::domain::rule::{CompiledRule, RuleDefinition, RuleMatch, RuleMatcher};

const UNUSED_ASSIGNMENT: &str = "check = \"unused-assignment\"\nmessage = \"the value assigned to '{value}' is never read\"\n";

/// The structural matcher of TypeScript and JavaScript in front of the shared one.
pub struct NodeRuleMatcher {
    shared: Arc<dyn RuleMatcher>,
}

impl NodeRuleMatcher {
    /// The matcher that falls back to `shared`.
    #[must_use]
    pub fn new(shared: Arc<dyn RuleMatcher>) -> Self {
        Self { shared }
    }

    fn structural(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        let metric = definition.id().split_once('/').map_or("", |(_, name)| name);
        match metric {
            "naming" => {
                require_empty(definition)?;
                Ok(Box::new(StructuralRule { definition: definition.clone(), kind: Kind::Naming }))
            }
            "unused-assignment" => {
                require_empty(definition)?;
                self.shared.compile(&definition.clone().with_body(UNUSED_ASSIGNMENT.to_owned()))
            }
            _ => {
                let (metric, default) = Metric::named(metric)
                    .ok_or_else(|| AnalysisFailed::new(format!("no structural rule is named {metric}")))?;
                let limit = limit(definition, default)?;
                Ok(Box::new(StructuralRule { definition: definition.clone(), kind: Kind::Limited(metric, limit) }))
            }
        }
    }
}

impl RuleMatcher for NodeRuleMatcher {
    fn compile(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        let node = |language: &AnalysisLanguage| matches!(language, AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript);
        if !definition.languages().iter().all(node) {
            return self.shared.compile(definition);
        }
        self.structural(definition).or_else(|structural| self.shared.compile(definition).map_err(|_| structural))
    }
}

/// The limit of a threshold rule: `max=<positive integer>`, or `default` for an empty body.
fn limit(definition: &RuleDefinition, default: usize) -> Result<usize, AnalysisFailed> {
    let body = definition.body().trim();
    if body.is_empty() {
        return Ok(default);
    }
    body.strip_prefix("max=")
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|digits| digits.parse::<usize>().ok())
        .filter(|value| *value >= 1)
        .ok_or_else(|| malformed(definition))
}

fn require_empty(definition: &RuleDefinition) -> Result<(), AnalysisFailed> {
    if definition.body().trim().is_empty() { Ok(()) } else { Err(malformed(definition)) }
}

fn malformed(definition: &RuleDefinition) -> AnalysisFailed {
    AnalysisFailed::new(format!(
        "rule {} has a body it cannot read; use max=<positive integer> or leave it empty",
        definition.id()
    ))
}

enum Kind {
    Limited(Metric, usize),
    Naming,
}

struct StructuralRule {
    definition: RuleDefinition,
    kind: Kind,
}

impl CompiledRule for StructuralRule {
    fn definition(&self) -> &RuleDefinition {
        &self.definition
    }

    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        let found = match self.kind {
            Kind::Limited(metric, limit) => metric.findings(root, limit),
            Kind::Naming => naming(root),
        };
        Ok(found.into_iter().map(|Structural { span, message }| RuleMatch::at(span, message)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisSeverity;
    use ward_analysis_engine::domain::rule::RuleCapability;

    struct Refuses;

    impl RuleMatcher for Refuses {
        fn compile(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
            Err(AnalysisFailed::new(format!("shared: {}", definition.id())))
        }
    }

    fn compile(id: &str, body: &str) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        let language = if id.contains("python") { AnalysisLanguage::Python } else { AnalysisLanguage::TypeScript };
        let definition = RuleDefinition::new(id, [language], RuleCapability::Syntax, AnalysisSeverity::Error, body).expect("rule");
        NodeRuleMatcher::new(Arc::new(Refuses)).compile(&definition)
    }

    #[test]
    fn a_limit_is_an_empty_body_or_a_positive_max() {
        assert!(compile("ward:typescript/complexity", "").is_ok());
        assert!(compile("ward:typescript/complexity", "max=3").is_ok());
        for bad in ["max=0", "max=x", "limit=3"] {
            let error = compile("ward:typescript/complexity", bad).err().expect("refused");
            assert!(error.to_string().contains("cannot read"), "{error}");
        }
        assert!(compile("ward:typescript/naming", "max=3").is_err());
    }

    #[test]
    fn other_rules_go_to_the_shared_matcher() {
        assert!(compile("ward:python/complexity", "").err().expect("shared").to_string().contains("shared"));
        let unknown = compile("ward:typescript/other", "").err().expect("refused");
        assert!(unknown.to_string().contains("no structural rule is named other"), "{unknown}");
    }
}
