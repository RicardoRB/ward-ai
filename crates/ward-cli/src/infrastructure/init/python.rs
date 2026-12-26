//! The Python files init changes: the `ward` dependency group of pyproject.toml (or
//! requirements-ward.txt), the lock and install commands of uv, Poetry or pip, mypy.ini and
//! .coveragerc, and the packages the strict architecture tables name.

use super::on_path;
use super::sections::restore_file;
use crate::domain::agent::{FileAction, PlannedFileChange};
use crate::domain::doctor::python_incompatibility;
use crate::domain::init::{layers, marker, Approval, BuildFileChange, ConfigTarget, GateOption, Preset, ToolchainSetup};
use crate::domain::process::CommandExecutor;
use crate::domain::project::{BuildTool, Framework, Project};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const GROUP: &str = "ward";
const PYPROJECT: &str = "pyproject.toml";
const REQUIREMENTS: &str = "requirements-ward.txt";
const VENV_PYTHON: &str = ".venv/bin/python";
const TAIL_LINES: usize = 6;
const MIN_FEATURES: usize = 2;
const SRC_NOTE: &str = "src/ layout without [build-system]: pip will not install the package, so tests cannot import it. Add a [build-system] table to pyproject.toml.";
const PYTEST_FLASK: &str = "pytest-flask";
const NOT_ROOT: [&str; 2] = ["tests", "test"];
/// The tools init pins, `(name, version)`; every one supports Python 3.11 to 3.14.
const PACKAGES: [(&str, &str); 8] = [("mypy", "2.4.0"), ("pytest", "9.1.1"), ("coverage", "7.16.2"), ("mutmut", "3.8.0"), ("pytest-django", "4.14.0"), ("django-stubs", "6.1.2"), ("httpx", "0.28.1"), (PYTEST_FLASK, "1.3.0")];
const MYPY_STANDARD: &str = "[mypy]\nexclude = (^|/)(\\.venv|\\.ward|mutants)/\nwarn_unused_ignores = True\n";
const MYPY_STRICT: &str = "[mypy]\nexclude = (^|/)(\\.venv|\\.ward|mutants)/\nstrict = True\n";
const COVERAGE_STANDARD: &str = "[run]\nomit =\n    .venv/*\n    .ward/*\n    mutants/*\n\n[report]\nshow_missing = True\n";
const COVERAGE_STRICT: &str = "[run]\nbranch = True\nomit =\n    .venv/*\n    .ward/*\n    mutants/*\n\n[report]\nshow_missing = True\n";
const PYDANTIC_MYPY: &str = "plugins = pydantic.mypy\n\n[pydantic-mypy]\ninit_typed = True\nwarn_required_dynamic_aliases = True\n";

pub struct PythonSetup {
    executor: Rc<dyn CommandExecutor>,
}

/// The oldest pip that init works with, as major and minor.
const PIP_MINIMUM: (u32, u32) = (25, 1);

impl PythonSetup {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> PythonSetup {
        PythonSetup { executor }
    }

    /// Why init cannot install the group: an unsupported Python, an old manager
    /// or a declared tool of another major.
    fn problems(&self, project: &Project) -> Result<Vec<String>, String> {
        let mut problems: Vec<String> = python_incompatibility(project).into_iter().collect();
        let root = &project.root;
        let manager = match project.build_tool {
            BuildTool::Poetry => Some((vec!["poetry", "--version"], "Poetry", (2, 2), "2.2")),
            BuildTool::Pip if root.join(PYPROJECT).is_file() => Some((vec![VENV_PYTHON, "-m", "pip", "--version"], "pip", PIP_MINIMUM, "25.1")),
            _ => None,
        };
        if let Some((command, name, floor, minimum)) = manager {
            problems.extend(self.too_old(root, &command, name, floor, minimum));
        }
        if let Some(text) = read(&root.join(PYPROJECT)) {
            problems.extend(outside_range(&parse(&text)?, &locked(root)));
        }
        Ok(problems)
    }

    fn too_old(&self, root: &Path, command: &[&str], manager: &str, floor: (u32, u32), minimum: &str) -> Option<String> {
        let command: Vec<String> = command.iter().map(|word| (*word).to_owned()).collect();
        let result = self.executor.execute(&command, root);
        if !result.succeeded() {
            return None;
        }
        let captures = Regex::new("(\\d+)\\.(\\d+)").ok()?.captures(&result.stdout)?;
        let (major, minor): (u32, u32) = (captures[1].parse().ok()?, captures[2].parse().ok()?);
        ((major, minor) < floor).then(|| format!("{manager} {} is too old; Ward needs {manager} {minimum} or newer to install the {GROUP} group. Upgrade {manager} and run init again.", &captures[0]))
    }

    fn edit(&self, project: &Project, gates: &[GateOption]) -> Result<Edit, String> {
        let root = &project.root;
        let pyproject = root.join(PYPROJECT).is_file();
        let file = root.join(if pyproject { PYPROJECT } else { REQUIREMENTS });
        let original = read(&file);
        let parsed = if pyproject { Some(parse(original.as_deref().unwrap_or_default())?) } else { None };
        let declared = parsed.as_ref().map_or_else(|| requirement_names(root), declared);
        let missing: Vec<(&str, &str)> = missing(gates, project.framework).into_iter().filter(|(name, _)| !declared.contains(*name)).filter(|(name, _)| *name != PYTEST_FLASK || has_app_factory(project)).collect();
        let build_system = parsed.as_ref().is_some_and(|table| table.contains_key("build-system"));
        let requirements: Vec<String> = missing.iter().map(|(name, version)| format!("{name}=={version}")).collect();
        let edited = match (&missing[..], pyproject) {
            ([], _) => original.clone(),
            (_, true) => Some(with_group(original.as_deref().unwrap_or_default(), &requirements)?),
            (_, false) => Some(with_requirements(original.as_deref(), &requirements)),
        };
        Ok(Edit { file, pyproject, build_system, original, edited, missing: missing.iter().map(|(name, _)| (*name).to_owned()).collect(), requirements })
    }

    /// Creates the `.venv` a pip project lacks; on failure returns the next step for the user, as the
    /// files are already written and the install cannot run.
    fn create_venv(&self, project: &Project, commands: &[Vec<String>]) -> Option<String> {
        if project.build_tool != BuildTool::Pip || project.root.join(".venv").is_dir() {
            return None;
        }
        let create: Vec<String> = ["python3", "-m", "venv", ".venv"].iter().map(|word| (*word).to_owned()).collect();
        let result = self.executor.execute(&create, &project.root);
        log::info!("event=python-venv-create exit={}", result.exit_code);
        if result.succeeded() {
            return None;
        }
        let steps: Vec<String> = std::iter::once(&create).chain(commands).map(|command| format!("`{}`", command.join(" "))).collect();
        Some(format!("Could not create .venv, so the tools are not installed. Run {} yourself.", steps.join(", then ")))
    }

    fn install(&self, project: &Project, commands: &[Vec<String>]) -> Result<(), String> {
        for command in commands {
            log::info!("event=python-install-start manager={}", project.build_executable());
            let result = self.executor.execute(command, &project.root);
            log::info!("event=python-install-complete exit={}", result.exit_code);
            if result.exit_code != 0 {
                let lines: Vec<&str> = result.stderr.trim().lines().collect();
                let tail = if lines.is_empty() { String::new() } else { format!("\n{}", lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n")) };
                return Err(format!("`{}` failed with exit code {}; the files init changed were restored.{tail}", command.join(" "), result.exit_code));
            }
        }
        Ok(())
    }
}

struct Edit {
    file: PathBuf,
    pyproject: bool,
    build_system: bool,
    original: Option<String>,
    edited: Option<String>,
    missing: Vec<String>,
    requirements: Vec<String>,
}

impl PythonSetup {
    fn plan_group(&self, project: &Project, gates: &[GateOption]) -> Result<PlannedFileChange, String> {
        let edit = self.edit(project, gates)?;
        let problems = self.problems(project)?;
        if !problems.is_empty() {
            return Ok(PlannedFileChange { file: edit.file, action: FileAction::Conflict, details: problems });
        }
        if edit.missing.is_empty() {
            return Ok(PlannedFileChange::new(edit.file, FileAction::Unchanged));
        }
        let mut details: Vec<String> = edit.requirements.iter().map(|requirement| format!("add {requirement} to the {GROUP} group")).collect();
        if project.build_tool == BuildTool::Pip && !project.root.join(".venv").is_dir() {
            details.push("run python3 -m venv .venv".to_owned());
        }
        details.extend(commands(project, &edit).iter().map(|command| format!("run {}", command.join(" "))));
        if project.build_tool == BuildTool::Pip && edit.pyproject && !edit.build_system && project.root.join("src").is_dir() {
            details.push(SRC_NOTE.to_owned());
        }
        Ok(PlannedFileChange { file: edit.file, action: FileAction::Modify, details })
    }

    fn apply_group(&self, project: &Project, gates: &[GateOption]) -> Result<BuildFileChange, String> {
        if let Some(problem) = self.problems(project)?.into_iter().next() {
            return Err(problem);
        }
        let edit = self.edit(project, gates)?;
        if edit.missing.is_empty() {
            return Ok(BuildFileChange::default());
        }
        let mut restore = vec![(edit.file.clone(), edit.original.clone())];
        let lock = match project.build_tool {
            BuildTool::Uv => Some(project.root.join("uv.lock")),
            BuildTool::Poetry => Some(project.root.join("poetry.lock")),
            _ => None,
        };
        if let Some(lock) = lock {
            restore.push((lock.clone(), read(&lock)));
        }
        let mut change = BuildFileChange { heading: "Updated the Python ward dependency group with tools:".to_owned(), tools: edit.missing.clone(), warnings: Vec::new(), restore };
        fs::write(&edit.file, edit.edited.as_deref().unwrap_or_default()).map_err(|error| format!("Could not write {}: {error}", edit.file.display()))?;
        log::info!("event=python-dependencies-added count={}", edit.missing.len());
        let commands = commands(project, &edit);
        if let Some(warning) = self.create_venv(project, &commands) {
            change.warnings.push(warning);
            return Ok(change);
        }
        if let Err(message) = self.install(project, &commands) {
            log::info!("event=python-rollback");
            for (file, original) in &change.restore {
                restore_file(file, original.as_deref())?;
            }
            return Err(message);
        }
        Ok(change)
    }
}

impl ToolchainSetup for PythonSetup {
    fn runner_available(&self, project: &Project) -> bool {
        let executable = if project.build_tool == BuildTool::Pip { "python3" } else { project.build_executable() };
        on_path(executable)
    }

    fn plan_build(&self, project: &Project, gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<Vec<PlannedFileChange>, String> {
        Ok(vec![self.plan_group(project, gates)?])
    }

    fn apply_build(&self, project: &Project, gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<BuildFileChange, String> {
        self.apply_group(project, gates)
    }

    fn user_config(&self, root: &Path, tool: &str) -> Option<PathBuf> {
        let (files, table, section): (&[&str], &[&str], &str) = match tool {
            "mypy" => (&["mypy.ini", ".mypy.ini"], &["tool", "mypy"], "mypy"),
            "coverage" => (&[".coveragerc"], &["tool", "coverage"], "coverage:"),
            _ => (&["pytest.ini", ".pytest.ini"], &["tool", "pytest", "ini_options"], "pytest"),
        };
        let standalone = files.iter().map(|name| root.join(name)).find(|file| read(file).is_some_and(|text| !text.starts_with("# managed-by: ward")));
        standalone.or_else(|| {
            let pyproject = root.join(PYPROJECT);
            let has_table = read(&pyproject).and_then(|text| text.parse::<toml::Table>().ok()).is_some_and(|parsed| lookup(&parsed, table).is_some());
            has_table.then_some(pyproject)
        }).or_else(|| ["setup.cfg", "tox.ini"].iter().map(|name| root.join(name)).find(|file| read(file).is_some_and(|text| has_section(&text, section))))
    }

    fn config_targets(&self, project: &Project, preset: Option<Preset>, gates: &[GateOption]) -> Vec<ConfigTarget> {
        let ids: Vec<&str> = gates.iter().map(|gate| gate.id.as_str()).collect();
        let (root, marker, strict) = (&project.root, marker(preset), Preset::strict_gates(preset));
        let settings = django_settings(project);
        let mut targets = Vec::new();
        if ids.contains(&"mypy") {
            let user = self.user_config(root, "mypy");
            match user {
                Some(file) if project.framework == Framework::Django && !read(&file).unwrap_or_default().contains("mypy_django_plugin") => targets.push(ConfigTarget::Keep { file, detail: Some("mypy has no Django plugin, so it reports false errors on models. Add `plugins = mypy_django_plugin.main` and a [mypy.plugins.django-stubs] section with django_settings_module set to the settings module.".to_owned()) }),
                _ => {
                    let mut content = format!("{marker}{}", if strict { MYPY_STRICT } else { MYPY_STANDARD });
                    if project.framework == Framework::FastApi {
                        content.push_str(PYDANTIC_MYPY);
                    } else if let Some(settings) = &settings {
                        content.push_str(&format!("plugins = mypy_django_plugin.main\n\n[mypy.plugins.django-stubs]\ndjango_settings_module = \"{settings}\"\n"));
                    }
                    target(&mut targets, root, user, "mypy.ini", content, None);
                }
            }
        }
        if let Some(settings) = settings.as_ref().filter(|_| ids.contains(&"pytest") && self.user_config(root, "pytest").is_none()) {
            targets.push(ConfigTarget::Write { file: root.join("pytest.ini"), content: format!("{marker}[pytest]\nDJANGO_SETTINGS_MODULE = {settings}\n") });
        }
        if ids.contains(&"coverage") {
            let detail = "a fail_under that your coverage config sets still applies to coverage lcov, and Ward reads only the minimum of the coverage check in ward.toml";
            target(&mut targets, root, self.user_config(root, "coverage"), ".coveragerc", format!("{marker}{}", if strict { COVERAGE_STRICT } else { COVERAGE_STANDARD }), Some(detail));
        }
        targets
    }

    fn architecture(&self, project: &Project, style: &str) -> Result<(Vec<String>, Vec<String>), String> {
        let root = &project.root;
        let roots: Vec<String> = if project.framework == Framework::Django {
            packages(root).into_iter().filter(|name| !NOT_ROOT.contains(&name.as_str())).collect()
        } else {
            vec![root_package(project).ok_or("The architecture tables need the project's root package, and init finds none: keep one package under src/ or set [project] name to it.")?]
        };
        let directory = |name: &str| package_directory(root, name).strip_prefix(root).map_or_else(|_| name.to_owned(), |path| path.to_string_lossy().replace('\\', "/"));
        let cycle_roots: Vec<String> = roots.iter().map(|name| directory(name)).collect();
        let first = roots.first().cloned().unwrap_or_default();
        let base = package_directory(root, &first);
        let features: Vec<String> = match project.framework {
            Framework::Django => roots.iter().filter(|name| root.join(name).join("apps.py").is_file()).cloned().collect(),
            Framework::Flask => packages(&base).into_iter().filter(|name| defines_blueprint(&base.join(name))).collect(),
            _ => {
                let (from, forbidden) = layers(style, project.framework == Framework::FastApi);
                packages(&base).into_iter().filter(|name| !from.contains(name) && !forbidden.contains(name) && !NOT_ROOT.contains(&name.as_str())).collect()
            }
        };
        if features.len() < MIN_FEATURES {
            return Ok((cycle_roots, Vec::new()));
        }
        let independence = if project.framework == Framework::Django { features } else { features.iter().map(|feature| format!("{}/{feature}", directory(&first))).collect() };
        Ok((cycle_roots, independence))
    }
}

fn target(targets: &mut Vec<ConfigTarget>, root: &Path, user: Option<PathBuf>, name: &str, content: String, kept: Option<&str>) {
    match user {
        None => targets.push(ConfigTarget::Write { file: root.join(name), content }),
        Some(file) if !["pyproject.toml", "setup.cfg", "tox.ini"].iter().any(|shared| file == root.join(shared)) => targets.push(ConfigTarget::Keep { file, detail: kept.map(str::to_owned) }),
        Some(_) => {}
    }
}

fn commands(project: &Project, edit: &Edit) -> Vec<Vec<String>> {
    let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<String>>();
    match project.build_tool {
        BuildTool::Poetry => vec![words(&["poetry", "lock"]), words(&["poetry", "install", "--with", GROUP])],
        BuildTool::Pip if !edit.pyproject => vec![words(&[VENV_PYTHON, "-m", "pip", "install", "-r", REQUIREMENTS])],
        BuildTool::Pip => {
            let mut commands = vec![words(&[VENV_PYTHON, "-m", "pip", "install", "--group", GROUP])];
            if edit.build_system {
                commands.push(words(&[VENV_PYTHON, "-m", "pip", "install", "-e", "."]));
            }
            commands
        }
        _ => vec![words(&["uv", "sync", "--group", GROUP])],
    }
}

/// The packages the gates need, in gate order, with the framework's extra ones.
fn missing(gates: &[GateOption], framework: Framework) -> Vec<(&'static str, &'static str)> {
    let tools = |id: &str| -> &[&str] {
        match id {
            "mypy" => &["mypy"],
            "pytest" => &["pytest", "coverage"],
            "coverage" => &["coverage"],
            "mutmut" => &["mutmut"],
            _ => &[],
        }
    };
    let extra = |id: &str| -> &[&str] {
        match (framework, id) {
            (Framework::Django, "pytest") => &["pytest-django"],
            (Framework::Django, "mypy") => &["django-stubs"],
            (Framework::FastApi, "pytest") => &["httpx"],
            (Framework::Flask, "pytest") => &[PYTEST_FLASK],
            _ => &[],
        }
    };
    let mut names: Vec<&str> = Vec::new();
    for name in gates.iter().flat_map(|gate| tools(&gate.id)).chain(gates.iter().flat_map(|gate| extra(&gate.id))) {
        if !names.contains(name) {
            names.push(name);
        }
    }
    names.iter().filter_map(|name| PACKAGES.iter().find(|(known, _)| known == name).copied()).collect()
}

fn read(file: &Path) -> Option<String> {
    file.is_file().then(|| fs::read_to_string(file).ok()).flatten()
}

fn parse(text: &str) -> Result<toml::Table, String> {
    text.parse::<toml::Table>().map_err(|error| format!("pyproject.toml is not valid TOML: {}", ward_analysis_engine::application::toml_error::message(text, &error)))
}

fn lookup<'a>(table: &'a toml::Table, keys: &[&str]) -> Option<&'a toml::Value> {
    let (first, rest) = keys.split_first()?;
    rest.iter().try_fold(table.get(*first)?, |value, key| value.as_table()?.get(*key))
}

fn has_section(ini: &str, section: &str) -> bool {
    ini.lines().map(str::trim).any(|line| line.starts_with('[') && line.ends_with(']') && (line == format!("[{section}]") || (section.ends_with(':') && line.starts_with(&format!("[{section}")))))
}

/// A requirement's normalized name, as PEP 503 compares names.
fn name_of(requirement: &str) -> Option<String> {
    let found = Regex::new("^\\s*([A-Za-z0-9][A-Za-z0-9._-]*)").ok()?.captures(requirement)?.get(1)?.as_str().to_owned();
    Some(normalize(&found))
}

fn normalize(name: &str) -> String {
    Regex::new("[-_.]+").map_or_else(|_| name.to_lowercase(), |separators| separators.replace_all(&name.to_lowercase(), "-").into_owned())
}

fn strings(value: Option<&toml::Value>) -> Vec<String> {
    value.and_then(toml::Value::as_array).map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

/// Every name pyproject.toml declares: dependencies, optional and group dependencies, and Poetry's.
fn declared(table: &toml::Table) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = strings(lookup(table, &["project", "dependencies"])).iter().filter_map(|text| name_of(text)).collect();
    for path in [&["project", "optional-dependencies"][..], &["dependency-groups"][..]] {
        if let Some(groups) = lookup(table, path).and_then(toml::Value::as_table) {
            names.extend(groups.values().flat_map(|group| strings(Some(group))).filter_map(|text| name_of(&text)));
        }
    }
    let mut poetry = |dependencies: Option<&toml::Value>| {
        if let Some(dependencies) = dependencies.and_then(toml::Value::as_table) {
            names.extend(dependencies.keys().filter(|name| *name != "python").map(|name| normalize(name)));
        }
    };
    poetry(lookup(table, &["tool", "poetry", "dependencies"]));
    if let Some(groups) = lookup(table, &["tool", "poetry", "group"]).and_then(toml::Value::as_table) {
        for group in groups.values() {
            poetry(group.as_table().and_then(|group| group.get("dependencies")));
        }
    }
    names
}

/// The versions uv.lock or poetry.lock resolved, by normalized name.
fn locked(root: &Path) -> BTreeMap<String, String> {
    let table = ["uv.lock", "poetry.lock"].iter().find_map(|file| parse(&read(&root.join(file))?).ok()).unwrap_or_default();
    let packages = table.get("package").and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let text = |package: &toml::Value, key: &str| package.get(key).and_then(toml::Value::as_str).map(str::to_owned);
    packages.iter().filter_map(|package| Some((normalize(&text(package, "name")?), text(package, "version")?))).collect()
}

/// A declared tool whose locked version has another major than the one Ward verified or, without a
/// locked version, whose requirement admits no version of that major.
fn outside_range(table: &toml::Table, locked: &BTreeMap<String, String>) -> Vec<String> {
    let mut requirements: Vec<String> = strings(lookup(table, &["project", "dependencies"]));
    if let Some(groups) = lookup(table, &["dependency-groups"]).and_then(toml::Value::as_table) {
        requirements.extend(groups.values().flat_map(|group| strings(Some(group))));
    }
    let first = |name: &str| requirements.iter().find(|text| name_of(text).as_deref() == Some(name));
    PACKAGES
        .iter()
        .filter_map(|(name, version)| {
            let declared = first(&normalize(name))?;
            let major = version.split('.').next().unwrap_or_default();
            let (fits, found) = match locked.get(&normalize(name)) {
                Some(resolved) => (resolved.split('.').next() == Some(major), format!("{declared} (locked at {resolved})")),
                None => (admits(declared, major.parse().ok()?), declared.clone()),
            };
            (!fits).then(|| format!("INCOMPATIBLE {found}: Ward verified {name} {version}; declare a {major}.x version, or remove the requirement so init can pin one."))
        })
        .collect()
}

/// Whether a PEP 508 requirement admits some version of `major`; one without a version admits all.
fn admits(requirement: &str, major: u32) -> bool {
    let specifiers = requirement.split(';').next().unwrap_or_default();
    let Ok(clause) = Regex::new("(===|==|~=|!=|<=|>=|<|>)\\s*(\\d+)((?:\\.\\d+)*)") else {
        return true;
    };
    clause.captures_iter(specifiers).all(|found| {
        let bound: u32 = found[2].parse().unwrap_or(u32::MAX);
        match &found[1] {
            "!=" => true,
            "<" => major < bound || (major == bound && found[3].contains(|digit: char| ('1'..='9').contains(&digit))),
            "<=" => major <= bound,
            ">" | ">=" => bound <= major,
            _ => bound == major,
        }
    })
}

fn requirement_names(root: &Path) -> BTreeSet<String> {
    let pattern = Regex::new(".*requirements[^/]*\\.txt$").ok();
    let files = fs::read_dir(root).map(|entries| entries.flatten().map(|entry| entry.path()).collect::<Vec<_>>()).unwrap_or_default();
    files.iter().filter(|file| pattern.as_ref().is_some_and(|pattern| pattern.is_match(&file.to_string_lossy()))).filter_map(|file| read(file)).flat_map(|text| text.lines().filter_map(name_of).collect::<Vec<_>>()).collect()
}

/// pyproject.toml with the requirements added to the `ward` dependency group.
fn with_group(toml_text: &str, requirements: &[String]) -> Result<String, String> {
    let parsed = parse(toml_text)?;
    let mut entries: Vec<String> = Vec::new();
    if let Some(group) = lookup(&parsed, &["dependency-groups", GROUP]).and_then(toml::Value::as_array) {
        for item in group {
            let text = item.as_str().ok_or("The ward dependency group in pyproject.toml has an entry that is not a requirement string, so init cannot add to it. Add the tools by hand.")?;
            entries.push(text.to_owned());
        }
    }
    entries.extend(requirements.iter().filter(|entry| !entries.contains(entry)).cloned().collect::<Vec<_>>());
    let array = if entries.is_empty() { "[]".to_owned() } else { format!("[\n{}]", entries.iter().map(|entry| format!("    \"{entry}\",\n")).collect::<Vec<_>>().concat()) };
    let key = Regex::new("(?m)^ward\\s*=\\s*\\[").map_err(|error| error.to_string())?;
    let header = Regex::new("(?m)^\\[dependency-groups]\\s*$").map_err(|error| error.to_string())?;
    let edited = if let Some(found) = key.find(toml_text) {
        let close = closing_bracket(toml_text, found.end() - 1)?;
        format!("{}{GROUP} = {array}{}", &toml_text[..found.start()], &toml_text[close + 1..])
    } else if let Some(found) = header.find(toml_text) {
        format!("{}\n{GROUP} = {array}{}", &toml_text[..found.end()], &toml_text[found.end()..])
    } else {
        let separator = if toml_text.is_empty() || toml_text.ends_with('\n') { "\n" } else { "\n\n" };
        format!("{toml_text}{separator}[dependency-groups]\n{GROUP} = {array}\n")
    };
    let written = strings(lookup(&parse(&edited)?, &["dependency-groups", GROUP]));
    if written != entries {
        return Err("init could not write the ward dependency group to pyproject.toml; add the tools by hand.".to_owned());
    }
    Ok(edited)
}

fn closing_bracket(text: &str, open: usize) -> Result<usize, String> {
    let (mut quoted, mut depth) = (false, 0_i32);
    for (index, character) in text.char_indices().skip_while(|(index, _)| *index < open) {
        match character {
            '"' => quoted = !quoted,
            '[' if !quoted => depth += 1,
            ']' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Ok(index);
                }
            }
            _ => {}
        }
    }
    Err("pyproject.toml has an unclosed ward dependency group.".to_owned())
}

fn with_requirements(existing: Option<&str>, requirements: &[String]) -> String {
    let mut text = existing.map_or_else(|| "# managed-by: ward\n".to_owned(), str::to_owned);
    if existing.is_some_and(|existing| !existing.is_empty() && !existing.ends_with('\n')) {
        text.push('\n');
    }
    requirements.iter().for_each(|requirement| text.push_str(&format!("{requirement}\n")));
    text
}

/// The sorted names of the packages (folders with `__init__.py`) directly in `directory`.
fn packages(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory).map(|entries| entries.flatten().filter(|entry| entry.path().join("__init__.py").is_file()).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

fn package_directory(root: &Path, name: &str) -> PathBuf {
    let in_src = root.join("src").join(name);
    if in_src.is_dir() { in_src } else { root.join(name) }
}

/// The project's one root package: `[project] name`, else the only package under src/ or the root.
fn root_package(project: &Project) -> Option<String> {
    let root = &project.root;
    let src = packages(&root.join("src"));
    let top: Vec<String> = packages(root).into_iter().filter(|name| !NOT_ROOT.contains(&name.as_str())).collect();
    let named = read(&root.join(PYPROJECT)).and_then(|text| text.parse::<toml::Table>().ok()).and_then(|table| lookup(&table, &["project", "name"]).and_then(toml::Value::as_str).map(|name| name.to_lowercase().replace(['-', '.'], "_")));
    if let Some(name) = named.filter(|name| src.contains(name) || top.contains(name)) {
        return Some(name);
    }
    match (src.as_slice(), top.as_slice()) {
        ([only], _) | ([], [only]) => Some(only.clone()),
        _ => None,
    }
}

fn has_app_factory(project: &Project) -> bool {
    root_package(project).map(|name| package_directory(&project.root, &name)).filter(|directory| directory.join("__init__.py").is_file()).is_some_and(|directory| {
        let text = |file: &str| read(&directory.join(file)).unwrap_or_default();
        format!("{}{}", text("__init__.py"), text("app.py")).contains("def create_app(")
    })
}

fn defines_blueprint(directory: &Path) -> bool {
    fs::read_dir(directory).map(|entries| entries.flatten().map(|entry| entry.path()).filter(|file| file.extension().is_some_and(|extension| extension == "py")).any(|file| read(&file).is_some_and(|text| text.contains("Blueprint(")))).unwrap_or(false)
}

/// The settings module `manage.py` sets as its default, for a Django project.
fn django_settings(project: &Project) -> Option<String> {
    if project.framework != Framework::Django {
        return None;
    }
    let text = read(&project.root.join("manage.py"))?;
    Regex::new("DJANGO_SETTINGS_MODULE[\"'],\\s*[\"']([\\w.]+)").ok()?.captures(&text).map(|captures| captures[1].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_ward_group_as_0_12_4() {
        let edited = with_group("[project]\nname = \"x\"\n", &["mypy==2.4.0".to_owned()]).unwrap();
        assert_eq!(edited, "[project]\nname = \"x\"\n\n[dependency-groups]\nward = [\n    \"mypy==2.4.0\",\n]\n");
        let merged = with_group("[dependency-groups]\nward = [\"pytest==9.1.1\"]\ndev = []\n", &["mypy==2.4.0".to_owned(), "pytest==9.1.1".to_owned()]).unwrap();
        assert_eq!(merged, "[dependency-groups]\nward = [\n    \"pytest==9.1.1\",\n    \"mypy==2.4.0\",\n]\ndev = []\n");
        let header = with_group("[dependency-groups]\ndev = []\n", &["mypy==2.4.0".to_owned()]).unwrap();
        assert!(header.starts_with("[dependency-groups]\nward = [\n"), "{header}");
        assert!(with_group("[dependency-groups]\nward = [1]\n", &[]).unwrap_err().contains("not a requirement string"));
        assert_eq!(with_requirements(None, &["mypy==2.4.0".to_owned()]), "# managed-by: ward\nmypy==2.4.0\n");
        assert_eq!(with_requirements(Some("a"), &["b".to_owned()]), "a\nb\n");
    }

    #[test]
    fn a_requirement_admits_the_verified_major_or_not() {
        for fits in ["pytest", "pytest>=8", "pytest>=8.3.3,<10", "pytest==9.*", "pytest~=9.0", "pytest<9.5", "pytest!=8.1", "pytest[x]>=9; python_version < '3.8'"] {
            assert!(admits(fits, 9), "{fits}");
        }
        for differs in ["pytest==8.4.2", "pytest~=8.0", "pytest>=8,<9", "pytest<9.0", "pytest<=8.9", "pytest>=10"] {
            assert!(!admits(differs, 9), "{differs}");
        }
        assert!(admits("httpx>=0.27,<1", 0));
    }

    #[test]
    fn a_locked_version_decides_over_the_declared_range() {
        let root = std::env::temp_dir().join(format!("ward-python-locked-{}", std::process::id()));
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join("uv.lock"), "version = 1\n[[package]]\nname = \"mypy\"\nversion = \"1.18.2\"\n[[package]]\nname = \"x\"\nsource = { virtual = \".\" }\n").expect("lock");
        let found = locked(&root);
        fs::remove_dir_all(&root).expect("cleanup");
        assert_eq!(found, BTreeMap::from([("mypy".to_owned(), "1.18.2".to_owned())]));
        let table = parse("[dependency-groups]\ndev = [\"mypy\"]\n").unwrap();
        assert!(outside_range(&table, &found)[0].starts_with("INCOMPATIBLE mypy (locked at 1.18.2): "));
    }

    #[test]
    fn reads_declared_names_and_majors() {
        let table = parse("[project]\ndependencies = [\"Mypy_Extensions>=1\", \"pytest>=8\"]\n[tool.poetry.dependencies]\npython = \"^3.12\"\nDjango = \"*\"\n").unwrap();
        let names = declared(&table);
        assert!(names.contains("mypy-extensions") && names.contains("django") && !names.contains("python"));
        assert_eq!(outside_range(&table, &BTreeMap::new()), Vec::<String>::new());
        let old = BTreeMap::from([("pytest".to_owned(), "8.4.2".to_owned())]);
        assert_eq!(outside_range(&table, &old), vec!["INCOMPATIBLE pytest>=8 (locked at 8.4.2): Ward verified pytest 9.1.1; declare a 9.x version, or remove the requirement so init can pin one.".to_owned()]);
        assert!(has_section("[coverage:run]\n", "coverage:") && !has_section("[tool]\n", "mypy"));
        assert!(parse("[x").unwrap_err().starts_with("pyproject.toml is not valid TOML: "));
    }
}

/// The pinned tools init adds for the Python gates, and which of them a project already has
/// (`PythonPackageCatalogTest`).
#[cfg(test)]
mod package_contract_tests {
    use super::*;
    use crate::application::init::python::PythonTools;
    use crate::domain::project::Language;

    fn gates(ids: &[&str]) -> Vec<GateOption> {
        ids.iter().map(|id| GateOption::native(id, "")).collect()
    }

    fn requirements(ids: &[&str], framework: Framework) -> Vec<String> {
        missing(&gates(ids), framework).into_iter().map(|(name, version)| format!("{name}=={version}")).collect()
    }

    #[test]
    fn pytest_needs_coverage_as_well() {
        assert_eq!(requirements(&["pytest"], Framework::None), ["pytest==9.1.1", "coverage==7.16.2"]);
    }

    #[test]
    fn every_standard_gate_has_an_exact_pin() {
        assert_eq!(requirements(&["mypy", "pytest", "coverage"], Framework::None), ["mypy==2.4.0", "pytest==9.1.1", "coverage==7.16.2"]);
    }

    #[test]
    fn every_offered_tool_gate_and_framework_extra_has_a_pin() {
        for framework in [Framework::None, Framework::Django, Framework::FastApi, Framework::Flask] {
            let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Uv, framework);
            let offered = PythonTools { project: &project, preset: Some(Preset::Strict), available: true, user_mypy: false, user_coverage: false, pytest_settings: None }.gates();
            for gate in offered.iter().filter(|gate| ["mypy", "pytest", "mutmut"].contains(&gate.id.as_str())) {
                assert!(!missing(std::slice::from_ref(gate), framework).is_empty(), "gate {} of {} adds no pinned tool", gate.id, framework.display_name());
            }
        }
        assert_eq!(requirements(&["pytest", "mypy"], Framework::Django), ["pytest==9.1.1", "coverage==7.16.2", "mypy==2.4.0", "pytest-django==4.14.0", "django-stubs==6.1.2"]);
        assert_eq!(requirements(&["pytest"], Framework::FastApi), ["pytest==9.1.1", "coverage==7.16.2", "httpx==0.28.1"]);
        assert_eq!(requirements(&["pytest"], Framework::Flask), ["pytest==9.1.1", "coverage==7.16.2", "pytest-flask==1.3.0"]);
        assert_eq!(requirements(&["mutmut"], Framework::None), ["mutmut==3.8.0"]);
    }

    #[test]
    fn declared_tools_are_not_added_again() {
        let root = std::env::temp_dir().join(format!("ward-python-declared-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join(PYPROJECT), "[project]\nname = \"x\"\ndependencies = [\"mypy>=2\"]\n").expect("pyproject");
        let project = Project::new(root.clone(), Language::Python, BuildTool::Uv, Framework::None);
        let setup = PythonSetup::new(Rc::new(crate::infrastructure::process::ProcessCommandExecutor));
        let edit = setup.edit(&project, &gates(&["mypy", "coverage"])).expect("edit");
        fs::remove_dir_all(&root).expect("cleanup");
        assert_eq!(edit.requirements, ["coverage==7.16.2"]);
    }
}

/// A pip project without `.venv` (#1311): init creates the environment, or leaves the commands.
#[cfg(test)]
mod missing_venv_tests {
    use super::*;
    use crate::domain::process::CommandResult;
    use crate::domain::project::Language;
    use std::cell::RefCell;
    use std::time::Duration;

    /// Records every command; the commands that start with `failing` exit 1.
    struct Fake {
        failing: &'static str,
        ran: RefCell<Vec<String>>,
        venv: PathBuf,
    }

    impl CommandExecutor for Fake {
        fn execute(&self, command: &[String], _: &Path) -> CommandResult {
            self.ran.borrow_mut().push(command.join(" "));
            let failed = command.join(" ").starts_with(self.failing);
            if !failed && command.get(1).map(String::as_str) == Some("-m") && command.get(2).map(String::as_str) == Some("venv") {
                fs::create_dir_all(&self.venv).expect("venv");
            }
            CommandResult::finished(i32::from(failed), "", "", Duration::ZERO)
        }
    }

    fn pip_project(name: &str) -> Project {
        let root = std::env::temp_dir().join(format!("ward-python-venv-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join("requirements.txt"), "requests==2.32.3\n").expect("requirements");
        Project::new(root, Language::Python, BuildTool::Pip, Framework::None)
    }

    fn apply(project: &Project, failing: &'static str) -> (Result<BuildFileChange, String>, Vec<String>) {
        let executor = Rc::new(Fake { failing, ran: RefCell::default(), venv: project.root.join(".venv") });
        let result = PythonSetup::new(executor.clone()).apply_group(project, &[GateOption::native("mypy", "")]);
        let ran = executor.ran.borrow().clone();
        (result, ran)
    }

    #[test]
    fn a_pip_project_without_a_venv_is_not_a_conflict() {
        let project = pip_project("plan");
        let planned = PythonSetup::new(Rc::new(Fake { failing: "none", ran: RefCell::default(), venv: PathBuf::new() })).plan_group(&project, &[GateOption::native("mypy", "")]).expect("plan");
        fs::remove_dir_all(&project.root).expect("cleanup");
        assert_eq!(planned.action, FileAction::Modify);
        assert!(planned.details.contains(&"run python3 -m venv .venv".to_owned()), "{:?}", planned.details);
    }

    #[test]
    fn a_missing_venv_is_created_and_then_the_tools_are_installed() {
        let project = pip_project("create");
        let (result, ran) = apply(&project, "none");
        let requirements = fs::read_to_string(project.root.join(REQUIREMENTS)).unwrap_or_default();
        fs::remove_dir_all(&project.root).expect("cleanup");
        assert!(result.expect("applied").warnings.is_empty());
        assert_eq!(ran, ["python3 -m venv .venv", ".venv/bin/python -m pip install -r requirements-ward.txt"]);
        assert!(requirements.contains("mypy=="), "{requirements}");
    }

    #[test]
    fn a_failed_venv_creation_keeps_the_files_and_names_the_commands_left() {
        let project = pip_project("fails");
        let (result, ran) = apply(&project, "python3");
        let requirements = fs::read_to_string(project.root.join(REQUIREMENTS)).unwrap_or_default();
        fs::remove_dir_all(&project.root).expect("cleanup");
        let change = result.expect("init still finishes");
        assert_eq!(ran, ["python3 -m venv .venv"]);
        assert!(requirements.contains("mypy=="), "{requirements}");
        assert_eq!(change.warnings, ["Could not create .venv, so the tools are not installed. Run `python3 -m venv .venv`, then `.venv/bin/python -m pip install -r requirements-ward.txt` yourself."]);
    }

    #[test]
    fn an_existing_venv_is_not_created_again() {
        let project = pip_project("exists");
        fs::create_dir_all(project.root.join(".venv")).expect("venv");
        let (result, ran) = apply(&project, "none");
        fs::remove_dir_all(&project.root).expect("cleanup");
        assert!(result.is_ok());
        assert_eq!(ran, [".venv/bin/python -m pip install -r requirements-ward.txt"]);
    }
}
