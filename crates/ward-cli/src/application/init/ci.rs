//! The GitHub Actions workflow `ward init --ci github` writes: it sets up the toolchain, runs the
//! `ci` profile and uploads its SARIF to code scanning.

use crate::domain::init::{GateOption, OwnedSection};
use crate::domain::project::{BuildTool, Project, Toolchain};

const GITHUB: &str = "github";
const BEGIN: &str = "# ward-owned: github-ci v1 begin";
const END: &str = "# ward-owned: github-ci v1 end";
const WORKFLOWS: &str = ".github/workflows/";
const SARIF: &str = "ward.sarif";
const STEP: &str = "      - name: ";
const DEFAULT_CI_JDK: u32 = 25;

/// What the setup steps read from the project.
pub struct Facts<'a> {
    pub version: &'a str,
    /// The `packageManager` field of a Node project's `package.json`.
    pub package_manager: Option<&'a str>,
    /// The JDK that runs a JVM build, when init could read it.
    pub runtime_jdk: Option<u32>,
}

/// Refuses a provider other than GitHub.
pub fn validate(provider: &str) -> Result<(), String> {
    if provider == GITHUB { Ok(()) } else { Err(format!("Unknown CI provider '{provider}'. Supported providers: {GITHUB}")) }
}

/// The workflow section, installing the tools the selected gates run.
pub fn workflow(project: &Project, gates: &[GateOption], facts: &Facts) -> OwnedSection {
    let has = |id: &str| gates.iter().any(|gate| gate.id == id);
    let file = file_name(project);
    let path = project.project_path();
    let nested = !path.is_empty();
    let mut body = header(project, &file, has("openapi-compat") || has("api-compat"), facts);
    let cache = format!("{}.ward/cache/vulnerabilities", if nested { format!("{path}/") } else { String::new() });
    if has("vulnerabilities") {
        body.push_str(&format!("{STEP}Restore vulnerability databases\n        uses: actions/cache/restore@v5\n        with:\n          path: {cache}\n          key: ward-vulnerabilities-${{{{ github.run_id }}}}\n          restore-keys: ward-vulnerabilities-\n"));
    }
    let sarif = if nested { format!("{path}/{SARIF}") } else { SARIF.to_owned() };
    body.push_str(&ward_steps(facts.version, &sarif, file.trim_end_matches(".yml")));
    if has("vulnerabilities") {
        body.push_str(&format!("{STEP}Save vulnerability databases\n        if: always()\n        uses: actions/cache/save@v5\n        with:\n          path: {cache}\n          key: ward-vulnerabilities-${{{{ github.run_id }}}}\n"));
    }
    OwnedSection { file: project.repository_root.join(format!("{WORKFLOWS}{file}")), begin: BEGIN.to_owned(), end: END.to_owned(), body, whole_file: true }
}

/// A root project keeps `ward.yml`; a nested one gets a file named after its path.
fn file_name(project: &Project) -> String {
    let path = project.project_path();
    if path.is_empty() {
        return "ward.yml".to_owned();
    }
    let lower = path.to_lowercase();
    let slug: Vec<&str> = lower.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|part| !part.is_empty()).collect();
    format!("ward-{}.yml", slug.join("-"))
}

fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn header(project: &Project, file: &str, full_history: bool, facts: &Facts) -> String {
    let path = project.project_path();
    let nested = !path.is_empty();
    let paths = if nested { format!("    paths: [{}, {}]\n", quoted(&format!("{path}/**")), quoted(&format!("{WORKFLOWS}{file}"))) } else { String::new() };
    let name = if nested { quoted(&format!("Ward ({path})")) } else { "Ward".to_owned() };
    let runner = if project.build_tool.toolchain() == Toolchain::Swift { "macos-26" } else { "ubuntu-24.04" };
    // Shell steps run in the project; uses: steps ignore this, so SARIF paths stay rooted.
    let defaults = if nested { format!("    defaults:\n      run:\n        working-directory: {}\n", quoted(&path)) } else { String::new() };
    // openapi-compat needs the base branch and api-compat the release tags.
    let fetch = if full_history { "        with:\n          fetch-depth: 0\n" } else { "" };
    format!(
        "name: {name}\n\non:\n  pull_request:\n{paths}  push:\n    branches: [main]\n{paths}\npermissions:\n  contents: read\n\njobs:\n  quality:\n    name: Ward ci profile\n    runs-on: {runner}\n{defaults}    permissions:\n      contents: read\n      security-events: write\n    steps:\n      - uses: actions/checkout@v5\n{fetch}{}",
        setup(project, facts)
    )
}

/// The steps that set up the toolchain and install the project's tools.
fn setup(project: &Project, facts: &Facts) -> String {
    let install = |command: &str| format!("{STEP}Install dependencies\n        run: {command}\n");
    match project.build_tool.toolchain() {
        Toolchain::Jvm => format!("{STEP}Set up JDK\n        uses: actions/setup-java@v5\n        with:\n          distribution: temurin\n          java-version: '{}'\n          cache: {}\n", facts.runtime_jdk.unwrap_or(DEFAULT_CI_JDK), if project.build_tool == BuildTool::Gradle { "gradle" } else { "maven" }),
        Toolchain::Rust => format!("{STEP}Install cargo-llvm-cov and cargo-mutants\n        run: rustup component add llvm-tools-preview && cargo install --locked cargo-llvm-cov cargo-mutants\n"),
        Toolchain::Dotnet => "      - uses: actions/setup-dotnet@v4\n        with:\n          dotnet-version: 9.0.x\n".to_owned(),
        Toolchain::Swift => String::new(),
        Toolchain::Node => node_setup(project, facts.package_manager, &install),
        _ => {
            let python = format!("{STEP}Set up Python\n        uses: actions/setup-python@v6\n        with:\n          python-version: \"{}\"\n", project.language_version);
            match project.build_tool {
                BuildTool::Uv => format!("{python}{STEP}Set up uv\n        uses: astral-sh/setup-uv@v7\n{}", install("uv sync --locked --group ward")),
                BuildTool::Poetry => format!("{python}{STEP}Install Poetry\n        run: pipx install poetry\n{}", install("poetry check --lock && poetry install --with ward")),
                _ => format!("{python}{}", install("python -m venv .venv && if [ -f requirements-ward.txt ]; then .venv/bin/python -m pip install -r requirements-ward.txt; else .venv/bin/python -m pip install --group ward; fi")),
            }
        }
    }
}

fn node_setup(project: &Project, package_manager: Option<&str>, install: &dyn Fn(&str) -> String) -> String {
    if project.build_tool == BuildTool::Bun {
        return format!("{STEP}Set up Bun\n        uses: oven-sh/setup-bun@v2\n{}", install("bun install --frozen-lockfile"));
    }
    let pnpm = if project.build_tool == BuildTool::Pnpm { format!("{STEP}Set up pnpm\n        uses: pnpm/action-setup@v4\n") } else { String::new() };
    // Yarn 1 has no --immutable; it is the default when packageManager names no version.
    let berry = package_manager.is_some_and(|manager| manager.starts_with("yarn@") && !manager.starts_with("yarn@1."));
    let frozen = match project.build_tool {
        BuildTool::Pnpm => "pnpm install --frozen-lockfile",
        BuildTool::Yarn if berry => "yarn install --immutable",
        BuildTool::Yarn => "yarn install --frozen-lockfile",
        _ => "npm ci",
    };
    format!("{pnpm}{STEP}Set up Node\n        uses: actions/setup-node@v5\n        with:\n          node-version: \"{}\"\n          cache: {}\n{}", project.language_version, project.build_executable(), install(frozen))
}

fn ward_steps(version: &str, sarif: &str, category: &str) -> String {
    let pinned = if version == "dev" { String::new() } else { format!("          WARD_VERSION: v{version}\n") };
    format!(
        "{STEP}Install Ward\n        env:\n{pinned}          WARD_INSTALL_DIR: ${{{{ runner.temp }}}}/ward/bin\n        run: |\n          curl -fsSL https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.sh | sh\n          echo \"$WARD_INSTALL_DIR\" >> \"$GITHUB_PATH\"\n{STEP}Run quality gates\n        run: ward check --profile ci --format sarif --output ward.sarif\n{STEP}Upload SARIF to code scanning\n        if: >-\n          always()\n          && github.event_name == 'pull_request'\n          && github.event.pull_request.head.repo.full_name == github.repository\n          && hashFiles('{}') != ''\n        uses: github/codeql-action/upload-sarif@v4\n        with:\n          sarif_file: {sarif}\n          category: {category}\n",
        sarif.replace('\'', "''")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{Framework, Language};
    use std::path::PathBuf;

    #[test]
    fn a_nested_project_gets_its_own_file_paths_and_category() {
        let mut project = Project::new(PathBuf::from("/r/services/Billing API"), Language::Python, BuildTool::Uv, Framework::None);
        project.repository_root = PathBuf::from("/r");
        let section = workflow(&project, &[GateOption::native("vulnerabilities", "")], &Facts { version: "dev", package_manager: None, runtime_jdk: None });
        assert_eq!(section.file, PathBuf::from("/r/.github/workflows/ward-services-billing-api.yml"));
        assert!(section.body.contains("working-directory: 'services/Billing API'") && section.body.contains("path: services/Billing API/.ward/cache/vulnerabilities"));
        assert!(!section.body.contains("WARD_VERSION") && validate("gitlab").is_err());
    }

    #[test]
    fn node_setup_installs_with_the_frozen_lockfile_command_of_its_package_manager() {
        let install = |command: &str| format!("run {command}");
        let setup = |tool: BuildTool, manager: Option<&str>| node_setup(&Project::new(PathBuf::from("/p"), Language::TypeScript, tool, Framework::None), manager, &install);
        assert!(setup(BuildTool::Bun, None).contains("setup-bun") && setup(BuildTool::Bun, None).ends_with("run bun install --frozen-lockfile"));
        assert!(setup(BuildTool::Pnpm, None).contains("pnpm/action-setup") && setup(BuildTool::Pnpm, None).contains("run pnpm install --frozen-lockfile"));
        assert!(setup(BuildTool::Yarn, Some("yarn@4.1.0")).contains("run yarn install --immutable"));
        assert!(setup(BuildTool::Yarn, Some("yarn@1.22.0")).contains("run yarn install --frozen-lockfile"));
        assert!(setup(BuildTool::Npm, None).contains("run npm ci") && !setup(BuildTool::Npm, None).contains("pnpm"));
    }
}
