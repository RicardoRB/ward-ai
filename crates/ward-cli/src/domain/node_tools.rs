//! The default invocation of the Node tools a check can name with `uses` and no `command`, run
//! through the project's package manager. `ward init` writes the same arguments.

use crate::domain::project::BuildTool;

/// The types that run with no `command`.
pub const TYPES: [&str; 3] = ["tsc", "vitest", "stryker"];

pub const TSC: [&str; 4] = ["tsc", "--noEmit", "--pretty", "false"];
pub const VITEST_LCOV: [&str; 5] = ["vitest", "run", "--coverage", "--coverage.reporter=text", "--coverage.reporter=lcov"];
pub const STRYKER: [&str; 2] = ["stryker", "run"];

/// The command prefix that runs a locally installed package binary.
pub fn runner(manager: BuildTool) -> &'static [&'static str] {
    match manager {
        BuildTool::Pnpm => &["pnpm", "exec"],
        BuildTool::Yarn => &["yarn"],
        BuildTool::Bun => &["bunx"],
        _ => &["npx"],
    }
}

/// The command of a `uses` type with no `command`, or none when the type has no default.
pub fn default_command(kind: &str, manager: BuildTool) -> Option<Vec<String>> {
    let arguments: &[&str] = match kind {
        "tsc" => &TSC,
        "vitest" => &VITEST_LCOV,
        "stryker" => &STRYKER,
        _ => return None,
    };
    Some(runner(manager).iter().chain(arguments).map(|part| (*part).to_owned()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_type_runs_through_the_package_manager_of_the_project() {
        assert_eq!(default_command("tsc", BuildTool::Pnpm).map(|c| c.join(" ")).as_deref(), Some("pnpm exec tsc --noEmit --pretty false"));
        assert_eq!(default_command("vitest", BuildTool::Npm).map(|c| c.join(" ")).as_deref(), Some("npx vitest run --coverage --coverage.reporter=text --coverage.reporter=lcov"));
        assert_eq!(default_command("stryker", BuildTool::Bun).map(|c| c.join(" ")).as_deref(), Some("bunx stryker run"));
        assert_eq!(default_command("stryker", BuildTool::Yarn).map(|c| c.join(" ")).as_deref(), Some("yarn stryker run"));
        assert_eq!(default_command("pytest", BuildTool::Npm), None);
    }

    #[test]
    fn every_default_type_has_a_command() {
        assert!(TYPES.iter().all(|kind| default_command(kind, BuildTool::Npm).is_some()));
    }
}
