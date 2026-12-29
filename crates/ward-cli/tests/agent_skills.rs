//! The agent skills under `skills/` against the CLI they drive: the frontmatter of each `SKILL.md`,
//! every `ward init` option they name (the options `ward init --help` lists), and the version of
//! `.claude-plugin/plugin.json`, which follows the workspace version.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const MIN_VERSION: &str = "metadata.min-ward-version";
const VERSION: &str = "0.0.9";
const SKILL: &str = "demo-skill";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The long and short options of `ward init`, the root options included, as its help lists them.
fn init_options() -> BTreeSet<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(["init", "--help"]).output().expect("ward runs");
    assert!(output.status.success(), "ward init --help failed");
    let help = String::from_utf8(output.stdout).expect("utf-8 help");
    let mut options = options_in(&help);
    options.extend(help.split(|c: char| !(c == '-' || c.is_ascii_alphanumeric())).filter(|word| word.len() == 2 && word.starts_with('-')).map(str::to_owned));
    options
}

/// Every `--option` of `line` that does not continue a word, such as `x--y` or `---`.
fn options_in(line: &str) -> BTreeSet<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut found = BTreeSet::new();
    for start in 0..chars.len() {
        let after_word = start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_' || chars[start - 1] == '-');
        if after_word || chars.get(start) != Some(&'-') || chars.get(start + 1) != Some(&'-') || !chars.get(start + 2).is_some_and(char::is_ascii_lowercase) {
            continue;
        }
        let end = (start + 2..chars.len()).find(|&i| !(chars[i].is_ascii_lowercase() || chars[i].is_ascii_digit() || chars[i] == '-')).unwrap_or(chars.len());
        found.insert(chars[start..end].iter().collect());
    }
    found
}

/// The YAML frontmatter of a `SKILL.md`: top-level scalar keys, and one level of nesting as
/// `parent.child`. Enough for the standard skill fields; not a YAML parser.
fn frontmatter(content: &str) -> Option<BTreeMap<String, String>> {
    let mut lines = content.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let body: Vec<&str> = lines.collect();
    let end = body.iter().position(|line| line.trim() == "---")?;
    let mut values = BTreeMap::new();
    let mut parent = String::new();
    for line in &body[..end] {
        let Some((key, value)) = line.split_once(':').filter(|(key, _)| !key.is_empty()) else { continue };
        let value = unquote(value.trim());
        if line.starts_with(char::is_whitespace) {
            if !parent.is_empty() {
                values.insert(format!("{parent}.{}", key.trim()), value);
            }
        } else {
            parent = if value.is_empty() { key.trim().to_owned() } else { String::new() };
            values.insert(key.trim().to_owned(), value);
        }
    }
    Some(values)
}

fn unquote(value: &str) -> String {
    let quoted = value.len() >= 2 && (value.starts_with('"') && value.ends_with('"') || value.starts_with('\'') && value.ends_with('\''));
    if quoted { value[1..value.len() - 1].to_owned() } else { value.to_owned() }
}

/// The workspace version of `Cargo.toml` without `-SNAPSHOT`: the version a release tags.
fn project_version(root: &Path) -> String {
    let manifest: toml::Table = fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml").parse().expect("Cargo.toml is TOML");
    let version = manifest["workspace"]["package"]["version"].as_str().expect("workspace version");
    version.trim_end_matches("-SNAPSHOT").to_owned()
}

/// Every inconsistency of the skills under `root`, each naming the file it concerns.
fn problems(root: &Path, init: &BTreeSet<String>) -> Vec<String> {
    let skills = root.join("skills");
    if !skills.is_dir() {
        return vec!["skills/ directory is missing".to_owned()];
    }
    let mut problems = Vec::new();
    let mut directories: Vec<PathBuf> = fs::read_dir(&skills).expect("skills/").flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    directories.sort();
    for directory in directories {
        check_skill(root, &directory, init, &mut problems);
    }
    let plugin = root.join(".claude-plugin/plugin.json");
    match fs::read_to_string(&plugin) {
        Err(_) => problems.push(".claude-plugin/plugin.json is missing".to_owned()),
        Ok(text) => {
            let json: serde_json::Value = serde_json::from_str(&text).expect("plugin.json is JSON");
            let version = project_version(root);
            if json["version"].as_str() != Some(version.as_str()) {
                problems.push(format!(".claude-plugin/plugin.json version {} must equal the workspace version {version} of Cargo.toml", json["version"]));
            }
        }
    }
    problems
}

fn check_skill(root: &Path, directory: &Path, init: &BTreeSet<String>, problems: &mut Vec<String>) {
    let skill = directory.file_name().expect("name").to_string_lossy().into_owned();
    let Ok(text) = fs::read_to_string(directory.join("SKILL.md")) else {
        problems.push(format!("{skill}: SKILL.md is missing"));
        return;
    };
    let Some(fields) = frontmatter(&text) else {
        problems.push(format!("{skill}: SKILL.md has no frontmatter"));
        return;
    };
    let name = fields.get("name").map_or("null", String::as_str);
    if name != skill {
        problems.push(format!("{skill}: frontmatter name '{name}' must be {skill}"));
    }
    if fields.get("description").is_none_or(|description| description.trim().is_empty()) {
        problems.push(format!("{skill}: frontmatter description is empty"));
    }
    if fields.get(MIN_VERSION).is_none_or(String::is_empty) {
        problems.push(format!("{skill}: {MIN_VERSION} is missing"));
    }
    let mut markdown = Vec::new();
    markdown_files(directory, &mut markdown);
    markdown.sort();
    for file in markdown {
        // An option-map.md lists only init options, so each of its lines is checked.
        let option_map = file.file_name().is_some_and(|name| name == "option-map.md");
        let relative = file.strip_prefix(root).unwrap_or(&file).display().to_string();
        for line in fs::read_to_string(&file).expect("markdown").lines().filter(|line| option_map || line.contains("ward init")) {
            for option in options_in(line).difference(init) {
                problems.push(format!("{skill}: {relative} uses unknown ward init option {option}"));
            }
        }
    }
}

fn markdown_files(directory: &Path, found: &mut Vec<PathBuf>) {
    for path in fs::read_dir(directory).expect("dir").flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            markdown_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            found.push(path);
        }
    }
}

/// A scratch repository with a workspace manifest, a plugin manifest and the skill `demo-skill`.
struct Fixture(PathBuf);

impl Fixture {
    fn new(minimum: &str, body: &str, plugin_version: &str) -> Fixture {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-agent-skills-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        let fixture = Fixture(root);
        fixture.write("Cargo.toml", &format!("[workspace.package]\nversion = \"{VERSION}-SNAPSHOT\"\n"));
        fixture.write(".claude-plugin/plugin.json", &format!("{{\n  \"name\": \"ward\",\n  \"version\": \"{plugin_version}\"\n}}\n"));
        fixture.write(
            &format!("skills/{SKILL}/SKILL.md"),
            &format!("---\nname: {SKILL}\ndescription: Use when testing the consistency check.\nmetadata:\n  min-ward-version: \"{minimum}\"\n---\n{body}\n"),
        );
        fixture
    }

    fn consistent(body: &str) -> Fixture {
        Fixture::new(VERSION, body, VERSION)
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    fn skill(&self) -> PathBuf {
        self.0.join(format!("skills/{SKILL}/SKILL.md"))
    }

    fn problems(&self) -> Vec<String> {
        problems(&self.0, &init_options())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn single(problems: &[String]) -> &str {
    assert_eq!(problems.len(), 1, "{problems:?}");
    &problems[0]
}

#[test]
fn repository_skills_match_the_cli() {
    let root = repository();
    assert_eq!(problems(&root, &init_options()), Vec::<String>::new());
    for skill in ["ward-init", "ward-tune", "ward-fix"] {
        assert!(root.join(format!("skills/{skill}/SKILL.md")).is_file(), "{skill} is missing");
    }
}

#[test]
fn init_options_include_the_help_and_root_options() {
    let options = init_options();
    for option in ["--preset", "--dry-run", "-C", "--directory", "--help", "--version", "--verbose"] {
        assert!(options.contains(option), "{option} not in {options:?}");
    }
}

#[test]
fn a_valid_fixture_has_no_problems() {
    assert_eq!(Fixture::consistent("ward init --preset strict --dry-run").problems(), Vec::<String>::new());
}

#[test]
fn a_missing_skills_directory_is_reported() {
    let fixture = Fixture::consistent("body");
    fs::remove_dir_all(fixture.0.join("skills")).expect("remove");
    assert_eq!(fixture.problems(), ["skills/ directory is missing"]);
}

#[test]
fn an_unknown_init_option_is_reported() {
    let problems = Fixture::consistent("Run `ward init --preset strict --no-such-option`.").problems();
    let problem = single(&problems);
    assert!(problem.contains(SKILL) && problem.contains("--no-such-option"), "{problem}");
}

#[test]
fn options_of_other_commands_are_ignored() {
    assert_eq!(Fixture::consistent("Run `ward check --format json`.").problems(), Vec::<String>::new());
}

#[test]
fn every_line_of_the_option_map_is_checked() {
    let fixture = Fixture::consistent("body");
    fixture.write(&format!("skills/{SKILL}/references/option-map.md"), "| Preset | `--presets` |\n");
    let problems = fixture.problems();
    assert!(single(&problems).contains("--presets"));
}

#[test]
fn a_name_mismatch_is_reported() {
    let fixture = Fixture::consistent("body");
    let text = fs::read_to_string(fixture.skill()).expect("skill").replace(&format!("name: {SKILL}"), "name: other");
    fs::write(fixture.skill(), text).expect("write");
    let problems = fixture.problems();
    assert!(single(&problems).contains("'other'"));
}

#[test]
fn plugin_version_drift_is_reported() {
    let problems = Fixture::new(VERSION, "body", "0.0.8").problems();
    let problem = single(&problems);
    assert!(problem.contains("plugin.json") && problem.contains(VERSION), "{problem}");
}

#[test]
fn a_missing_plugin_manifest_is_reported() {
    let fixture = Fixture::consistent("body");
    fs::remove_file(fixture.0.join(".claude-plugin/plugin.json")).expect("remove");
    assert_eq!(fixture.problems(), [".claude-plugin/plugin.json is missing"]);
}

#[test]
fn missing_frontmatter_fields_are_reported() {
    let fixture = Fixture::consistent("body");
    fs::write(fixture.skill(), format!("---\nname: {SKILL}\n---\n")).expect("write");
    let problems = fixture.problems();
    assert!(problems.iter().any(|problem| problem.contains("description")), "{problems:?}");
    assert!(problems.iter().any(|problem| problem.contains("min-ward-version")), "{problems:?}");
}

#[test]
fn a_missing_skill_file_and_frontmatter_are_reported() {
    let fixture = Fixture::consistent("body");
    fs::create_dir_all(fixture.0.join("skills/empty-skill")).expect("dir");
    fs::write(fixture.skill(), "# No frontmatter\n").expect("write");
    assert_eq!(fixture.problems(), [format!("{SKILL}: SKILL.md has no frontmatter"), "empty-skill: SKILL.md is missing".to_owned()]);
}
