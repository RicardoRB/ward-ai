//! Reports a command that a package script runs when the installed package that provides it is not
//! listed in the package's manifest, as knip reports unlisted binaries. The provider is found from
//! the `bin` field of the installed packages; with no installed package, or one that is not
//! installed, nothing is reported. System and package-manager commands are never reported.
//!
//! shortcut: reads the installed packages at the root only, and counts the root manifest's
//! dependencies as listed for every workspace, so a shared root tool is never reported. Upgrade by
//! reading each workspace's installed packages.

use super::reported_at;
use crate::domain::project::manifest::{Member, Value};
use crate::domain::project::manifests::{
    Manifest, SECTIONS, binary_providers, by_directory, installed, names,
};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const SYSTEM_COMMANDS: [&str; 25] = [
    "node", "npm", "npx", "pnpm", "yarn", "bun", "corepack", "git", "sh", "bash", "zsh", "cd",
    "echo", "rm", "cp", "mv", "mkdir", "cat", "env", "export", "test", "exit", "true", "false",
    "sleep",
];
const SCRIPTS: &str = "scripts";

/// The check; `{value}` of the message is the command name.
#[derive(Debug, Clone)]
pub struct UnlistedBinaryCheck {
    message: String,
}

/// What a script is checked against: the provider of each command and the names the manifest
/// lists.
struct Listing<'a> {
    providers: &'a BTreeMap<String, String>,
    listed: BTreeSet<String>,
}

impl UnlistedBinaryCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The commands of one script whose provider the manifest does not list, each once.
    fn unlisted(
        &self,
        path: &str,
        script: &Member,
        command: &str,
        listing: &Listing<'_>,
    ) -> Vec<ProjectMatch> {
        let mut reported = BTreeSet::new();
        command
            .trim()
            .split(is_separator)
            .filter(|token| !token.is_empty())
            .filter(|token| {
                listing
                    .providers
                    .get(*token)
                    .is_some_and(|provider| !listing.listed.contains(provider))
                    && !SYSTEM_COMMANDS.contains(token)
                    && reported.insert(*token)
            })
            .map(|token| reported_at(path, script.line, script.column, &self.message, token))
            .collect()
    }

    fn unlisted_in(&self, owner: &Manifest, listing: &Listing<'_>) -> Vec<ProjectMatch> {
        owner
            .manifest
            .entries(SCRIPTS)
            .iter()
            .flat_map(|script| match &script.value {
                Value::Text(text) => self.unlisted(&owner.path, script, text, listing),
                _ => Vec::new(),
            })
            .collect()
    }
}

impl ProjectCheck for UnlistedBinaryCheck {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn project_with_files(
        &self,
        _trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let providers = binary_providers(&installed(files));
        let manifests = by_directory(files);
        let root_listed = manifests
            .get("")
            .map(|root| names(&root.manifest, &SECTIONS))
            .unwrap_or_default();
        manifests
            .values()
            .flat_map(|owner| {
                let mut listed = root_listed.clone();
                listed.extend(names(&owner.manifest, &SECTIONS));
                self.unlisted_in(
                    owner,
                    &Listing {
                        providers: &providers,
                        listed,
                    },
                )
            })
            .collect()
    }
}

/// The separators between the commands of a script: space, `;`, `&`, `|` and parentheses.
fn is_separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')')
}
