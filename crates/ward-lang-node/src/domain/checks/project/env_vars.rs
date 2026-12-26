//! Reports a read of an environment variable that no `turbo.json` at or above the file declares,
//! as Turborepo needs every variable a task reads declared to hash it: `globalEnv`,
//! `globalPassThroughEnv`, and the `env` and `passThroughEnv` of each task. A name may use `*`, and
//! a `!` entry declares nothing and does not narrow a wildcard. The reads are `process.env.NAME`,
//! `process.env["NAME"]`, the same on `import.meta.env` and `Bun.env`, and `Deno.env.get("NAME")`.
//! A file with no `turbo.json` above it, the usual system variables, `NODE_ENV` and the prefixes
//! that frameworks expose to the client are never findings.

use super::reported;
use crate::domain::project::jsonc;
use crate::domain::project::manifest::{NodeManifest, Value};
use crate::domain::project::manifests::directory_of;
use crate::domain::project::tokens::{IDENTIFIER, STRING, Tokens, signed, unquote};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The offset from the dot of `.get(` to its argument.
const GET_ARGUMENT: isize = 3;

/// The tokens of `["NAME"]`.
const BRACKET_ACCESS_LENGTH: isize = 3;

/// The tokens of `import.meta` and its dot.
const IMPORT_META_LENGTH: isize = 3;

const ALWAYS_ALLOWED: [&str; 8] = ["CI", "HOME", "PATH", "PWD", "SHELL", "TZ", "USER", "NODE_ENV"];
const ALLOWED_PREFIXES: [&str; 9] = ["NEXT_PUBLIC_", "VITE_", "REACT_APP_", "VUE_APP_", "NUXT_", "GATSBY_", "EXPO_PUBLIC_", "VERCEL_", "VERCEL"];
const GLOBAL_KEYS: [&str; 2] = ["globalEnv", "globalPassThroughEnv"];
const TASK_TABLES: [&str; 2] = ["tasks", "pipeline"];
const TASK_KEYS: [&str; 2] = ["env", "passThroughEnv"];
const DOT: &str = ".";
const ENV: &str = "env";

/// The check; `{value}` of the message is the variable name.
#[derive(Debug, Clone)]
pub struct UndeclaredEnvVarCheck {
    message: String,
}

impl UndeclaredEnvVarCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for UndeclaredEnvVarCheck {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let declared = declared_by_directory(files);
        if declared.is_empty() {
            return Vec::new();
        }
        trees
            .iter()
            .filter_map(|(path, tree)| Some((path, tree, declared_above(path, &declared)?)))
            .flat_map(|(path, tree, patterns)| {
                reads(tree)
                    .into_iter()
                    .filter(|(name, _)| !is_allowed(name) && !patterns.iter().any(|pattern| matches(pattern, name)))
                    .map(|(name, span)| reported(path, span, &self.message, &name))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// Each `turbo.json` folder, with the names its file declares.
fn declared_by_directory(files: &ProjectFiles) -> BTreeMap<String, BTreeSet<String>> {
    files
        .paths()
        .filter(|path| matches!(path.rsplit('/').next(), Some("turbo.json" | "turbo.jsonc")))
        .filter_map(|path| Some((directory_of(path).to_owned(), declared_in(&jsonc::parse(files.text(path)?)?))))
        .collect()
}

fn declared_in(manifest: &NodeManifest) -> BTreeSet<String> {
    let globals = GLOBAL_KEYS.iter().filter_map(|key| manifest.member(key)).flat_map(|member| member.value.text_leaves());
    let tasks = TASK_TABLES.iter().flat_map(|table| manifest.entries(table)).filter_map(|task| match &task.value {
        Value::Object(members) => Some(members),
        _ => None,
    });
    let task_names = tasks.flatten().filter(|member| TASK_KEYS.contains(&member.key.as_str())).flat_map(|member| member.value.text_leaves());
    globals.chain(task_names).filter(|name| !name.starts_with('!')).map(|name| name.trim_start_matches('$').to_owned()).collect()
}

/// The names declared by the `turbo.json` of every folder at or above `path`; none when there is no
/// such file.
fn declared_above(path: &str, declared: &BTreeMap<String, BTreeSet<String>>) -> Option<BTreeSet<String>> {
    let mut found: Option<BTreeSet<String>> = None;
    let mut directory = directory_of(path);
    loop {
        if let Some(names) = declared.get(directory) {
            found.get_or_insert_with(BTreeSet::new).extend(names.iter().cloned());
        }
        if directory.is_empty() {
            return found;
        }
        directory = directory_of(directory);
    }
}

fn is_allowed(name: &str) -> bool {
    ALWAYS_ALLOWED.contains(&name) || ALLOWED_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

/// Whether `name` fits `pattern`, where `*` stands for any run of characters.
fn matches(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (first, rest) = parts.split_first().map_or(("", &[][..]), |(first, rest)| (*first, rest));
    let Some(mut remaining) = name.strip_prefix(first) else { return false };
    let Some((last, middle)) = rest.split_last() else { return remaining.is_empty() };
    for part in middle {
        let Some(at) = remaining.find(part) else { return false };
        remaining = &remaining[at + part.len()..];
    }
    remaining.ends_with(last)
}

/// The variable names the tokens of `tree` read, with the span of each name.
fn reads(tree: &SyntaxNode) -> Vec<(String, Span)> {
    let tokens = Tokens::of(tree);
    (0..signed(tokens.len()))
        .filter_map(|i| read_at(&tokens, i).filter(|(.., next)| !is_write(&tokens, i, *next)))
        .map(|(name, span, _)| (name, span))
        .collect()
}

/// Whether the access from token `i` to `next` is only written: deleted or assigned with `=`.
fn is_write(tokens: &Tokens<'_>, i: isize, next: isize) -> bool {
    tokens.text(i - 1) == "delete" || tokens.text(next) == "="
}

/// The variable read by the access that starts at token `i`, with the index after the access.
fn read_at(tokens: &Tokens<'_>, i: isize) -> Option<(String, Span, isize)> {
    let after = env_object_end(tokens, i)?;
    if tokens.text(after) == DOT && tokens.text(after + 1) == "get" && tokens.text(after + 2) == "(" {
        return (tokens.text(i) == "Deno" && tokens.kind(after + GET_ARGUMENT) == STRING)
            .then(|| (unquote(tokens.text(after + GET_ARGUMENT)), tokens.span(after + GET_ARGUMENT), after + GET_ARGUMENT + 1));
    }
    if tokens.text(i) == "Deno" {
        return None;
    }
    if tokens.text(after) == DOT && tokens.kind(after + 1) == IDENTIFIER {
        return Some((tokens.text(after + 1).to_owned(), tokens.span(after + 1), after + 2));
    }
    (tokens.text(after) == "[" && tokens.kind(after + 1) == STRING && tokens.text(after + 2) == "]")
        .then(|| (unquote(tokens.text(after + 1)), tokens.span(after + 1), after + BRACKET_ACCESS_LENGTH))
}

/// The index after `process.env`, `import.meta.env`, `Bun.env` or `Deno.env` when one starts at `i`.
fn env_object_end(tokens: &Tokens<'_>, i: isize) -> Option<isize> {
    let base = if tokens.is_keyword(i, "import") && tokens.text(i + 1) == DOT && tokens.text(i + 2) == "meta" {
        i + IMPORT_META_LENGTH
    } else if ["process", "Bun", "Deno"].iter().any(|word| tokens.is_keyword(i, word)) {
        i + 1
    } else {
        return None;
    };
    (tokens.text(base) == DOT && tokens.text(base + 1) == ENV).then_some(base + 2)
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn a_star_stands_for_any_run_of_characters() {
        assert!(matches("API_*", "API_KEY"));
        assert!(matches("*_KEY", "API_KEY"));
        assert!(matches("A*C*E", "ABCDE"));
        assert!(matches("EXACT", "EXACT"));
        assert!(!matches("API_*", "OTHER_KEY"));
        assert!(!matches("EXACT", "EXACTLY"));
        assert!(!matches("*_KEY", "KEY_X"));
    }
}
