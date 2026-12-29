//! Every registered agent integration has an explicit contract (the files it writes and what it
//! enforces), refreshes, removes and preserves user files, and plans exactly what installing it
//! writes, in every state.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_cli::application::agent::AgentIntegration;
use ward_cli::domain::agent::{Capability, FileAction, IntegrationRequest, IntegrationStatus, PlannedFileChange};
use ward_cli::infrastructure::agent::integrations;

/// One integration's contract: the configuration file, the hook script (empty for none), whether
/// it checks after each edit, and whether it merges into a user's configuration file instead of
/// owning the file (a user-owned file then blocks it).
struct Contract {
    id: &'static str,
    config: &'static str,
    hook: &'static str,
    post_edit: bool,
    merges_user_config: bool,
}

const CONTRACTS: [Contract; 11] = [
    Contract { id: "opencode", config: ".opencode/plugins/ward-edit-write.js", hook: ".opencode/commands/ward-check.md", post_edit: true, merges_user_config: false },
    // Claude Code merges its hooks into the user's settings: a user file is kept, not a conflict,
    // and removal leaves the settings file without Ward's hooks.
    Contract { id: "claude-code", config: ".claude/settings.json", hook: ".claude/hooks/ward-edit-write", post_edit: true, merges_user_config: true },
    Contract { id: "codex", config: ".codex/hooks.json", hook: ".codex/hooks/ward.sh", post_edit: true, merges_user_config: false },
    Contract { id: "cursor", config: ".cursor/hooks.json", hook: ".cursor/hooks/ward.sh", post_edit: true, merges_user_config: false },
    Contract { id: "copilot", config: ".github/hooks/ward.json", hook: ".github/hooks/ward.sh", post_edit: true, merges_user_config: false },
    Contract { id: "gemini", config: ".gemini/settings.json", hook: ".gemini/hooks/ward.sh", post_edit: true, merges_user_config: false },
    Contract { id: "windsurf", config: ".windsurf/hooks.json", hook: ".windsurf/hooks/ward.sh", post_edit: true, merges_user_config: false },
    Contract { id: "cline", config: ".cline/hooks/PostToolUse", hook: "", post_edit: true, merges_user_config: false },
    Contract { id: "factory-droid", config: ".factory/hooks.json", hook: ".factory/hooks/ward.sh", post_edit: true, merges_user_config: false },
    Contract { id: "amp", config: ".amp/plugins/ward.ts", hook: ".amp/plugins/ward.sh", post_edit: true, merges_user_config: false },
    Contract { id: "junie", config: ".junie/config.json", hook: ".junie/hooks/ward.sh", post_edit: false, merges_user_config: false },
];

/// A temporary project root, removed when dropped.
struct Root(PathBuf);

impl Root {
    fn new() -> Root {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-agent-contract-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).expect("create");
        Root(fs::canonicalize(dir).expect("temp dir"))
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn contract(id: &str) -> &'static Contract {
    CONTRACTS.iter().find(|contract| contract.id == id).unwrap_or_else(|| panic!("integration {id} has no contract in this test"))
}

fn install(integration: &dyn AgentIntegration, root: &Path) -> IntegrationStatus {
    integration.integrate(root, &IntegrationRequest::install()).unwrap_or_else(|error| panic!("{}: {error}", integration.id())).status
}

/// Every regular file under `root`, by relative path, with its content.
fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                files.insert(path.strip_prefix(root).expect("below root").to_string_lossy().replace('\\', "/"), fs::read(&path).expect("read"));
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}

/// The files created, modified and removed between two snapshots.
fn changes(before: &BTreeMap<String, Vec<u8>>, after: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, FileAction> {
    let mut found = BTreeMap::new();
    for (file, content) in after {
        match before.get(file) {
            None => {
                found.insert(file.clone(), FileAction::Create);
            }
            Some(previous) if previous != content => {
                found.insert(file.clone(), FileAction::Modify);
            }
            Some(_) => {}
        }
    }
    for file in before.keys().filter(|file| !after.contains_key(*file)) {
        found.insert(file.clone(), FileAction::Remove);
    }
    found
}

/// Plans, checks that planning wrote nothing, installs, and checks that the files created, modified
/// and removed are exactly the plan's writing entries.
fn assert_plan_matches(integration: &dyn AgentIntegration, root: &Path, state: &str) {
    let before = snapshot(root);
    let plan: Vec<PlannedFileChange> = integration.plan(root, &IntegrationRequest::install()).unwrap_or_else(|error| panic!("{} plan: {error}", integration.id()));
    assert_eq!(snapshot(root), before, "{} {state}: planning must not write", integration.id());
    install(integration, root);
    let planned: BTreeMap<String, FileAction> = plan.iter().filter(|change| change.action.writes()).map(|change| (change.file.strip_prefix(root).expect("below root").to_string_lossy().replace('\\', "/"), change.action)).collect();
    assert_eq!(changes(&before, &snapshot(root)), planned, "{} {state}: applied changes", integration.id());
}

#[test]
fn every_registered_integration_has_an_explicit_contract_and_every_contract_an_integration() {
    let registered: Vec<&str> = integrations().iter().map(|integration| integration.id()).collect();
    for id in &registered {
        contract(id);
    }
    for expected in &CONTRACTS {
        assert!(registered.contains(&expected.id), "contract {} has no registered integration", expected.id);
    }
}

#[test]
fn each_integration_installs_its_contract() {
    for integration in integrations() {
        let expected = contract(integration.id());
        let root = Root::new();
        let result = integration.integrate(&root.0, &IntegrationRequest::install()).unwrap_or_else(|error| panic!("{}: {error}", expected.id));
        assert_eq!(result.status, IntegrationStatus::Changed, "{}", expected.id);
        let config = root.0.join(expected.config);
        assert!(config.is_file(), "{}: {} is not written", expected.id, expected.config);
        assert!(expected.hook.is_empty() || root.0.join(expected.hook).is_file(), "{}: {} is not written", expected.id, expected.hook);
        assert_eq!(integration.capabilities().contains(&Capability::PostEdit), expected.post_edit, "{}: post-edit capability", expected.id);
        let text = fs::read_to_string(&config).expect("config");
        assert!(text.contains(expected.id), "{}: the configuration does not name the integration", expected.id);
    }
}

#[test]
fn amp_uses_its_typescript_plugin_contract() {
    let root = Root::new();
    let amp = integrations().into_iter().find(|integration| integration.id() == "amp").expect("amp");
    install(amp.as_ref(), &root.0);
    let plugin = fs::read_to_string(root.0.join(".amp/plugins/ward.ts")).expect("plugin");
    for part in ["export default function", "tool.result", "agent.end"] {
        assert!(plugin.contains(part), "{part}: {plugin}");
    }
}

#[test]
fn each_integration_refreshes_removes_and_preserves_user_files() {
    for integration in integrations() {
        let expected = contract(integration.id());
        let root = Root::new();
        install(integration.as_ref(), &root.0);
        let config = root.0.join(expected.config);
        // Claude Code's settings are JSON merged with the user's, so its hook script goes stale.
        let refreshed = root.0.join(if expected.merges_user_config { expected.hook } else { expected.config });
        let stale = format!("{}\n// stale\n", fs::read_to_string(&refreshed).expect("installed file"));
        fs::write(&refreshed, stale).expect("stale file");
        assert_eq!(install(integration.as_ref(), &root.0), IntegrationStatus::Changed, "{}: refresh", expected.id);
        let removed = integration.integrate(&root.0, &IntegrationRequest::removal()).unwrap_or_else(|error| panic!("{}: {error}", expected.id));
        assert_eq!(removed.status, IntegrationStatus::Removed, "{}: removal", expected.id);
        if expected.merges_user_config {
            assert!(!fs::read_to_string(&config).expect("kept settings").contains("ward"), "{}: Ward hooks are left after removal", expected.id);
        } else {
            assert!(!config.exists(), "{}: {} is left after removal", expected.id, expected.config);
        }
        assert!(expected.hook.is_empty() || !root.0.join(expected.hook).exists(), "{}: {} is left after removal", expected.id, expected.hook);
        if !expected.merges_user_config {
            fs::create_dir_all(config.parent().expect("parent")).expect("dir");
            fs::write(&config, "user-owned configuration").expect("user config");
            assert_eq!(install(integration.as_ref(), &root.0), IntegrationStatus::Conflict, "{}: user-owned configuration", expected.id);
            assert_eq!(fs::read_to_string(&config).expect("kept"), "user-owned configuration", "{}", expected.id);
        }
    }
}

#[test]
fn each_install_matches_its_plan_on_an_empty_project_and_after_an_install() {
    for integration in integrations() {
        let root = Root::new();
        assert_plan_matches(integration.as_ref(), &root.0, "on an empty project");
        assert_plan_matches(integration.as_ref(), &root.0, "after an install");
    }
}

#[test]
fn each_install_matches_its_plan_with_one_installed_file_missing() {
    for integration in integrations() {
        let root = Root::new();
        install(integration.as_ref(), &root.0);
        let created = snapshot(&root.0).into_keys().next().unwrap_or_else(|| panic!("{} wrote no file", integration.id()));
        fs::remove_file(root.0.join(&created)).expect("remove");
        assert_plan_matches(integration.as_ref(), &root.0, &format!("without {created}"));
    }
}

#[test]
fn a_user_owned_file_in_the_way_is_planned_as_a_conflict_and_nothing_is_written() {
    for integration in integrations() {
        let root = Root::new();
        let plan = integration.plan(&root.0, &IntegrationRequest::install()).expect("plan");
        let target = &plan.first().unwrap_or_else(|| panic!("{} plans no file", integration.id())).file;
        fs::create_dir_all(target.parent().expect("parent")).expect("dir");
        fs::write(target, "user-owned\n").expect("user file");
        let plan = integration.plan(&root.0, &IntegrationRequest::install()).expect("plan");
        let before = snapshot(&root.0);
        let result = integration.integrate(&root.0, &IntegrationRequest::install()).expect("integrate");
        assert_eq!(result.status, ward_cli::domain::agent::IntegrationStatus::Conflict, "{}", integration.id());
        assert!(plan.iter().any(|change| change.action == FileAction::Conflict), "{}: {plan:?}", integration.id());
        assert_eq!(snapshot(&root.0), before, "{}: a conflicting install must write nothing", integration.id());
    }
}
