//! The gates init offers a Python project (uv, Poetry or pip) and the presets that select them.

use crate::domain::init::{GateOption, Preset};
use crate::domain::project::{BuildTool, Framework, Project};

pub const REPORT: &str = ".ward/reports/coverage.lcov";
const GROUP: &str = "ward";
const STANDARD_COVERAGE: u32 = 80;
const STRICT_COVERAGE: u32 = 85;
const STRICT_BRANCHES: u32 = 75;
const STRICT_MUTATION: u32 = 60;

/// What the gate commands depend on besides the project.
pub struct PythonTools<'a> {
    pub project: &'a Project,
    pub preset: Option<Preset>,
    pub available: bool,
    /// Whether the user has their own mypy and coverage config, so Ward writes none.
    pub user_mypy: bool,
    pub user_coverage: bool,
    /// The Django settings module, when a user-owned pytest config leaves pytest-django without one.
    pub pytest_settings: Option<String>,
}

impl PythonTools<'_> {
    fn strict(&self) -> bool {
        Preset::strict_gates(self.preset)
    }

    fn command(&self, tool: &str, arguments: &[&str]) -> Vec<String> {
        let runner: Vec<String> = match self.project.build_tool {
            BuildTool::Poetry => vec!["poetry".into(), "run".into(), tool.into()],
            BuildTool::Pip => vec![format!(".venv/bin/{tool}")],
            _ => vec!["uv".into(), "run".into(), "--group".into(), GROUP.into(), tool.into()],
        };
        runner.into_iter().chain(arguments.iter().map(|argument| (*argument).to_owned())).collect()
    }

    fn option(&self, id: &str, command: Vec<String>, settings: Vec<(String, String)>) -> GateOption {
        let name = self.project.build_tool.display_name();
        let availability = if self.available { format!("{name} command available; init adds the tool to the {GROUP} group.") } else { format!("{name} is unavailable; install {name} before running this gate.") };
        GateOption { id: id.to_owned(), command, available: self.available, availability, settings }
    }

    /// The analysis gates, in the order init offers and writes them.
    pub fn gates(&self) -> Vec<GateOption> {
        let mut gates = Vec::new();
        if self.project.framework == Framework::Django {
            gates.push(self.option("django-check", self.command("python", &["manage.py", "check", "--fail-level", "WARNING"]), Vec::new()));
        }
        let mut mypy = vec![".", "-O", "json"];
        if self.strict() && self.user_mypy {
            mypy.insert(1, "--strict");
        }
        gates.push(self.option("mypy", self.command("mypy", &mypy), Vec::new()));
        gates.push(self.option("pytest", self.pytest(), Vec::new()));
        gates.push(self.option("coverage", self.command("coverage", &["lcov", "-o", REPORT]), self.coverage_settings()));
        let mutation = if self.strict() { vec![setting("minimum", &STRICT_MUTATION.to_string())] } else { Vec::new() };
        gates.push(self.option("mutmut", self.command("mutmut", &["run"]), mutation));
        gates
    }

    fn pytest(&self) -> Vec<String> {
        let mut arguments = vec!["run".to_owned()];
        if self.strict() && self.user_coverage {
            arguments.push("--branch".to_owned());
        }
        arguments.extend(["-m", "pytest", "--ignore=mutants"].map(str::to_owned));
        if let Some(settings) = &self.pytest_settings {
            arguments.push(format!("--ds={settings}"));
        }
        let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
        self.command("coverage", &borrowed)
    }

    fn coverage_settings(&self) -> Vec<(String, String)> {
        let minimum = if self.strict() { STRICT_COVERAGE } else { STANDARD_COVERAGE };
        let mut settings = vec![setting("minimum", &minimum.to_string())];
        if self.strict() {
            settings.push(setting("minimum-branches", &STRICT_BRANCHES.to_string()));
        }
        settings.push(setting("report", REPORT));
        settings
    }
}

fn setting(key: &str, value: &str) -> (String, String) {
    (key.to_owned(), value.to_owned())
}

/// The gates a preset selects for a Python project; a Django project adds its system check.
pub fn preset_gates(preset: Preset, framework: Framework) -> Vec<&'static str> {
    let mut gates = if Preset::strict_gates(Some(preset)) { vec!["mypy", "pytest", "coverage", "mutmut"] } else { vec!["mypy", "pytest", "coverage"] };
    if framework == Framework::Django {
        gates.push("django-check");
    }
    gates
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::Language;
    use std::path::PathBuf;

    fn tools(project: &Project, preset: Option<Preset>, user: bool) -> Vec<GateOption> {
        PythonTools { project, preset, available: true, user_mypy: user, user_coverage: user, pytest_settings: None }.gates()
    }

    #[test]
    fn commands_follow_the_manager_and_the_preset() {
        let uv = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Uv, Framework::None);
        let gates = tools(&uv, Some(Preset::Standard), false);
        assert_eq!(gates[0].command.join(" "), "uv run --group ward mypy . -O json");
        assert_eq!(gates[2].settings, vec![setting("minimum", "80"), setting("report", REPORT)]);
        assert_eq!(gates[0].availability, "uv command available; init adds the tool to the ward group.");
        let strict = tools(&uv, Some(Preset::Agent), true);
        assert_eq!(strict[0].command.join(" "), "uv run --group ward mypy . --strict -O json");
        assert_eq!(strict[1].command.join(" "), "uv run --group ward coverage run --branch -m pytest --ignore=mutants");
        assert_eq!(strict[3].settings, vec![setting("minimum", "60")]);
        let pip = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::Django);
        let pip_gates = tools(&pip, None, false);
        assert_eq!(pip_gates[0].command.join(" "), ".venv/bin/python manage.py check --fail-level WARNING");
        assert_eq!(preset_gates(Preset::Strict, Framework::None).len(), 4);
        assert_eq!(preset_gates(Preset::Standard, Framework::Django).last(), Some(&"django-check"));
    }
}
