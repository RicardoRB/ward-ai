//! The runs of one shard. A pass is one `ward check`: the configuration it gets, the directory it
//! checks and how many rules it must say it runs.

use super::side::Side;
use crate::run::copy_tree;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The build policy rules that run a build tool to read the dependency tree, which needs the
/// network and gives no stable result. `report.rs` names them in every build report.
pub const NOT_COMPARED: [&str; 2] =
    ["ward:build/dependency-convergence", "ward:build/require-upper-bound"];

/// The parts of a build policy fixture path: build tool, rule, `violating` or `passing`, and the file.
const FIXTURE_PATH_PARTS: usize = 4;

/// One `ward check`.
#[derive(Debug)]
pub struct Pass {
    /// Sets the findings of this pass apart from those of another pass on the same file.
    pub label: &'static str,
    pub directory: PathBuf,
    /// Written into the directory for this pass and removed after it.
    pub files: Vec<(&'static str, String)>,
    /// How many rules each in-process check must report it runs; empty when the gate says none.
    pub counts: Vec<usize>,
    /// Put before the file of each finding, to keep the projects of one shard apart.
    pub prefix: String,
    /// The rules whose options this pass sets; a binary that refuses one drops it.
    pub optioned: Vec<String>,
}

impl Pass {
    pub(super) fn new(directory: &Path, config: String) -> Pass {
        Pass {
            label: "",
            directory: directory.to_path_buf(),
            files: vec![("ward.toml", config)],
            counts: Vec::new(),
            prefix: String::new(),
            optioned: Vec::new(),
        }
    }
}

/// The passes of `shard` for one binary.
pub fn plan(side: &Side, shard: &str) -> Result<Vec<Pass>, String> {
    if side.rules.is_empty() {
        return Ok(Vec::new());
    }
    match shard {
        "secrets" => Ok(vec![secrets(side)]),
        "openapi" => openapi(side),
        "build" => build(side),
        _ => language(side, shard),
    }
}

/// A TOML basic string, which JSON's string syntax is.
pub(super) fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// One check of one gate, with nothing else.
pub(super) fn one_gate(directory: &Path, name: &str, kind: &str, extra: &str) -> Pass {
    Pass::new(directory, config(&gate(name, kind, extra)))
}

fn gate(name: &str, kind: &str, extra: &str) -> String {
    format!("[checks.{name}]\nuses = \"{kind}\"\n{extra}")
}

fn config(gates: &str) -> String {
    format!("version = 2\n{gates}")
}

/// The `ward` gate with every rule of the language listed, which no rule conflict rejects; and once
/// more with the options their fixtures give the rules that report nothing without them.
fn language(side: &Side, shard: &str) -> Result<Vec<Pass>, String> {
    let ids: Vec<String> = side.rules.iter().map(|id| quoted(id)).collect();
    let listed = format!("honor-suppressions = false\nrules = [{}]\n", ids.join(", "));
    let mut all = Pass::new(side.tree, config(&gate("ward", "ward", &listed)));
    all.counts = vec![side.rules.len()];
    let mut passes = vec![all];
    let options = options(side, shard)?;
    if !options.is_empty() {
        passes.push(optioned(side.tree, &options));
    }
    Ok(passes)
}

/// The rules of the shard that have an `options.toml` fixture, with its text.
fn options(side: &Side, shard: &str) -> Result<Vec<(String, String)>, String> {
    let mut found = Vec::new();
    for id in side.rules {
        let Some(rule) = id.strip_prefix(&format!("ward:{shard}/")) else {
            continue;
        };
        let file = side.tree.join("testdata/rules").join(shard).join(rule).join("options.toml");
        if file.is_file() {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            found.push((id.clone(), text));
        }
    }
    Ok(found)
}

/// The pass that sets the options of `rules`, each from the text of its fixture.
pub(super) fn optioned(tree: &Path, rules: &[(String, String)]) -> Pass {
    let mut include = Vec::new();
    let mut tables = String::new();
    for (id, text) in rules {
        let name = id.trim_start_matches("ward:").replace('/', ".");
        include.push(quoted(&name));
        tables.push_str(&format!("\n[rules.{name}]\n{}\n", text.trim_end()));
    }
    let selection = format!(
        "version = 1\n[select]\npreset = \"none\"\ninclude = [{}]\n{tables}",
        include.join(", ")
    );
    let mut pass = Pass::new(tree, config(&gate("ward", "ward", "honor-suppressions = false\n")));
    pass.files.push(("ward-rules.toml", selection));
    pass.label = "with fixture options";
    pass.counts = vec![rules.len()];
    pass.optioned = rules.iter().map(|(id, _)| id.clone()).collect();
    pass
}

/// The `secrets` gate with no rule file, which runs every secret rule.
fn secrets(side: &Side) -> Pass {
    Pass::new(side.tree, config(&gate("secrets", "secrets", "")))
}

/// Every file below `directory`, relative to `root`, in a fixed order.
fn files_below(root: &Path, directory: &Path, found: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            files_below(root, &path, found)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

fn is_spec(tree: &Path, file: &str) -> bool {
    let document = [".yaml", ".yml", ".json"].iter().any(|end| file.ends_with(end));
    document
        && fs::read_to_string(tree.join(file)).is_ok_and(|text| {
            text.lines().any(|line| {
                let line = line.trim_start_matches(['{', ' ']);
                ["openapi:", "swagger:", "\"openapi\"", "\"swagger\""]
                    .iter()
                    .any(|key| line.starts_with(key))
            })
        })
}

/// One `openapi-lint` check per specification of the tree, and the breaking-change fixtures.
fn openapi(side: &Side) -> Result<Vec<Pass>, String> {
    let mut files = Vec::new();
    files_below(side.tree, &side.tree.join("testdata"), &mut files)?;
    let specs: Vec<&String> = files.iter().filter(|file| is_spec(side.tree, file)).collect();
    if specs.is_empty() {
        return Err("no OpenAPI specification below testdata/".to_owned());
    }
    let checks: String = specs
        .iter()
        .enumerate()
        .map(|(n, spec)| gate(&format!("lint{n}"), "openapi-lint", &format!("spec = {}\n", quoted(spec))))
        .collect();
    let mut lint = Pass::new(side.tree, config(&checks));
    lint.counts = vec![side.rules.len(); specs.len()];
    let mut passes = vec![lint];
    passes.extend(breaking(side)?);
    Ok(passes)
}

fn git(directory: &Path, arguments: &[&str]) -> Result<(), String> {
    let output = Command::new("git")
        .args(["-c", "user.name=ward", "-c", "user.email=ward@invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false"])
        .args(arguments)
        .current_dir(directory)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        return Err(format!("git {arguments:?}: {}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(())
}

/// A repository whose last commit holds each `base.yaml` of the breaking-change fixtures and whose
/// working tree holds the `revision.yaml` and `passing.yaml` over it, compared by `openapi-diff`.
fn breaking(side: &Side) -> Result<Option<Pass>, String> {
    let fixtures = side.tree.join("testdata/breaking-rules/openapi");
    if !fixtures.is_dir() {
        return Ok(None);
    }
    let repository = side.work.join("breaking");
    let mut files = Vec::new();
    files_below(&fixtures, &fixtures, &mut files)?;
    let rules: Vec<&str> = files.iter().filter_map(|f| f.strip_suffix("/base.yaml")).collect();
    let mut changes = Vec::new();
    for rule in &rules {
        for (kind, name) in [("revision", "revised"), ("passing", "passing")] {
            let to = repository.join(rule).join(name);
            if fixtures.join(rule).join(format!("{kind}.yaml")).is_file() {
                copy_tree(&fixtures.join(rule), &to, &[]).map_err(|e| e.to_string())?;
                fs::copy(to.join("base.yaml"), to.join("spec.yaml")).map_err(|e| e.to_string())?;
                changes.push((format!("{rule}/{name}/spec.yaml"), fixtures.join(rule).join(format!("{kind}.yaml"))));
            }
        }
    }
    if changes.is_empty() {
        return Ok(None);
    }
    git(&repository, &["init", "-q"])?;
    git(&repository, &["add", "-A"])?;
    git(&repository, &["commit", "-qm", "base"])?;
    let mut checks = String::new();
    for (n, (spec, revision)) in changes.iter().enumerate() {
        fs::copy(revision, repository.join(spec)).map_err(|e| e.to_string())?;
        checks.push_str(&gate(&format!("diff{n}"), "openapi-diff", &format!("spec = {}\n", quoted(spec))));
    }
    let mut pass = Pass::new(&repository, config(&checks));
    pass.prefix = "testdata/breaking-rules/openapi/".to_owned();
    pass.label = "breaking";
    Ok(Some(pass))
}

/// One project per `violating` and `passing` folder of the build policy fixtures, each with every
/// build rule that needs no build tool, and the options of its own folder.
fn build(side: &Side) -> Result<Vec<Pass>, String> {
    let root = side.tree.join("testdata/build-policy");
    let mut files = Vec::new();
    files_below(&root, &root, &mut files)?;
    let mut projects: Vec<(&str, &str, &str)> = files
        .iter()
        .filter_map(|file| {
            let mut parts = file.splitn(FIXTURE_PATH_PARTS, '/');
            let (tool, rule, kind) = (parts.next()?, parts.next()?, parts.next()?);
            parts.next().map(|_| (tool, rule, kind))
        })
        .filter(|(tool, _, kind)| *tool != "maven-inventory" && ["violating", "passing"].contains(kind))
        .collect();
    projects.dedup();
    if projects.is_empty() {
        return Err("no build policy fixture below testdata/build-policy/".to_owned());
    }
    projects.iter().map(|(tool, rule, kind)| project(side, &root, [tool, rule, kind])).collect()
}

fn project(side: &Side, root: &Path, [tool, rule, kind]: [&str; 3]) -> Result<Pass, String> {
    let directory = root.join(tool).join(rule).join(kind);
    let names: Vec<String> = side
        .rules
        .iter()
        .filter(|id| !NOT_COMPARED.contains(&id.as_str()))
        .map(|id| quoted(&id.trim_start_matches("ward:").replace('/', ".")))
        .collect();
    let options = fs::read_to_string(directory.join("options.txt")).unwrap_or_default();
    let mut selection =
        format!("version = 1\n[select]\npreset = \"none\"\ninclude = [{}]\n", names.join(", "));
    let id = format!("ward:build/{rule}");
    if !options.is_empty() && side.rules.contains(&id) {
        selection.push_str(&format!("[rules.build.{rule}]\n"));
        for (key, value) in options.lines().filter_map(|line| line.split_once('=')) {
            let bare = value.parse::<i64>().is_ok() || value.parse::<bool>().is_ok();
            let value = if bare { value.to_owned() } else { quoted(value) };
            selection.push_str(&format!("{key} = {value}\n"));
        }
    }
    let mut pass = Pass::new(&directory, config(&gate("build", "build-policy", "")));
    pass.files.push(("ward-rules.toml", selection));
    pass.prefix = format!("testdata/build-policy/{tool}/{rule}/{kind}/");
    Ok(pass)
}
