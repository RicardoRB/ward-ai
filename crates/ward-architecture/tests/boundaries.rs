use std::path::{Path, PathBuf};
use ward_architecture::{check_effects, check_feature_cycles, check_subject_cycles, check_toolchain_slices};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures").join(name)
}

fn workspace_crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn workspace_domain_and_application_perform_no_effect_and_the_cli_reaches_no_outbound_adapter() {
    assert_eq!(check_effects(&workspace_crates()), Ok(Vec::new()));
}

#[test]
fn workspace_toolchain_slices_do_not_depend_on_each_other() {
    assert_eq!(check_toolchain_slices(&workspace_crates()), Ok(Vec::new()));
}

#[test]
fn clean_fixture_passes_the_boundaries() {
    assert_eq!(check_effects(&fixture("clean")), Ok(Vec::new()));
    assert_eq!(check_toolchain_slices(&fixture("clean")), Ok(Vec::new()));
}

#[test]
fn effects_of_inner_layers_and_outbound_adapters_of_the_cli_are_rejected_and_named() {
    // The test module and the line of `#[cfg(test)] mod support;` are not production code.
    assert_eq!(
        check_effects(&fixture("effects")),
        Ok(vec![
            "ward-analysis-api: domain performs an effect through std::fs in src/domain/mod.rs:1".to_owned(),
            "ward-analysis-api: domain performs an effect through std::net in src/domain/mod.rs:8".to_owned(),
            "ward-analysis-api: application performs an effect through std::process in src/application/mod.rs:3".to_owned(),
            "ward-cli: infrastructure/cli reaches an outbound adapter in src/infrastructure/cli/help/mod.rs:1".to_owned(),
            "ward-cli: infrastructure/cli reaches an outbound adapter in src/infrastructure/cli/mod.rs:1".to_owned(),
            "ward-cli: infrastructure/cli reaches an outbound adapter in src/infrastructure/cli/mod.rs:3".to_owned(),
            "ward-cli: infrastructure/cli performs an effect through std::env in src/infrastructure/cli/mod.rs:4".to_owned(),
        ])
    );
}

#[test]
fn toolchain_slices_reaching_each_other_are_rejected_except_the_shared_jvm_code() {
    assert_eq!(
        check_toolchain_slices(&fixture("toolchain-slices")),
        Ok(vec![
            "ward-native-gates: maven slice of infrastructure/dependency -> python slice of dependency in src/infrastructure/dependency/maven/pom.rs:1".to_owned(),
            "ward-native-gates: node slice of infrastructure/dependency -> maven slice of dependency in src/infrastructure/dependency/node/mod.rs:1".to_owned(),
            "ward-native-gates: swift slice of infrastructure/init -> node slice of dependency in src/infrastructure/init/swift/mod.rs:1".to_owned(),
        ])
    );
}

#[test]
fn unreadable_manifests_are_errors_for_the_boundaries_too() {
    assert!(check_effects(&fixture("invalid-manifest")).is_err());
    assert!(check_toolchain_slices(&fixture("nameless-manifest")).is_err());
    assert!(check_feature_cycles(&fixture("invalid-manifest")).is_err());
}

#[test]
fn workspace_features_of_a_layer_form_no_cycle() {
    assert_eq!(check_feature_cycles(&workspace_crates()), Ok(Vec::new()));
}

#[test]
fn an_acyclic_feature_graph_passes() {
    assert_eq!(check_feature_cycles(&fixture("feature-acyclic")), Ok(Vec::new()));
    assert_eq!(check_feature_cycles(&fixture("clean")), Ok(Vec::new()));
}

#[test]
fn a_feature_cycle_is_rejected_and_names_the_layer_and_the_features() {
    assert_eq!(
        check_feature_cycles(&fixture("feature-cycle")),
        Ok(vec![
            "ward-cli: domain features form a cycle: finding, gate".to_owned(),
            "ward-cli: application features form a cycle: a, b".to_owned(),
        ])
    );
}

#[test]
fn cycles_through_groups_renames_and_layer_re_exports_are_found() {
    assert_eq!(
        check_feature_cycles(&fixture("feature-cycle-grouped")),
        Ok(vec![
            "ward-cli: domain features form a cycle: x, y".to_owned(),
            "ward-cli: infrastructure features form a cycle: a, b".to_owned(),
        ])
    );
}

#[test]
fn workspace_subjects_of_the_java_and_kotlin_checks_form_no_cycle() {
    assert_eq!(check_subject_cycles(&workspace_crates()), Ok(Vec::new()));
}

#[test]
fn a_cycle_between_check_subjects_is_rejected_and_names_them() {
    // The layers of the fixture are acyclic: only the look into `domain/checks` sees the cycle.
    assert_eq!(check_feature_cycles(&fixture("subject-cycle")), Ok(Vec::new()));
    assert_eq!(
        check_subject_cycles(&fixture("subject-cycle")),
        Ok(vec!["ward-lang-jvm: domain/checks subjects form a cycle: casts, shared, strings".to_owned()])
    );
}
