//! Layer test of the Cargo workspace. It replaces ArchUnit for `infrastructure -> application ->
//! domain` and for the dependency direction between the crates.
#![forbid(unsafe_code)]

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

mod boundaries;
mod features;
mod uses;
pub use boundaries::{check_effects, check_toolchain_slices};
pub use features::{check_feature_cycles, check_subject_cycles};

/// Crates a Ward crate may depend on. A crate that is not listed is not constrained (the spike
/// tool, the parity harness); every other `ward-*` crate name is.
const ALLOWED: &[(&str, &[&str])] = &[
    ("ward-analysis-api", &[]),
    ("ward-analysis-engine", &["ward-analysis-api"]),
    (
        "ward-frontend-core",
        &["ward-analysis-api", "ward-analysis-engine"],
    ),
    (
        "ward-frontend",
        &["ward-analysis-api", "ward-analysis-engine", "ward-frontend-core"],
    ),
    (
        "ward-frontend-node",
        &["ward-analysis-api", "ward-analysis-engine", "ward-frontend-core"],
    ),
    (
        "ward-lang-openapi",
        &["ward-analysis-api", "ward-analysis-engine"],
    ),
    (
        "ward-lang-android",
        &["ward-analysis-api", "ward-analysis-engine"],
    ),
    ("ward-native-gates", &["ward-analysis-api", "ward-analysis-engine"]),
    ("ward-lang-jvm", FRONTEND_USERS),
    ("ward-lang-node", NODE_FRONTEND_USERS),
    ("ward-lang-python", FRONTEND_USERS),
    ("ward-lang-swift", FRONTEND_USERS),
    ("ward-lang-rust", FRONTEND_USERS),
    ("ward-lang-csharp", FRONTEND_USERS),
    (
        "ward-cli",
        &[
            "ward-analysis-api",
            "ward-analysis-engine",
            "ward-frontend",
            "ward-frontend-node",
            "ward-lang-jvm",
            "ward-lang-node",
            "ward-lang-python",
            "ward-lang-swift",
            "ward-lang-rust",
            "ward-lang-csharp",
            "ward-lang-openapi",
            "ward-lang-android",
            "ward-native-gates",
        ],
    ),
];

const FRONTEND_USERS: &[&str] = &["ward-analysis-api", "ward-analysis-engine", "ward-frontend"];
const NODE_FRONTEND_USERS: &[&str] = &["ward-analysis-api", "ward-analysis-engine", "ward-frontend-node"];

/// A layer a module may not reach: `(from, to)` for the folders under `src/`.
const FORBIDDEN_MODULE_EDGES: &[(&str, &str)] = &[
    ("domain", "application"),
    ("domain", "infrastructure"),
    ("application", "infrastructure"),
];

/// One rejected edge, named for the person who has to remove it.
#[derive(Debug, PartialEq, Eq)]
pub enum Violation {
    /// A crate depends on one it may not.
    CrateEdge { from: String, to: String },
    /// A module of a lower layer names a higher one.
    ModuleEdge {
        krate: String,
        from: String,
        to: String,
        file: String,
        line: usize,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CrateEdge { from, to } => {
                write!(f, "{from} -> {to}: crate edge against the layer direction")
            }
            Self::ModuleEdge {
                krate,
                from,
                to,
                file,
                line,
            } => {
                write!(f, "{krate}: {from} -> {to} in {file}:{line}")
            }
        }
    }
}

fn crate_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    dirs.retain(|d| d.join("Cargo.toml").is_file());
    dirs.sort();
    dirs
}

fn manifest(dir: &Path) -> Result<toml::Table, String> {
    let path = dir.join("Cargo.toml");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.parse().map_err(|e| format!("{}: {e}", path.display()))
}

fn name(manifest: &toml::Table) -> Result<String, String> {
    let name = manifest
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str);
    name.map(str::to_owned)
        .ok_or_else(|| "a Cargo.toml has no package name".to_owned())
}

/// Checks every crate folder under `root` (a folder holding `<crate>/Cargo.toml`).
///
/// # Errors
/// Returns the path and cause of a manifest or source file that cannot be read.
pub fn check_crates(root: &Path) -> Result<Vec<Violation>, String> {
    let mut found = Vec::new();
    for dir in crate_dirs(root) {
        let manifest = manifest(&dir)?;
        let krate = name(&manifest)?;
        found.extend(crate_edges(&krate, &manifest));
        found.extend(module_edges(&krate, &dir.join("src"))?);
    }
    Ok(found)
}

fn crate_edges(krate: &str, manifest: &toml::Table) -> Vec<Violation> {
    let Some((_, allowed)) = ALLOWED.iter().find(|(n, _)| *n == krate) else {
        return Vec::new();
    };
    sections_of(krate)
        .iter()
        .filter_map(|section| manifest.get(*section)?.as_table())
        .flat_map(toml::Table::keys)
        .filter(|dep| dep.starts_with("ward-") && !allowed.contains(&dep.as_str()))
        .map(|dep| Violation::CrateEdge {
            from: krate.to_owned(),
            to: dep.clone(),
        })
        .collect()
}

/// The tables of a manifest whose edges are checked. A frontend crate is held to its edges in its
/// tests too: a dev-dependency on another family would compile that family whenever the crate is
/// tested.
fn sections_of(krate: &str) -> &'static [&'static str] {
    if krate.starts_with("ward-frontend") {
        &["dependencies", "build-dependencies", "dev-dependencies"]
    } else {
        &["dependencies", "build-dependencies"]
    }
}

fn module_edges(krate: &str, src: &Path) -> Result<Vec<Violation>, String> {
    let mut found = Vec::new();
    for (from, to) in FORBIDDEN_MODULE_EDGES {
        for file in rust_files(&src.join(from)) {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            for (index, line) in text.lines().enumerate() {
                if names_word(&code_of(line), to) {
                    found.push(Violation::ModuleEdge {
                        krate: krate.to_owned(),
                        from: (*from).to_owned(),
                        to: (*to).to_owned(),
                        file: relative(src, &file),
                        line: index + 1,
                    });
                }
            }
        }
    }
    Ok(found)
}

fn relative(src: &Path, file: &Path) -> String {
    let path = file
        .strip_prefix(src.parent().unwrap_or(src))
        .unwrap_or(file);
    path.to_string_lossy().replace('\\', "/")
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

/// The characters of the literal `'"'`, which holds a quote that opens no string.
const QUOTED_QUOTE: [char; 3] = ['\'', '"', '\''];

/// The code of a line without its `//` comment and without the text of its string literals, so a
/// layer word inside a string (`"application/json"`) is not read as a path.
// shortcut: a string literal that spans lines is read line by line.
fn code_of(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut code = String::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '/' && chars.get(at + 1) == Some(&'/') {
            break;
        }
        if chars[at..].starts_with(&QUOTED_QUOTE) {
            code.push_str("' '");
            at += QUOTED_QUOTE.len();
            continue;
        }
        at = match raw_string_end(&chars, at).or_else(|| string_end(&chars, at)) {
            Some(end) => {
                code.push_str("\"\"");
                end
            }
            None => {
                code.push(chars[at]);
                at + 1
            }
        };
    }
    code
}

/// The index after the `"` literal that starts at `at`, or `None` if none starts there.
fn string_end(chars: &[char], at: usize) -> Option<usize> {
    if chars[at] != '"' {
        return None;
    }
    let mut index = at + 1;
    while index < chars.len() {
        match chars[index] {
            '\\' => index += 2,
            '"' => return Some(index + 1),
            _ => index += 1,
        }
    }
    Some(chars.len())
}

/// The index after the raw literal (`r"..."`, `r#"..."#`) that starts at `at`, or `None`.
fn raw_string_end(chars: &[char], at: usize) -> Option<usize> {
    let ident = |c: &char| c.is_alphanumeric() || *c == '_';
    if chars[at] != 'r' || at > 0 && chars.get(at - 1).is_some_and(ident) {
        return None;
    }
    let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
    let open = at + 1 + hashes;
    if chars.get(open) != Some(&'"') {
        return None;
    }
    let close: Vec<char> = std::iter::once('"')
        .chain(std::iter::repeat_n('#', hashes))
        .collect();
    (open + 1..=chars.len().saturating_sub(close.len()))
        .find(|&i| chars[i..i + close.len()] == close[..])
        .map_or(Some(chars.len()), |i| Some(i + close.len()))
}

/// True when `word` occurs as a whole identifier, which is how a path or a `use` names a layer.
fn names_word(code: &str, word: &str) -> bool {
    code.match_indices(word).any(|(at, _)| {
        let is_ident = |c: char| c.is_alphanumeric() || c == '_';
        let before = code[..at].chars().next_back();
        let after = code[at + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// Every crate root must carry `#![forbid(unsafe_code)]`; returns one message per crate that lacks it.
///
/// # Errors
/// Returns the path and cause of a manifest that cannot be read.
pub fn check_forbid_unsafe(root: &Path) -> Result<Vec<String>, String> {
    let mut missing = Vec::new();
    for dir in crate_dirs(root) {
        let krate = name(&manifest(&dir)?)?;
        for entry in ["lib.rs", "main.rs"] {
            let path = dir.join("src").join(entry);
            let Ok(text) = fs::read_to_string(path) else {
                continue;
            };
            if !text.contains("#![forbid(unsafe_code)]") {
                missing.push(format!(
                    "{krate}: src/{entry} lacks #![forbid(unsafe_code)]"
                ));
            }
        }
    }
    Ok(missing)
}
