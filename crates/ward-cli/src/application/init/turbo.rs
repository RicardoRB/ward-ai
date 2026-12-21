//! A Turborepo workspace: each member runs its gates as package scripts, and the root's gates run
//! those scripts through `turbo run`, with the tasks added to `turbo.json`.

use super::node::{self, BUN_TEST, JEST, NG_TEST, VITEST};
use crate::domain::init::{GateOption, MemberScripts, Preset, ToolchainSetup, WorkspaceMember};
use crate::domain::project::{BuildTool, Project};

/// 0.12.x lists exactly this many scripts of a member in the reverse of Ward's order.
const LEGACY_REVERSED_SCRIPT_COUNT: usize = 3;
const TEST_GATES: [&str; 4] = [VITEST, JEST, BUN_TEST, NG_TEST];

/// A member with the gates it runs and the scripts that run them.
pub struct Member {
    pub workspace: WorkspaceMember,
    pub gates: Vec<GateOption>,
    pub scripts: Vec<(String, String)>,
}

impl Member {
    /// The scripts whose command differs from the member's current one, with that command.
    pub fn changed(&self) -> Vec<(&str, Option<&str>, &str)> {
        self.scripts.iter().filter_map(|(name, command)| {
            let current = self.workspace.scripts.get(name).map(String::as_str);
            (current != Some(command.as_str())).then_some((name.as_str(), current, command.as_str()))
        }).collect()
    }

    pub fn to_scripts(&self) -> MemberScripts {
        let scripts = self.changed().into_iter().map(|(name, _, command)| (name.to_owned(), command.to_owned())).collect();
        MemberScripts { name: self.workspace.name.clone(), directory: self.workspace.project.root.clone(), scripts }
    }
}

/// The task a gate runs, if it runs one.
pub fn task(gate: &str) -> Option<&'static str> {
    match gate {
        "tsc" | "vue-tsc" | "svelte-check" | "astro-check" | "ngc" => Some("check-types"),
        VITEST | JEST | BUN_TEST | NG_TEST => Some("test"),
        "stryker" => Some("mutation"),
        _ => None,
    }
}

/// The members of the root, each with all its gates, whatever the selection.
pub fn members(setup: &dyn ToolchainSetup, root: &Project, preset: Option<Preset>) -> Vec<Member> {
    setup
        .workspace_members(root)
        .into_iter()
        .map(|workspace| {
            let gates = node::tools(setup, &workspace.project, preset).gates();
            let prefix = node::runner(workspace.project.build_tool).len();
            let mut scripts: Vec<(String, String)> = gates.iter().filter_map(|gate| Some((task(&gate.id)?.to_owned(), script_line(gate.command.get(prefix..).unwrap_or_default())))).collect();
            // 0.12.x lists three scripts in its map's order.
            if scripts.len() == LEGACY_REVERSED_SCRIPT_COUNT {
                scripts.reverse();
            }
            Member { workspace, gates, scripts }
        })
        .collect()
}

/// A command as a package script: arguments that need quotes get double quotes.
fn script_line(arguments: &[String]) -> String {
    let quote = |argument: &String| if !argument.is_empty() && argument.chars().all(|c| c.is_ascii_alphanumeric() || "_-./:=@%+,".contains(c)) { argument.clone() } else { format!("\"{}\"", argument.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`")) };
    arguments.iter().map(quote).collect::<Vec<_>>().join(" ")
}

/// The root's test gate: the members' most common runner, or the root's own without members.
pub fn test_gate(members: &[Member], own: &'static str) -> &'static str {
    let count = |id: &str| members.iter().filter(|member| member.gates.iter().any(|gate| gate.id == id)).count();
    if members.is_empty() {
        return own;
    }
    TEST_GATES.into_iter().fold(VITEST, |best, id| if count(id) > count(best) { id } else { best })
}

/// The root gates with their task gates running through `turbo run`.
pub fn root_gates(mut gates: Vec<GateOption>, manager: BuildTool) -> Vec<GateOption> {
    for gate in &mut gates {
        if let Some(task) = task(&gate.id) {
            gate.command = node::runner(manager).iter().map(|part| (*part).to_owned()).chain(["turbo", "run", task, "--log-prefix=task", "--log-order=grouped", "--continue=always", "--ui=stream"].map(str::to_owned)).collect();
        }
    }
    gates
}

/// The tasks the selected gates run, once each, in gate order.
pub fn tasks(gates: &[GateOption]) -> Vec<String> {
    let mut tasks: Vec<String> = Vec::new();
    for task in gates.iter().filter_map(|gate| task(&gate.id)) {
        if !tasks.iter().any(|known| known == task) {
            tasks.push(task.to_owned());
        }
    }
    tasks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_quote_what_a_shell_would_split() {
        let arguments = ["vitest", "run", "a b", "$x"].map(str::to_owned);
        assert_eq!(script_line(&arguments), "vitest run \"a b\" \"\\$x\"");
        assert_eq!(task("ngc"), Some("check-types"));
        assert_eq!(test_gate(&[], JEST), JEST);
    }
}
