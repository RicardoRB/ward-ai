//! Tests of the selection over the bundled secret rules.

#[cfg(test)]
mod tests {
    use crate::infrastructure::secrets::{bundled_definitions, rule_of};
    use crate::application::secrets_selection::{select, SelectedSecrets};
    use ward_analysis_engine::application::selection::RuleConfigFile;

    fn selected(file: Option<&str>) -> Result<SelectedSecrets, Vec<String>> {
        let catalog = bundled_definitions().unwrap();
        let file = file.map(|text| RuleConfigFile::parse("ward-rules.toml", text));
        select(file.as_ref(), &catalog, |definition| rule_of(definition).map_err(|error| error.0))
    }

    #[test]
    fn without_a_file_every_bundled_rule_runs() {
        let all = selected(None).unwrap();
        assert_eq!(all.rules.len(), bundled_definitions().unwrap().len());
        assert!(all.excludes.is_empty());
    }

    #[test]
    fn a_file_without_secret_tables_keeps_every_rule_and_ignores_other_tables() {
        let text = "version = 1\n[select]\npreset = \"strict\"\n[rules.python.method-length]\nmax = 3\n";
        assert_eq!(selected(Some(text)).unwrap().rules.len(), bundled_definitions().unwrap().len());
    }

    #[test]
    fn tables_remove_rules_tune_severity_and_leave_paths_out() {
        let text = "version = 1\n[select]\nexclude = [\"secrets.1password-secret-key\"]\n[rules.secrets.aws-access-token]\nseverity = \"warning\"\nexclude-paths = [\"docs/**\"]\n";
        let result = selected(Some(text)).unwrap();
        assert_eq!(result.rules.len(), bundled_definitions().unwrap().len() - 1);
        assert!(result.rules.iter().all(|rule| rule.id != "ward:secrets/1password-secret-key"));
        let aws = result.rules.iter().find(|rule| rule.id == "ward:secrets/aws-access-token").unwrap();
        assert_eq!(aws.severity, crate::domain::gate::Severity::Warning);
        assert_eq!(result.excludes.iter().map(|(id, patterns)| (id.as_str(), patterns.len())).collect::<Vec<_>>(), [("ward:secrets/aws-access-token", 1)]);
    }

    #[test]
    fn a_table_of_an_unknown_secret_rule_is_a_problem() {
        let problems = selected(Some("version = 1\n[rules.secrets.nope]\nseverity = \"warning\"\n")).err().unwrap();
        assert!(problems.iter().any(|problem| problem.contains("nope")), "{problems:?}");
    }
}
