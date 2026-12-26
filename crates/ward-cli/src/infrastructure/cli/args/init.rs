//! `ward init`: its options and arguments.

use super::scan::{Opt, Scanner, HELP, VERBOSE, VERSION, flag, many, one, optional, split, Convert};
use super::{Action, Topic};
use crate::domain::init::AgentFiles;
use std::path::PathBuf;

/// What `ward init` is allowed to do without asking.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Approval {
    pub yes: bool,
    /// Whether a declared tool may move to the version the toolchain needs without asking.
    pub accept_compatibility_updates: bool,
    /// Whether a Turborepo member's script that runs another command is replaced without asking.
    pub replace_scripts: bool,
}

/// Whether `ward init` installs or removes the quality hooks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HookSwitches {
    pub install: bool,
    pub remove: bool,
}

/// The arguments of `ward init`;
/// `--install-tool` changes nothing for the projects it supports, so it is accepted and dropped.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct InitArgs {
    pub directory: Option<PathBuf>,
    pub preset: Option<String>,
    pub gates: Vec<String>,
    pub integrations: Vec<String>,
    pub architecture: Option<String>,
    pub dry_run: bool,
    pub overwrite: bool,
    pub approval: Approval,
    /// The Xcode scheme of an Xcode project, instead of the one shared scheme.
    pub scheme: Option<String>,
    /// The CI provider whose workflow init writes.
    pub ci: Option<String>,
    pub agent_files: AgentFiles,
    pub hooks: HookSwitches,
    /// The tracked folder of shared quality hooks; `.githooks` when the option has no value.
    pub shared_hooks: Option<String>,
    /// The `--project` directories, relative to the start directory.
    pub projects: Vec<String>,
}

static INIT_OPTIONS: [Opt; 22] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--accept-compatibility-updates", None),
    flag("--agent-rules", None),
    flag("--dry-run", None),
    flag("--overwrite", None),
    flag("--prompt-hook", None),
    flag("--quality-hooks", None),
    flag("--remove-quality-hooks", None),
    flag("--replace-scripts", None),
    flag("--yes", None),
    optional("--shared-hooks", "<dir>"),
    one("--architecture", None, "<architecture>", Convert::Text),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--ci", None, "<ci>", Convert::Text),
    one("--preset", None, "<preset>", Convert::Text),
    one("--scheme", None, "<name>", Convert::Text),
    many("--gate", "<gates>"),
    many("--install-tool", "<installTools>"),
    many("--integration", "<integrations>"),
    many("--project", "<dir>"),
];

pub(super) fn init_action(rest: &[String], base: usize) -> Action {
    let topic = Topic::Init;
    match Scanner::new(INIT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic },
        Ok(found) if found.has(HELP) => Action::Help(topic),
        // 0.12.x declares no version for the command, so `-V` prints nothing.
        Ok(found) if found.has(VERSION) => Action::Silent(0),
        Ok(found) => Action::Init(InitArgs {
            directory: found.last("--directory").map(PathBuf::from),
            preset: found.last("--preset").map(str::to_owned),
            gates: split(&found.all("--gate")),
            integrations: split(&found.all("--integration")),
            architecture: found.last("--architecture").map(str::to_owned),
            ci: found.last("--ci").map(str::to_owned),
            agent_files: AgentFiles { rules: found.has("--agent-rules"), prompt_hook: found.has("--prompt-hook") },
            hooks: HookSwitches { install: found.has("--quality-hooks"), remove: found.has("--remove-quality-hooks") },
            shared_hooks: found.has("--shared-hooks").then(|| found.last("--shared-hooks").unwrap_or(".githooks").to_owned()),
            dry_run: found.has("--dry-run"),
            overwrite: found.has("--overwrite"),
            approval: Approval { yes: found.has("--yes"), accept_compatibility_updates: found.has("--accept-compatibility-updates"), replace_scripts: found.has("--replace-scripts") },
            scheme: found.last("--scheme").map(str::to_owned),
            projects: found.all("--project").into_iter().map(str::to_owned).collect(),
        }),
    }
}
