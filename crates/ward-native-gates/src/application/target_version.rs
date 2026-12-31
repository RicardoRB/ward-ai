//! Leaves out the findings of a rule that needs a language version the file's project does not
//! reach, or does not declare (#1233): a rule whose version condition cannot be decided reports
//! nothing, and the run says why. A rule whose advice the module system or the library of a
//! TypeScript project rules out says nothing there either (#1369).
//!
//! Rust is the other way round (#1415): its rules report unless the package states a
//! `rust-version` lower than the form they advise needs.

use crate::domain::target_version::TargetVersions;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage};
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::language;
use ward_analysis_engine::domain::rule::RuleDefinition;

/// The findings of `findings` that the target version of their file allows. The version of a file
/// is the one `[target-version]` of `ward-rules.toml` sets for its language (`set`), else the one
/// `targets` reads from the build file of its project or member.
pub fn for_target(findings: Vec<AnalysisFinding>, set: &RuleSet, root: &Path, targets: &dyn TargetVersions) -> Vec<AnalysisFinding> {
    for_rules(compilable(findings, root, targets), set.rules(), &|lang| set.target_version(lang), root, targets)
}

/// The rules whose advice does not compile in CommonJS.
const NEEDS_ES_MODULES: [&str; 4] = ["ward:typescript/use-import-extensions", "ward:javascript/use-import-extensions", "ward:typescript/no-global-dirname-filename", "ward:javascript/no-global-dirname-filename"];
/// The rule whose advice needs the library of ES2022.
const NEEDS_AT_METHOD: &str = "ward:typescript/use-at-index";

/// The findings of `findings` whose advice compiles in the project of their file.
fn compilable(findings: Vec<AnalysisFinding>, root: &Path, targets: &dyn TargetVersions) -> Vec<AnalysisFinding> {
    let mut settings = targets.compile_settings(root);
    findings
        .into_iter()
        .filter(|finding| {
            let Some(file) = finding.file() else { return true };
            if NEEDS_ES_MODULES.contains(&finding.rule_id()) {
                !settings.is_commonjs(file)
            } else {
                finding.rule_id() != NEEDS_AT_METHOD || !settings.lacks_at_method(file)
            }
        })
        .collect()
}

/// The same for the `rules` that ran, with `set_by_config` giving the version the configuration
/// sets for a language.
pub fn for_rules(findings: Vec<AnalysisFinding>, rules: &[RuleDefinition], set_by_config: &dyn Fn(AnalysisLanguage) -> Option<u32>, root: &Path, targets: &dyn TargetVersions) -> Vec<AnalysisFinding> {
    // A rule's own bounds, and a finding's `target_needed` (a version the check found in the code), both apply.
    let by_rule: HashMap<&str, (u32, u32, AnalysisLanguage)> = rules
        .iter()
        .filter_map(|rule| Some((rule.id(), (rule.min_target_version(), rule.max_target_version(), *rule.languages().iter().next()?))))
        .collect();
    if findings.iter().all(|finding| finding.target_needed() == 0 && by_rule.get(finding.rule_id()).is_none_or(|&(min, max, _)| min == 0 && max == 0)) {
        return findings;
    }
    let mut known: HashMap<(AnalysisLanguage, String), Option<u32>> = HashMap::new();
    let mut said: HashSet<String> = HashSet::new();
    findings
        .into_iter()
        .filter(|finding| {
            let Some(&(minimum, maximum, lang)) = by_rule.get(finding.rule_id()) else { return true };
            let minimum = minimum.max(finding.target_needed());
            if minimum == 0 && maximum == 0 {
                return true;
            }
            let Some(file) = finding.file() else { return true };
            let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder).to_owned();
            let version = *known.entry((lang, folder)).or_insert_with(|| set_by_config(lang).or_else(|| targets.detect(root, lang, file)));
            match version {
                Some(version) => version >= minimum && (maximum == 0 || version <= maximum),
                None if lang == AnalysisLanguage::Rust => true,
                None => {
                    if said.insert(finding.rule_id().to_owned()) {
                        log::debug!("event=target-version-unknown rule={} language={} file={file} reason=no-build-file-declares-it", finding.rule_id(), language::key(lang));
                    }
                    false
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisSeverity, FindingDetail};
    use ward_analysis_engine::application::selection::RuleConfigFile;
    use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

    struct Declared(Vec<(&'static str, u32)>);

    impl TargetVersions for Declared {
        fn detect(&self, _: &Path, _: AnalysisLanguage, file: &str) -> Option<u32> {
            self.0.iter().find(|(prefix, _)| file.starts_with(prefix)).map(|(_, version)| *version)
        }
    }

    fn rule() -> RuleDefinition {
        RuleDefinition::new("ward:python/needs-39", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule").with_min_target_version(309)
    }

    fn set(config: &str) -> RuleSet {
        let file = RuleConfigFile::parse("ward-rules.toml", &format!("version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.needs-39\"]\n{config}"));
        RuleSet::resolve(&file, &[rule()], &[])
    }

    fn plain_finding(rule: &str, path: &str) -> AnalysisFinding {
        let detail = FindingDetail { rule_id: rule.to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
        AnalysisFinding::new(detail, Some(path.to_owned()), Some((1, 1))).expect("finding")
    }

    fn finding(path: &str) -> AnalysisFinding {
        plain_finding("ward:python/needs-39", path)
    }

    fn kept(set: &RuleSet, targets: &dyn TargetVersions) -> Vec<String> {
        let all = vec![finding("new/a.py"), finding("old/a.py"), finding("none/a.py")];
        for_target(all, set, Path::new("/p"), targets).iter().filter_map(|f| f.file().map(str::to_owned)).collect()
    }

    #[test]
    fn a_file_reports_only_when_its_own_project_reaches_the_version() {
        let declared = Declared(vec![("new/", 311), ("old/", 308)]);
        assert_eq!(kept(&set(""), &declared), ["new/a.py"], "older and undeclared targets report nothing");
    }

    #[test]
    fn a_rust_file_without_a_stated_version_is_reported_as_before() {
        let rule = RuleDefinition::new("ward:rust/needs-173", [AnalysisLanguage::Rust], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule").with_min_target_version(173);
        let file = RuleConfigFile::parse("ward-rules.toml", "version = 1\n[select]\npreset = \"none\"\ninclude = [\"rust.needs-173\"]\n");
        let set = RuleSet::resolve(&file, &[rule], &[]);
        let all = ["at/a.rs", "below/a.rs", "none/a.rs"].map(|path| plain_finding("ward:rust/needs-173", path)).to_vec();
        let kept: Vec<String> = for_target(all, &set, Path::new("/p"), &Declared(vec![("at/", 173), ("below/", 172)])).iter().filter_map(|f| f.file().map(str::to_owned)).collect();
        assert_eq!(kept, ["at/a.rs", "none/a.rs"]);
    }

    #[test]
    fn the_target_version_table_replaces_the_detected_version() {
        let declared = Declared(vec![("new/", 311), ("old/", 308)]);
        assert_eq!(kept(&set("[target-version]\npython = \"3.8\"\n"), &declared), Vec::<String>::new());
        assert_eq!(kept(&set("[target-version]\npython = \"3.9\"\n"), &declared), ["new/a.py", "old/a.py", "none/a.py"]);
    }

    #[test]
    fn a_rule_without_a_version_condition_is_left_alone() {
        let plain = RuleDefinition::new("ward:python/plain", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
        let file = RuleConfigFile::parse("ward-rules.toml", "version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.plain\"]\n");
        let set = RuleSet::resolve(&file, &[plain], &[]);
        let all = vec![plain_finding("ward:python/plain", "a.py")];
        assert_eq!(for_target(all, &set, Path::new("/p"), &Declared(Vec::new())).len(), 1);
    }

    #[test]
    fn a_rule_with_a_highest_version_reports_up_to_and_including_it() {
        let rule = RuleDefinition::new("ward:python/old-only", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule").with_max_target_version(308);
        let file = RuleConfigFile::parse("ward-rules.toml", "version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.old-only\"]\n");
        let set = RuleSet::resolve(&file, &[rule], &[]);
        let all = vec![plain_finding("ward:python/old-only", "new/a.py"), plain_finding("ward:python/old-only", "old/a.py"), plain_finding("ward:python/old-only", "none/a.py")];
        let kept: Vec<String> = for_target(all, &set, Path::new("/p"), &Declared(vec![("new/", 309), ("old/", 308)])).iter().filter_map(|f| f.file().map(str::to_owned)).collect();
        assert_eq!(kept, ["old/a.py"], "newer and undeclared targets report nothing");
    }

    #[test]
    fn a_finding_that_needs_a_version_reports_only_where_the_project_reaches_it() {
        let plain = RuleDefinition::new("ward:python/plain", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
        let file = RuleConfigFile::parse("ward-rules.toml", "version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.plain\"]\n");
        let set = RuleSet::resolve(&file, &[plain], &[]);
        let needs = |path: &str| plain_finding("ward:python/plain", path).with_target_needed(310);
        let all = vec![needs("new/a.py"), needs("old/a.py"), needs("none/a.py"), plain_finding("ward:python/plain", "old/b.py")];
        let kept: Vec<String> = for_target(all, &set, Path::new("/p"), &Declared(vec![("new/", 311), ("old/", 309)])).iter().filter_map(|f| f.file().map(str::to_owned)).collect();
        assert_eq!(kept, ["new/a.py", "old/b.py"], "a finding without a need is kept, one whose need the project misses or hides is not");
    }

    #[test]
    fn findings_that_all_need_a_version_are_checked_even_for_a_rule_without_bounds() {
        let plain = RuleDefinition::new("ward:python/plain", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
        let file = RuleConfigFile::parse("ward-rules.toml", "version = 1\n[select]\npreset = \"none\"\ninclude = [\"python.plain\"]\n");
        let set = RuleSet::resolve(&file, &[plain], &[]);
        let all = vec![plain_finding("ward:python/plain", "old/a.py").with_target_needed(310)];
        assert!(for_target(all, &set, Path::new("/p"), &Declared(vec![("old/", 309)])).is_empty());
    }
}
