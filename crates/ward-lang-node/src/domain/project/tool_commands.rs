//! The commands a project runs, from its `package.json` scripts and the gate commands of its
//! `ward.toml`, and the files they name. A source file that a command names, for example as
//! `--config <file>`, is an entry point: no import reaches it, the tool reads it.

use super::config_text::gate_commands;
use super::entries::{SOURCE_EXTENSIONS, resolve_from, wildcard_matches};
use super::manifests::{Manifest, names, scripts};
use super::paths::parent;
use std::collections::BTreeSet;
use ward_analysis_engine::domain::rule::ProjectFiles;

const WARD_CONFIG: &str = "ward.toml";
const QUOTES: [char; 3] = ['"', '\'', '`'];
const README: &str = "README.md";
const FENCE: &str = "```";
/// The options that name the file a tool starts from; a script that ends in one leaves the file to
/// whoever runs the script.
const INPUT_OPTIONS: [&str; 2] = ["--input", "--entry"];
const TSCONFIG_LISTS: [&str; 2] = ["files", "include"];
const WORKING_DIRECTORY: &str = "working-directory:";
const SHELL_SUFFIX: &str = ".sh";
const SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

/// A tool that reads a config file by its name when no command names it, as knip's plugin of that
/// tool does: the file counts as an entry when the tool is a dependency or a command runs it.
struct ToolConfig {
    /// The file name stem, matched at the start of a path segment.
    stem: &'static str,
    extensions: &'static [&'static str],
    package: &'static str,
    binary: &'static str,
}

const TOOL_CONFIGS: [ToolConfig; 1] = [
    // knip dependency-cruiser plugin
    ToolConfig {
        stem: ".dependency-cruiser.",
        extensions: &["js", "cjs", "mjs"],
        package: "dependency-cruiser",
        binary: "depcruise",
    },
];

/// The tokens of one command line, and the directory its relative paths start from.
#[derive(Clone)]
pub struct Command {
    directory: String,
    tokens: Vec<String>,
}

/// Every script of the manifests, and the gate commands of the root `ward.toml`.
#[must_use]
pub fn of<'m>(files: &ProjectFiles, manifests: impl IntoIterator<Item = &'m Manifest>) -> Vec<Command> {
    let mut commands: Vec<Command> = manifests
        .into_iter()
        .flat_map(|owner| scripts(&owner.manifest).into_iter().map(|script| command(&owner.directory, script)))
        .collect();
    if let Some(text) = files.text(WARD_CONFIG) {
        commands.extend(gate_commands(text).iter().map(|line| command("", line)));
    }
    commands
}

/// The command of `line`, whose relative paths start from `directory`.
#[must_use]
pub fn command(directory: &str, line: &str) -> Command {
    Command {
        directory: directory.to_owned(),
        tokens: line.split_whitespace().map(str::to_owned).collect(),
    }
}

/// The source files that a command names, as an argument or as the value of an option.
#[must_use]
pub fn sources(commands: &[Command], paths: &BTreeSet<String>) -> BTreeSet<String> {
    commands
        .iter()
        .flat_map(|command| command.tokens.iter().map(|token| resolve_from(&command.directory, clean(token))))
        .filter(|path| is_source_file(path) && paths.contains(path))
        .collect()
}

/// The source files of each folder that a `mocha` command names: the runner loads the files
/// directly in the folder, and every file below it when the command says `--recursive`.
///
/// shortcut: only mocha, and no glob in the folder argument; upgrade with the other runners' rules.
#[must_use]
pub fn test_folders(commands: &[Command], paths: &BTreeSet<String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for command in commands.iter().filter(|command| command.tokens.iter().any(|token| token == "mocha")) {
        let recursive = command.tokens.iter().any(|token| token == "--recursive");
        for folder in command.tokens.iter().filter(|token| !token.starts_with('-')).map(|token| resolve_from(&command.directory, clean(token))) {
            let prefix = format!("{folder}/");
            found.extend(
                paths
                    .iter()
                    .filter(|path| path.strip_prefix(&prefix).is_some_and(|rest| recursive || !rest.contains('/')))
                    .filter(|path| is_source_file(path))
                    .cloned(),
            );
        }
    }
    found
}

/// The source files that the command lines in the fenced code blocks of each `README.md` name,
/// resolved from the README's folder: a documented run command starts that file by hand.
#[must_use]
pub fn documented_sources(files: &ProjectFiles, paths: &BTreeSet<String>) -> BTreeSet<String> {
    sources(&documented(files), paths)
}

/// The command lines in the fenced code blocks of each `README.md`, from the README's folder.
#[must_use]
pub fn documented(files: &ProjectFiles) -> Vec<Command> {
    files
        .paths()
        .filter(|path| path.rsplit('/').next() == Some(README))
        .flat_map(|path| {
            fenced_lines(files.text(path).unwrap_or_default())
                .into_iter()
                .map(move |line| command(parent(path), line))
        })
        .collect()
}

/// The command lines of the CI workflows and composite actions: each line runs from the project
/// root and from every `working-directory` its file names.
///
/// shortcut: a line is tried against every working directory of its file, not only its step's;
/// upgrade by reading the YAML steps.
#[must_use]
pub fn workflow_commands(files: &ProjectFiles) -> Vec<Command> {
    files
        .paths()
        .filter(|path| is_workflow(path))
        .flat_map(|path| {
            let text = files.text(path).unwrap_or_default();
            let mut directories = vec![String::new()];
            directories.extend(text.lines().filter_map(working_directory));
            lines_of(text, &directories)
        })
        .collect()
}

fn is_workflow(path: &str) -> bool {
    let yaml = path.ends_with(".yml") || path.ends_with(".yaml");
    yaml && (path.starts_with(".github/workflows/") || path.starts_with(".github/actions/"))
}

fn working_directory(line: &str) -> Option<String> {
    let value = line.trim().trim_start_matches("- ").strip_prefix(WORKING_DIRECTORY)?;
    let value = value.trim().trim_matches(QUOTES);
    (!value.is_empty() && !value.contains("${{")).then(|| value.to_owned())
}

/// Each non-comment line of `text` as a command of each directory.
fn lines_of(text: &str, directories: &[String]) -> Vec<Command> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| directories.iter().map(move |directory| command(directory, line)))
        .collect()
}

/// The command lines of the shell scripts that `seeds` name, and of the scripts those name in turn:
/// a script runs from its own folder or from the project root.
#[must_use]
pub fn shell_commands(seeds: &[Command], files: &ProjectFiles) -> Vec<Command> {
    let mut reached: BTreeSet<String> = BTreeSet::new();
    let mut found: Vec<Command> = Vec::new();
    let mut pending: Vec<Command> = seeds.to_vec();
    while !pending.is_empty() {
        let scripts: Vec<String> = pending
            .iter()
            .flat_map(|command| command.tokens.iter().map(|token| resolve_from(&command.directory, clean(token))))
            .filter(|path| path.ends_with(SHELL_SUFFIX) && files.text(path).is_some() && reached.insert(path.clone()))
            .collect();
        pending = scripts
            .iter()
            .flat_map(|path| lines_of(files.text(path).unwrap_or_default(), &[parent(path).to_owned(), String::new()]))
            .collect();
        found.extend(pending.iter().cloned());
    }
    found
}

/// The lines inside the fenced code blocks of a markdown text.
fn fenced_lines(markdown: &str) -> Vec<&str> {
    let mut inside = false;
    let mut lines = Vec::new();
    for line in markdown.lines() {
        if line.trim_start().starts_with(FENCE) {
            inside = !inside;
        } else if inside {
            lines.push(line);
        }
    }
    lines
}

/// The source files that a `tsconfig` named by a command lists in its `files` and `include`: the
/// program that command compiles reads them. A `*` spans folders and `exclude` is not read.
#[must_use]
pub fn compiled_sources(commands: &[Command], files: &ProjectFiles, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let named: BTreeSet<String> = commands
        .iter()
        .flat_map(|command| command.tokens.iter().map(|token| resolve_from(&command.directory, clean(token))))
        .filter(|path| path.ends_with(".json") && files.text(path).is_some())
        .collect();
    named
        .iter()
        .filter_map(|config| Some((config, super::jsonc::parse(files.text(config)?)?)))
        .flat_map(|(config, json)| {
            TSCONFIG_LISTS
                .iter()
                .flat_map(|key| json.strings(key))
                .flat_map(|pattern| listed(parent(config), &pattern, paths))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The source files that a `files` or `include` pattern of a config in `directory` lists: a file,
/// a folder, or a glob.
fn listed(directory: &str, pattern: &str, paths: &BTreeSet<String>) -> Vec<String> {
    let full = resolve_from(directory, &pattern.replace("**/", ""));
    let folder = format!("{full}/");
    paths
        .iter()
        .filter(|path| is_source_file(path))
        .filter(|path| **path == full || path.starts_with(&folder) || (full.contains('*') && wildcard_matches(&full, path)))
        .cloned()
        .collect()
}

/// The source files beside a script that ends in an input option without its value, such as
/// `rollup -c --input`: the caller names the file when it runs the script.
#[must_use]
pub fn open_inputs(commands: &[Command], paths: &BTreeSet<String>) -> BTreeSet<String> {
    commands
        .iter()
        .filter(|command| command.tokens.last().is_some_and(|token| INPUT_OPTIONS.contains(&token.as_str())))
        .flat_map(|command| paths.iter().filter(|path| is_source_file(path) && parent(path) == command.directory))
        .cloned()
        .collect()
}

/// The config files that a tool reads by name, for each tool that the project uses.
#[must_use]
pub fn tool_configs<'m>(
    commands: &[Command],
    manifests: impl IntoIterator<Item = &'m Manifest>,
    paths: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut used: BTreeSet<String> = commands.iter().flat_map(|command| command.tokens.iter().cloned()).collect();
    for owner in manifests {
        used.extend(names(&owner.manifest, &SECTIONS));
    }
    TOOL_CONFIGS
        .iter()
        .filter(|tool| used.contains(tool.package) || used.contains(tool.binary))
        .flat_map(|tool| paths.iter().filter(|path| is_config_of(tool, path)).cloned())
        .collect()
}

fn is_config_of(tool: &ToolConfig, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_prefix(tool.stem)
        .is_some_and(|extension| tool.extensions.contains(&extension))
}

fn is_source_file(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| SOURCE_EXTENSIONS.contains(&extension))
}

/// A token without its quotes, and an `--option=value` token as its value.
fn clean(token: &str) -> &str {
    let unquoted = token.trim_matches(QUOTES);
    match unquoted.find('=') {
        Some(assign) if unquoted.starts_with("--") => unquoted[assign + 1..].trim_matches(QUOTES),
        _ => unquoted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_loses_its_quotes_and_an_option_gives_its_value() {
        assert_eq!(clean("'src/a.ts'"), "src/a.ts");
        assert_eq!(clean("--config=\"tools/b.mjs\""), "tools/b.mjs");
        assert_eq!(clean("-c=x.js"), "-c=x.js");
    }

    #[test]
    fn a_mocha_command_loads_the_files_of_its_folders() {
        let paths: BTreeSet<String> = ["test/a.js", "test/sub/b.js", "other/c.js"].into_iter().map(str::to_owned).collect();
        let flat = vec![command("", "mocha --reporter spec test/")];
        assert_eq!(test_folders(&flat, &paths), BTreeSet::from(["test/a.js".to_owned()]));
        let deep = vec![command("", "mocha --recursive test")];
        assert_eq!(test_folders(&deep, &paths).len(), 2);
        assert!(test_folders(&[command("", "node test/")], &paths).is_empty());
    }

    #[test]
    fn a_workspace_command_names_a_source_through_its_parent() {
        let paths: BTreeSet<String> = BTreeSet::from(["tools/x.ts".to_owned()]);
        let commands = vec![command("pkg", "tsx --config=../tools/x.ts ../../out.ts")];
        assert_eq!(sources(&commands, &paths), paths);
        assert_eq!(resolve_from("pkg", "../../out.ts"), "pkg/../../out.ts");
    }

    #[test]
    fn workflows_and_the_shell_scripts_they_reach_name_sources() {
        let texts = [
            (".github/workflows/ci.yml", "# node skip.ts\n- run: ./tools/run.sh\n- run: node gen.ts\n  working-directory: app\n"),
            ("tools/run.sh", "node ./bench.ts\n./next.sh\n"),
            ("tools/next.sh", "node deep.ts\n"),
        ];
        let files = ProjectFiles::new(texts.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect());
        let paths: BTreeSet<String> = ["skip.ts", "app/gen.ts", "tools/bench.ts", "tools/deep.ts"].map(str::to_owned).into();
        let mut commands = workflow_commands(&files);
        commands.extend(shell_commands(&commands, &files));
        let found: Vec<String> = sources(&commands, &paths).into_iter().collect();
        assert_eq!(found, ["app/gen.ts", "tools/bench.ts", "tools/deep.ts"]);
    }

    #[test]
    fn a_dependency_cruiser_config_counts_when_a_command_runs_it() {
        let paths: BTreeSet<String> = [".dependency-cruiser.cjs", "a/.dependency-cruiser.js", "x.dependency-cruiser.js"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let commands = vec![command("", "depcruise src")];
        let found = tool_configs(&commands, [], &paths);
        assert_eq!(found.len(), 2);
        assert!(tool_configs(&[], [], &paths).is_empty());
    }
}
