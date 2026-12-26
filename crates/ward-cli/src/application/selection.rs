//! Chooses the checks of a configuration for a full or partial run (`ProfileSelection`).

use crate::domain::config::{
    list, ConfigurationReader, WardConfiguration, WardError, EDIT_PROFILE, FILE_NAME,
};
use std::path::Path;

/// The selected checks, or `None` when nothing was asked for that this configuration has: an
/// `edit` run on a configuration without edit checks passes without running anything.
/// With `gates` the named checks are selected, enabled or not, and profiles are ignored.
pub fn select(
    reader: &dyn ConfigurationReader,
    root: &Path,
    requested: &[String],
    gates: &[String],
) -> Result<Option<WardConfiguration>, WardError> {
    let configuration = reader.read(&root.join(FILE_NAME))?;
    if !gates.is_empty() {
        return named(&configuration, gates).map(Some);
    }
    let profiles = without_empty_edit(&configuration, requested);
    if profiles.is_empty() && !requested.is_empty() {
        return Ok(None);
    }
    let profiled = configuration.for_profiles(&profiles)?;
    if profiled.enabled_count() == 0 {
        return Err(WardError::new(format!(
            "No quality gates are enabled in {FILE_NAME}; refusing to report a pass without checking anything."
        )));
    }
    Ok(Some(profiled))
}

/// Drops `edit` when no check belongs to it, so an agent edit on a configuration without edit
/// checks passes instead of failing on an unknown profile.
fn without_empty_edit(configuration: &WardConfiguration, requested: &[String]) -> Vec<String> {
    let has_edit = configuration.profile_names().iter().any(|name| name == EDIT_PROFILE);
    if has_edit || !requested.iter().any(|name| name == EDIT_PROFILE) {
        return requested.to_vec();
    }
    requested.iter().filter(|name| name.as_str() != EDIT_PROFILE).cloned().collect()
}

fn named(configuration: &WardConfiguration, gates: &[String]) -> Result<WardConfiguration, WardError> {
    let mut unknown: Vec<&str> =
        gates.iter().map(String::as_str).filter(|name| !configuration.has_check(name)).collect();
    unknown.sort_unstable();
    unknown.dedup();
    if !unknown.is_empty() {
        return Err(WardError::new(format!(
            "Unknown gates {}. Available checks: {}",
            list(unknown.into_iter()),
            list(configuration.checks.iter().map(|check| check.name.as_str())),
        )));
    }
    Ok(configuration.only_names(gates))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::config::GateConfiguration;
    use std::path::PathBuf;

    struct Fixed(WardConfiguration);

    impl ConfigurationReader for Fixed {
        fn read(&self, _: &Path) -> Result<WardConfiguration, WardError> {
            Ok(self.0.clone())
        }
    }

    fn gate(name: &str, enabled: bool, profiles: &[&str]) -> GateConfiguration {
        GateConfiguration {
            profiles: profiles.iter().map(|p| (*p).to_owned()).collect(),
            ..GateConfiguration::simple(name, enabled, &["true"])
        }
    }

    fn reader(checks: Vec<GateConfiguration>) -> Fixed {
        Fixed(WardConfiguration { checks, max_findings: 50, cache: Default::default() })
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| (*v).to_owned()).collect()
    }

    fn names(selected: Option<WardConfiguration>) -> Vec<String> {
        selected.expect("selected").checks.into_iter().map(|c| c.name).collect()
    }

    fn pick(reader: &Fixed, profiles: &[&str], gates: &[&str]) -> Result<Option<WardConfiguration>, WardError> {
        select(reader, &PathBuf::from("/p"), &strings(profiles), &strings(gates))
    }

    #[test]
    fn profiles_select_checks() {
        let reader = reader(vec![gate("a", true, &["default"]), gate("b", true, &["ci"])]);
        assert_eq!(names(pick(&reader, &[], &[]).unwrap()), ["a"]);
        assert_eq!(names(pick(&reader, &["ci"], &[]).unwrap()), ["b"]);
    }

    #[test]
    fn named_gates_ignore_profiles_and_the_enabled_flag() {
        let reader = reader(vec![gate("a", false, &["ci"]), gate("b", true, &["default"])]);
        let selected = pick(&reader, &[], &["a"]).unwrap().expect("selected");
        assert_eq!((selected.checks.len(), selected.checks[0].enabled), (1, true));
    }

    #[test]
    fn unknown_named_gates_are_listed_sorted_with_the_available_checks() {
        let reader = reader(vec![gate("a", true, &["default"])]);
        let error = pick(&reader, &[], &["z", "y", "z", "a"]).unwrap_err();
        assert_eq!(error.to_string(), "Unknown gates [y, z]. Available checks: [a]");
    }

    #[test]
    fn nothing_enabled_is_an_error_not_a_pass() {
        let reader = reader(vec![gate("a", false, &["default"])]);
        let error = pick(&reader, &[], &[]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "No quality gates are enabled in ward.toml; refusing to report a pass without checking anything."
        );
    }

    #[test]
    fn an_edit_run_without_edit_checks_selects_nothing() {
        let reader = reader(vec![gate("a", true, &["default"])]);
        assert!(pick(&reader, &["edit"], &[]).unwrap().is_none());
        assert_eq!(names(pick(&reader, &["edit", "default"], &[]).unwrap()), ["a"]);
    }

    #[test]
    fn an_edit_run_with_edit_checks_keeps_the_profile() {
        let reader = reader(vec![gate("a", true, &["edit"])]);
        assert_eq!(names(pick(&reader, &["edit"], &[]).unwrap()), ["a"]);
    }

    #[test]
    fn an_unreadable_configuration_is_the_readers_error() {
        struct Broken;
        impl ConfigurationReader for Broken {
            fn read(&self, _: &Path) -> Result<WardConfiguration, WardError> {
                Err(WardError::new("broken"))
            }
        }
        assert_eq!(select(&Broken, &PathBuf::from("/p"), &[], &[]).unwrap_err().to_string(), "broken");
    }
}
