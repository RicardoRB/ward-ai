//! One rule as the rule files declare it.
use std::sync::Arc;
use super::{PresetVersion, RuleCapability, RuleOption, RulePreset};
use crate::domain::language;
use std::collections::BTreeSet;
use std::fmt;
use ward_analysis_api::domain::error::InvalidArgument;
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity};

/// A rule or a rule body that cannot be used; the text says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleConfigurationError(String);

impl RuleConfigurationError {
    /// An error with `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for RuleConfigurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RuleConfigurationError {}

/// The id prefix of a rule that covers several languages.
const CROSS_LANGUAGE: &str = "architecture";
/// The id prefix of a rule with capability `Text`.
const TEXT_PREFIX: &str = "secrets";

/// One analysis rule as declared in data. Only the matcher reads the `body`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleDefinition {
    id: String,
    languages: BTreeSet<AnalysisLanguage>,
    capability: RuleCapability,
    severity: AnalysisSeverity,
    /// Shared, as a run holds several copies of each rule (#1395).
    body: Arc<str>,
    category: String,
    presets: BTreeSet<RulePreset>,
    options: Vec<RuleOption>,
    min_target_version: u32,
    max_target_version: u32,
    preset_since: Option<PresetVersion>,
    reads_types: bool,
}

fn prefix_of(languages: &BTreeSet<AnalysisLanguage>, text: bool) -> &'static str {
    if text {
        TEXT_PREFIX
    } else if languages.len() > 1 {
        CROSS_LANGUAGE
    } else {
        languages.iter().next().map_or("", |l| language::key(*l))
    }
}

/// Whether `id` is `ward:<prefix>/<rule>` with a rule name of `[a-z0-9][a-z0-9-]*`.
fn id_matches(id: &str, prefix: &str) -> bool {
    let Some(rest) = id.strip_prefix("ward:") else {
        return false;
    };
    let Some((group, name)) = rest.split_once('/') else {
        return false;
    };
    let mut chars = name.chars();
    group == prefix
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl RuleDefinition {
    /// A rule with no category, preset or option.
    ///
    /// # Errors
    /// Fails when a text rule names a language, another rule names none, or the id is not
    /// `ward:<language>/<rule>` for the languages (`ward:architecture/<rule>` for several,
    /// `ward:secrets/<rule>` for text).
    pub fn new(
        id: &str,
        languages: impl IntoIterator<Item = AnalysisLanguage>,
        capability: RuleCapability,
        severity: AnalysisSeverity,
        body: impl Into<String>,
    ) -> Result<Self, InvalidArgument> {
        let languages: BTreeSet<AnalysisLanguage> = languages.into_iter().collect();
        let text = capability == RuleCapability::Text;
        if languages.is_empty() != text {
            return Err(InvalidArgument::new(if text {
                format!("rule '{id}' reads text and must name no language")
            } else {
                format!("rule '{id}' must name at least one language")
            }));
        }
        let prefix = prefix_of(&languages, text);
        if !id_matches(id, prefix) {
            return Err(InvalidArgument::new(format!(
                "rule id must be ward:{prefix}/<rule>, found '{id}'"
            )));
        }
        Ok(Self {
            id: id.to_owned(),
            languages,
            capability,
            severity,
            body: body.into().into(),
            category: String::new(),
            presets: BTreeSet::new(),
            options: Vec::new(),
            min_target_version: 0,
            max_target_version: 0,
            preset_since: None,
            reads_types: false,
        })
    }

    /// The same rule with a category, presets and options.
    #[must_use]
    pub fn with_metadata(
        mut self,
        category: &str,
        presets: impl IntoIterator<Item = RulePreset>,
        options: impl IntoIterator<Item = RuleOption>,
    ) -> Self {
        category.clone_into(&mut self.category);
        self.presets = presets.into_iter().collect();
        self.options = options.into_iter().collect();
        self
    }

    /// The same rule, of another capability, that reads the type facts too, so that a run of it
    /// builds them.
    #[must_use]
    pub const fn with_reads_types(mut self, reads_types: bool) -> Self {
        self.reads_types = reads_types;
        self
    }

    /// Whether a run of the rule needs the type facts of its languages.
    #[must_use]
    pub fn reads_types(&self) -> bool {
        self.reads_types || self.capability == RuleCapability::Types
    }

    /// The same rule that entered its presets in `version`; none for a rule that entered them in
    /// [`PresetVersion::FIRST`].
    #[must_use]
    pub const fn with_preset_since(mut self, version: Option<PresetVersion>) -> Self {
        self.preset_since = version;
        self
    }

    /// The release in which the rule entered its presets.
    #[must_use]
    pub fn preset_since(&self) -> PresetVersion {
        self.preset_since.unwrap_or(PresetVersion::FIRST)
    }

    /// The `preset-since` the rule row records, none when it has no such key.
    #[must_use]
    pub const fn recorded_preset_since(&self) -> Option<PresetVersion> {
        self.preset_since
    }

    /// The same rule that reports only in code whose target language version (see
    /// `target_version`) is at least `version`; 0 for no condition.
    #[must_use]
    pub const fn with_min_target_version(mut self, version: u32) -> Self {
        self.min_target_version = version;
        self
    }

    /// The same rule that reports only in code whose target language version is at most
    /// `version` (inclusive); 0 for no limit.
    #[must_use]
    pub const fn with_max_target_version(mut self, version: u32) -> Self {
        self.max_target_version = version;
        self
    }

    /// The same rule with another body.
    #[must_use]
    pub fn with_body(mut self, body: String) -> Self {
        self.body = body.into();
        self
    }

    /// The same rule with another severity.
    #[must_use]
    pub const fn with_severity(mut self, severity: AnalysisSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// The stable id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The languages the rule applies to; empty exactly for a text rule.
    #[must_use]
    pub const fn languages(&self) -> &BTreeSet<AnalysisLanguage> {
        &self.languages
    }

    /// The capability the rule requires.
    #[must_use]
    pub const fn capability(&self) -> RuleCapability {
        self.capability
    }

    /// The severity of the findings.
    #[must_use]
    pub const fn severity(&self) -> AnalysisSeverity {
        self.severity
    }

    /// The severity as the rule files write it: `error`, `warning` or `note`.
    #[must_use]
    pub const fn severity_key(&self) -> &'static str {
        match self.severity {
            AnalysisSeverity::Error => "error",
            AnalysisSeverity::Warning => "warning",
            AnalysisSeverity::Note => "note",
        }
    }

    /// The declarative body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// The group of the rule, empty for none.
    #[must_use]
    pub fn category(&self) -> &str {
        &self.category
    }

    /// The presets that select the rule.
    #[must_use]
    pub const fn presets(&self) -> &BTreeSet<RulePreset> {
        &self.presets
    }

    /// The options `ward-rules.toml` may set.
    #[must_use]
    pub fn options(&self) -> &[RuleOption] {
        &self.options
    }

    /// The lowest target language version the rule reports for; 0 when it does not depend on it.
    #[must_use]
    pub const fn min_target_version(&self) -> u32 {
        self.min_target_version
    }

    /// The highest target language version (inclusive) the rule reports for; 0 for no limit.
    #[must_use]
    pub const fn max_target_version(&self) -> u32 {
        self.max_target_version
    }

    /// The option called `name`.
    #[must_use]
    pub fn option(&self, name: &str) -> Option<&RuleOption> {
        self.options.iter().find(|option| option.name() == name)
    }

    /// Whether the rule applies to `language`.
    #[must_use]
    pub fn covers(&self, language: AnalysisLanguage) -> bool {
        self.languages.contains(&language)
    }
}
