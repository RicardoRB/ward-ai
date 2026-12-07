//! The secret rules a run executes: all of them, or what `ward-rules.toml` says about them. The
//! file is cut to its `[rules.secrets.*]` tables and the `secrets.*` entries of `[select]` (a
//! secret rule is always selected, and the other rules are not the concern of this gate); the
//! options, severity and `exclude-paths` of a table apply as for any rule.

use crate::domain::secrets::SecretRule;
use ward_analysis_engine::application::selection::{bundled_conflicts, RuleConfigFile, RuleSet};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleDefinition;

const ID_PREFIX: &str = "ward:secrets/";
const NAME_PREFIX: &str = "secrets.";

/// The rules to run and, by rule id, the paths each leaves out.
pub struct SelectedSecrets {
    pub rules: Vec<SecretRule>,
    pub excludes: Vec<(String, Vec<JavaRegex>)>,
}

/// The rules of `catalog` as `file` selects and tunes them.
///
/// # Errors
/// Fails with every configuration problem, or with the rule whose body is not valid.
pub fn select(file: Option<&RuleConfigFile>, catalog: &[RuleDefinition], to_rule: impl Fn(&RuleDefinition) -> Result<SecretRule, String>) -> Result<SelectedSecrets, Vec<String>> {
    let Some(file) = file else {
        return convert(catalog, Vec::new(), &to_rule);
    };
    let cut = file.restricted(|id| id.starts_with(ID_PREFIX), |name| name.starts_with(NAME_PREFIX));
    let set = RuleSet::resolve(&cut, catalog, 0, bundled_conflicts());
    if !set.problems().is_empty() {
        return Err(set.problems().to_vec());
    }
    convert(set.rules(), set.exclude_paths().to_vec(), &to_rule)
}

fn convert(definitions: &[RuleDefinition], excludes: Vec<(String, Vec<JavaRegex>)>, to_rule: &impl Fn(&RuleDefinition) -> Result<SecretRule, String>) -> Result<SelectedSecrets, Vec<String>> {
    let rules = definitions.iter().map(to_rule).collect::<Result<Vec<_>, String>>().map_err(|problem| vec![problem])?;
    Ok(SelectedSecrets { rules, excludes })
}
