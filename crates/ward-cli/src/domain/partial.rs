//! Deciding, for edited paths, which checks to skip, narrow or run in full (`PartialCheckPlan`).

use crate::domain::config::{AnalysisSettings, GateConfiguration, PartialGateConfiguration};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What asked for a partial run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartialRun<'a> {
    /// The `edit` profile alone, the check after an edit: the `ward` check analyses the edited
    /// files. `configuration_files` names the build and type configuration that its analysis
    /// reads, as file names or `*` and a suffix.
    AfterEdit { configuration_files: &'a BTreeSet<String> },
    /// Any other profile, such as those of the Git hooks: the `ward` check analyses everything.
    Profiles,
}

/// What a partial run narrows an in-process check to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Focus {
    /// Nothing: the whole check.
    #[default]
    Project,
    /// The whole check runs, and only the findings in these files are reported.
    Report(Vec<String>),
    /// Only these files are checked.
    Analyse(Vec<String>),
}

impl Focus {
    /// The root-relative paths the check narrows to; none for the whole check.
    pub fn paths(&self) -> &[String] {
        match self {
            Focus::Project => &[],
            Focus::Report(paths) | Focus::Analyse(paths) => paths,
        }
    }
}

/// How a partial check runs one gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Skip,
    Full,
    Narrow,
}

/// The decision for one gate: `args` are appended to its command when narrowed, and `focus`
/// says how an in-process gate narrows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatePlan {
    pub gate: String,
    pub scope: Scope,
    pub args: Vec<String>,
    pub focus: Focus,
}

impl GatePlan {
    fn of(gate: &str, scope: Scope) -> GatePlan {
        GatePlan { gate: gate.to_owned(), scope, args: Vec::new(), focus: Focus::Project }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialCheckPlan {
    pub gates: Vec<GatePlan>,
}

/// File system questions the plan asks.
pub trait PathExistence {
    fn exists(&self, path: &Path) -> bool;
    /// The path with symbolic links resolved in its nearest existing ancestor.
    fn canonical(&self, path: &Path) -> PathBuf;
}

/// An edited path inside the project root.
struct EditedPath {
    relative: String,
    name: String,
    exists: bool,
}

/// The check type whose rules over the whole project need every file.
const WARD_TYPE: &str = "ward";

/// The files that configure a `ward` check, besides its `rules-file`: an edit of one runs it in full.
const WARD_FILES: [&str; 3] = ["ward.toml", "ward-rules.toml", "ward-architecture.toml"];

/// The gates that run inside Ward narrow to the edited paths themselves, not to arguments.
const IN_PROCESS_TYPES: [&str; 3] = ["ward", "ward-format", "secrets"];

impl PartialCheckPlan {
    pub fn create(
        root: &Path,
        configurations: &[GateConfiguration],
        edited: &[PathBuf],
        existence: &dyn PathExistence,
        run: PartialRun<'_>,
    ) -> PartialCheckPlan {
        let paths = normalise(root, edited, existence);
        let gates = configurations
            .iter()
            .map(|configuration| decide(configuration, &paths, edited.is_empty(), run))
            .collect();
        PartialCheckPlan { gates }
    }

    /// An `edit` run without edited paths: a check with a `paths` table is skipped, any other
    /// check runs in full.
    pub fn without_paths(configurations: &[GateConfiguration]) -> PartialCheckPlan {
        let gates = configurations
            .iter()
            .map(|configuration| {
                let scope = if configuration.partial.is_none() { Scope::Full } else { Scope::Skip };
                GatePlan::of(&configuration.name, scope)
            })
            .collect();
        PartialCheckPlan { gates }
    }

    pub fn plan_of(&self, gate: &str) -> Option<&GatePlan> {
        self.gates.iter().find(|plan| plan.gate == gate)
    }

    pub fn count(&self, scope: Scope) -> usize {
        self.gates.iter().filter(|plan| plan.scope == scope).count()
    }
}

fn normalise(root: &Path, edited: &[PathBuf], existence: &dyn PathExistence) -> Vec<EditedPath> {
    let absolute_root = existence.canonical(root);
    let mut paths: Vec<EditedPath> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    for path in edited {
        let canonical = existence.canonical(path);
        if seen.contains(&canonical) || !canonical.starts_with(&absolute_root) {
            continue;
        }
        let relative = canonical.strip_prefix(&absolute_root).unwrap_or(&canonical);
        paths.push(EditedPath {
            relative: relative.to_string_lossy().replace('\\', "/"),
            name: canonical.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            exists: existence.exists(&canonical),
        });
        seen.push(canonical);
    }
    paths
}

/// The `paths` table of the check. After an edit, a `ward` check without one matches every file.
fn table<'a>(configuration: &'a GateConfiguration, run: PartialRun<'_>) -> Option<Cow<'a, PartialGateConfiguration>> {
    match (&configuration.partial, run) {
        (Some(written), _) => Some(Cow::Borrowed(written)),
        (None, PartialRun::AfterEdit { configuration_files }) if configuration.gate_type == WARD_TYPE => {
            Some(Cow::Owned(after_edit_table(&configuration.analysis, configuration_files)))
        }
        (None, _) => None,
    }
}

/// Every file is checked; an edit of a configuration file runs the whole check.
fn after_edit_table(analysis: &AnalysisSettings, configuration_files: &BTreeSet<String>) -> PartialGateConfiguration {
    let settings = [&analysis.rules_file, &analysis.architecture_file, &analysis.java_classpath];
    let named = settings.into_iter().flatten().map(|file| file.trim_start_matches("./").replace('\\', "/"));
    let anywhere = configuration_files.iter().map(|name| format!("**/{name}"));
    PartialGateConfiguration {
        matches: vec!["**".to_owned()],
        full: WARD_FILES.iter().map(|file| (*file).to_owned()).chain(named).chain(anywhere).collect(),
        args: Vec::new(),
        item: String::new(),
        separator: None,
        command: Vec::new(),
    }
}

fn decide(configuration: &GateConfiguration, paths: &[EditedPath], no_paths: bool, run: PartialRun<'_>) -> GatePlan {
    let name = configuration.name.as_str();
    let Some(partial) = table(configuration, run).filter(|_| !no_paths) else {
        return GatePlan::of(name, Scope::Full);
    };
    if paths.iter().any(|path| matches_any(&partial.full, &path.relative)) {
        return GatePlan::of(name, Scope::Full);
    }
    let relevant: Vec<&EditedPath> =
        paths.iter().filter(|path| matches_any(&partial.matches, &path.relative)).collect();
    if relevant.is_empty() {
        return GatePlan::of(name, Scope::Skip);
    }
    if IN_PROCESS_TYPES.contains(&configuration.gate_type.as_str()) {
        let focus = focus_of(&configuration.gate_type, relevant.iter().map(|path| path.relative.clone()).collect(), run);
        return GatePlan { focus, ..GatePlan::of(name, Scope::Narrow) };
    }
    narrowed_by_arguments(name, &partial, &relevant)
}

/// Outside the check after an edit, a `ward` check analyses everything and only reports on `paths`:
/// its rules over the whole project need every file, and no other run is sure to follow.
fn focus_of(gate_type: &str, paths: Vec<String>, run: PartialRun<'_>) -> Focus {
    if gate_type == WARD_TYPE && run == PartialRun::Profiles {
        Focus::Report(paths)
    } else {
        Focus::Analyse(paths)
    }
}

fn narrowed_by_arguments(name: &str, partial: &PartialGateConfiguration, relevant: &[&EditedPath]) -> GatePlan {
    let existing: Vec<&&EditedPath> = relevant.iter().filter(|path| path.exists).collect();
    let items = items(&partial.item, &existing);
    if partial.args.is_empty() || items.is_empty() {
        return GatePlan::of(name, Scope::Full);
    }
    GatePlan { args: render(partial, &items), ..GatePlan::of(name, Scope::Narrow) }
}

/// One item per edited path, passed once. A `{package}` item has no package to name here.
fn items(item: &str, paths: &[&&EditedPath]) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for path in paths.iter().filter(|_| !item.contains("{package}")) {
        let rendered = item.replace("{path}", &path.relative).replace("{name}", &path.name);
        if !items.contains(&rendered) {
            items.push(rendered);
        }
    }
    items
}

fn render(partial: &PartialGateConfiguration, items: &[String]) -> Vec<String> {
    let mut rendered = Vec::new();
    for argument in &partial.args {
        if argument.contains("{paths}") {
            rendered.extend(substitute(argument, items, partial.separator.as_deref()));
        } else {
            rendered.push(argument.clone());
        }
    }
    rendered
}

/// One argument per item, or one argument joining the items with the separator.
fn substitute(argument: &str, items: &[String], separator: Option<&str>) -> Vec<String> {
    match separator {
        None => items.iter().map(|value| argument.replace("{paths}", value)).collect(),
        Some(separator) => vec![argument.replace("{paths}", &items.join(separator))],
    }
}

fn matches_any(patterns: &[String], path: &str) -> bool {
    patterns.iter().any(|pattern| matches_pattern(pattern, path))
}

/// A path pattern relative to the project root: `**` matches any number of directories, `*` any
/// characters within one name, and `?` one character.
pub fn matches_pattern(pattern: &str, path: &str) -> bool {
    let segments: Vec<&str> = pattern.split('/').collect();
    let names: Vec<&str> = path.split('/').collect();
    segments_match(&segments, &names)
}

fn segments_match(segments: &[&str], names: &[&str]) -> bool {
    match segments.split_first() {
        None => names.is_empty(),
        Some((&"**", rest)) => {
            segments_match(rest, names) || (!names.is_empty() && segments_match(segments, &names[1..]))
        }
        Some((segment, rest)) => match names.split_first() {
            Some((name, tail)) => glob(segment, name) && segments_match(rest, tail),
            None => false,
        },
    }
}

fn glob(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    glob_from(&pattern, &name)
}

fn glob_from(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some(('*', rest)) => (0..=name.len()).any(|skip| glob_from(rest, &name[skip..])),
        Some((&c, rest)) => {
            name.split_first().is_some_and(|(&n, tail)| (c == '?' || c == n) && glob_from(rest, tail))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::LazyLock;

    struct Files(HashSet<&'static str>);

    impl PathExistence for Files {
        fn exists(&self, path: &Path) -> bool {
            self.0.contains(path.to_str().unwrap())
        }
        fn canonical(&self, path: &Path) -> PathBuf {
            path.to_path_buf()
        }
    }

    fn partial(matches: &[&str], full: &[&str], args: &[&str]) -> PartialGateConfiguration {
        let owned = |values: &[&str]| values.iter().map(|v| (*v).to_owned()).collect();
        PartialGateConfiguration {
            matches: owned(matches),
            full: owned(full),
            args: owned(args),
            item: "{path}".to_owned(),
            separator: None,
            command: Vec::new(),
        }
    }

    fn gate(name: &str, gate_type: &str, partial: Option<PartialGateConfiguration>) -> GateConfiguration {
        GateConfiguration { gate_type: gate_type.to_owned(), partial, ..GateConfiguration::simple(name, true, &["x"]) }
    }

    fn plan(gates: &[GateConfiguration], edited: &[&str], existing: &[&'static str]) -> PartialCheckPlan {
        let edited: Vec<PathBuf> = edited.iter().map(PathBuf::from).collect();
        planned(gates, &edited, existing, after_edit())
    }

    fn after_edit() -> PartialRun<'static> {
        static NAMES: LazyLock<BTreeSet<String>> = LazyLock::new(|| ["pom.xml", "*.csproj"].map(str::to_owned).into());
        PartialRun::AfterEdit { configuration_files: &NAMES }
    }

    fn planned(gates: &[GateConfiguration], edited: &[PathBuf], existing: &[&'static str], run: PartialRun<'_>) -> PartialCheckPlan {
        PartialCheckPlan::create(Path::new("/p"), gates, edited, &Files(existing.iter().copied().collect()), run)
    }

    fn scopes(gates: &[GateConfiguration], edited: &str, run: PartialRun<'_>) -> Vec<(Scope, Focus)> {
        let planned = planned(gates, &[PathBuf::from(edited)], &[], run);
        planned.gates.into_iter().map(|gate| (gate.scope, gate.focus)).collect()
    }

    #[test]
    fn patterns_follow_the_documented_wildcards() {
        assert!(matches_pattern("**/*.py", "a/b/c.py"));
        assert!(matches_pattern("**/*.py", "c.py"));
        assert!(matches_pattern("src/*/x.py", "src/m/x.py"));
        assert!(matches_pattern("a?c", "abc"));
        assert!(matches_pattern("docs/**", "docs/a/b.md"));
        assert!(!matches_pattern("src/*.py", "src/a/b.py"));
        assert!(!matches_pattern("a?c", "ac"));
        assert!(!matches_pattern("*.py", "a/b.py"));
        assert!(!matches_pattern("a/b", "a"));
        assert!(!matches_pattern("**/*.{py,rs}", "a.py"));
    }

    #[test]
    fn a_check_without_a_paths_table_or_without_edited_paths_runs_in_full() {
        let gates = [gate("a", "command", None), gate("b", "command", Some(partial(&["**"], &[], &["{paths}"])))];
        assert_eq!(plan(&gates, &["/p/x.py"], &[]).gates[0].scope, Scope::Full);
        assert_eq!(plan(&gates, &[], &[]).gates[1].scope, Scope::Full);
    }

    #[test]
    fn edited_paths_that_match_nothing_skip_and_a_full_match_runs_in_full() {
        let gates = [gate("a", "command", Some(partial(&["**/*.py"], &["lint.cfg"], &["{paths}"])))];
        assert_eq!(plan(&gates, &["/p/readme.md"], &[]).gates[0].scope, Scope::Skip);
        assert_eq!(plan(&gates, &["/p/lint.cfg", "/p/readme.md"], &[]).gates[0].scope, Scope::Full);
        assert_eq!(plan(&gates, &["/elsewhere/a.py"], &[]).gates[0].scope, Scope::Skip);
    }

    #[test]
    fn matching_existing_paths_narrow_the_arguments() {
        let gates = [gate("a", "command", Some(partial(&["**/*.py"], &[], &["--files", "{paths}"])))];
        let planned = plan(&gates, &["/p/a.py", "/p/a.py", "/p/b.py"], &["/p/a.py", "/p/b.py"]);
        assert_eq!(planned.gates[0].scope, Scope::Narrow);
        assert_eq!(planned.gates[0].args, ["--files", "a.py", "b.py"]);
    }

    #[test]
    fn the_separator_joins_the_items_and_the_name_placeholder_is_filled() {
        let mut table = partial(&["**"], &[], &["--only={paths}"]);
        table.separator = Some(",".to_owned());
        table.item = "{name}".to_owned();
        let planned = plan(&[gate("a", "command", Some(table))], &["/p/x/a.py", "/p/y/b.py"], &["/p/x/a.py", "/p/y/b.py"]);
        assert_eq!(planned.gates[0].args, ["--only=a.py,b.py"]);
    }

    #[test]
    fn deleted_files_arguments_less_tables_and_package_items_run_in_full() {
        let deleted = gate("a", "command", Some(partial(&["**"], &[], &["{paths}"])));
        assert_eq!(plan(&[deleted], &["/p/a.py"], &[]).gates[0].scope, Scope::Full);
        let no_args = gate("a", "command", Some(partial(&["**"], &[], &[])));
        assert_eq!(plan(&[no_args], &["/p/a.py"], &["/p/a.py"]).gates[0].scope, Scope::Full);
        let mut table = partial(&["**"], &[], &["{paths}"]);
        table.item = "{package}".to_owned();
        assert_eq!(plan(&[gate("a", "command", Some(table))], &["/p/a.py"], &["/p/a.py"]).gates[0].scope, Scope::Full);
    }

    #[test]
    fn in_process_gates_narrow_to_the_paths_themselves() {
        let gates = [gate("f", "ward-format", Some(partial(&["**/*.py"], &[], &[])))];
        let planned = plan(&gates, &["/p/a.py", "/p/b.md"], &["/p/a.py"]);
        assert_eq!((planned.gates[0].scope, planned.gates[0].focus.clone()), narrowed_to("a.py"));
        assert_eq!(planned.count(Scope::Narrow), 1);
        assert_eq!(planned.plan_of("f").map(|p| p.scope), Some(Scope::Narrow));
        assert!(planned.plan_of("zzz").is_none());
    }

    fn narrowed_to(path: &str) -> (Scope, Focus) {
        (Scope::Narrow, Focus::Analyse(vec![path.to_owned()]))
    }

    fn unnarrowed(scope: Scope) -> (Scope, Focus) {
        (scope, Focus::Project)
    }

    #[test]
    fn after_an_edit_a_ward_check_without_a_paths_table_narrows_to_the_edited_files() {
        let gates = [gate("w", "ward", None)];
        assert_eq!(scopes(&gates, "/p/src/a.py", after_edit()), [narrowed_to("src/a.py")]);
        assert_eq!(scopes(&gates, "/p/readme.md", after_edit()), [narrowed_to("readme.md")]);
        assert_eq!(scopes(&gates, "/elsewhere/a.py", after_edit()), [unnarrowed(Scope::Skip)]);
    }

    #[test]
    fn after_an_edit_of_a_configuration_file_a_ward_check_without_a_paths_table_runs_in_full() {
        let mut ward = gate("w", "ward", None);
        ward.analysis.rules_file = Some("./config/rules.toml".to_owned());
        ward.analysis.architecture_file = Some("config/layers.toml".to_owned());
        ward.analysis.java_classpath = Some("classpath.txt".to_owned());
        let gates = [ward];
        let files = ["ward.toml", "ward-rules.toml", "ward-architecture.toml", "config/rules.toml", "config/layers.toml", "classpath.txt", "pom.xml", "core/pom.xml", "src/App/App.csproj"];
        for file in files {
            assert_eq!(scopes(&gates, &format!("/p/{file}"), after_edit()), [unnarrowed(Scope::Full)], "{file}");
        }
    }

    #[test]
    fn after_an_edit_a_paths_table_that_the_project_wrote_is_used_as_written() {
        let gates = [gate("w", "ward", Some(partial(&["src/**"], &["x.cfg"], &[])))];
        assert_eq!(scopes(&gates, "/p/src/a.py", after_edit()), [narrowed_to("src/a.py")]);
        assert_eq!(scopes(&gates, "/p/a.py", after_edit()), [unnarrowed(Scope::Skip)]);
        assert_eq!(scopes(&gates, "/p/ward.toml", after_edit()), [unnarrowed(Scope::Skip)]);
        assert_eq!(scopes(&gates, "/p/x.cfg", after_edit()), [unnarrowed(Scope::Full)]);
    }

    #[test]
    fn a_run_of_other_profiles_analyses_the_whole_project_and_a_table_only_filters_the_report() {
        let gates = [gate("w", "ward", None), gate("t", "ward", Some(partial(&["src/**"], &["x.cfg"], &[])))];
        let whole = unnarrowed(Scope::Full);
        let filtered = (Scope::Narrow, Focus::Report(vec!["src/a.py".to_owned()]));
        assert_eq!(scopes(&gates, "/p/src/a.py", PartialRun::Profiles), [whole.clone(), filtered]);
        assert_eq!(scopes(&gates, "/p/a.py", PartialRun::Profiles), [whole.clone(), unnarrowed(Scope::Skip)]);
        assert_eq!(scopes(&gates, "/p/x.cfg", PartialRun::Profiles), [whole.clone(), whole]);
    }

    #[test]
    fn only_the_ward_type_changes_with_the_kind_of_run() {
        let table = || Some(partial(&["**"], &[], &[]));
        let gates = [gate("s", "secrets", table()), gate("f", "ward-format", table()), gate("c", "command", None), gate("x", "secrets", None)];
        for run in [after_edit(), PartialRun::Profiles] {
            let full = unnarrowed(Scope::Full);
            assert_eq!(scopes(&gates, "/p/a.py", run), [narrowed_to("a.py"), narrowed_to("a.py"), full.clone(), full]);
        }
    }

    #[test]
    fn an_edit_without_paths_skips_checks_with_a_paths_table() {
        let gates = [gate("a", "command", None), gate("b", "command", Some(partial(&["**"], &[], &[])))];
        let planned = PartialCheckPlan::without_paths(&gates);
        assert_eq!((planned.gates[0].scope, planned.gates[1].scope), (Scope::Full, Scope::Skip));
    }
}
