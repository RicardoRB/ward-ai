//! The boundaries inside a crate's layers that ArchUnit checked in 0.12.x: domain and application
//! code performs no external effect, the CLI adapters reach no outbound adapter, and the toolchain
//! slices (`<layer>/<feature>/<toolchain>/`) do not depend on each other.

use super::{code_of, crate_dirs, manifest, name, names_word, relative, rust_files};
use std::fs;
use std::path::{Path, PathBuf};

/// Standard modules that touch files, processes, the network or the environment.
const EFFECT_MODULES: &[&str] = &["fs", "process", "net", "env"];

/// Crates of the workspace that perform I/O: HTTP and the terminal.
const EFFECT_CRATES: &[&str] = &["ureq", "rustix"];

/// The folders under `src/` whose code reaches effects only through ports.
const PURE_LAYERS: &[&str] = &["domain", "application"];

/// The inbound adapters of the CLI, which use application ports and no outbound adapter.
const CLI: &str = "infrastructure/cli";

/// The toolchain slice names; `node/turbo` sits inside `node`.
const TOOLCHAINS: &[&str] = &["jvm", "gradle", "maven", "node", "python", "swift", "cargo", "dotnet"];

/// The slices that may use another: the JVM build tools share the JVM code.
const SHARED_SLICES: &[(&str, &str)] = &[("gradle", "jvm"), ("maven", "jvm")];

/// The production code of one file, named from its crate folder, without comments and string
/// literals.
pub(crate) struct Source {
    pub(crate) file: String,
    pub(crate) lines: Vec<String>,
}

pub(crate) fn sources(src: &Path, folder: &Path) -> Result<Vec<Source>, String> {
    rust_files(folder)
        .into_iter()
        .map(|file| {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            Ok(Source { file: relative(src, &file), lines: production(&text).iter().map(|line| code_of(line)).collect() })
        })
        .collect()
}

/// The lines of `text` before its inline test module, without the `#[cfg(test)] mod x;` lines,
/// numbered as in the file (a skipped line becomes empty).
// shortcut: an inline test module ends the file, as everywhere in this workspace; read the items'
// attributes if one ever comes before production code.
fn production(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    let mut kept = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim() == "#[cfg(test)]" {
            if !lines.get(index + 1).is_some_and(|next| next.trim().ends_with(';')) {
                break;
            }
            kept.extend(["", ""]);
            index += 2;
            continue;
        }
        kept.push(lines[index]);
        index += 1;
    }
    kept
}

pub(crate) fn crates(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    crate_dirs(root).into_iter().map(|dir| Ok((name(&manifest(&dir)?)?, dir.join("src")))).collect()
}

pub(crate) fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The identifiers that follow each place where a path starts with `prefix` (not in the middle of
/// a longer path).
fn after_path_start<'a>(code: &'a str, prefix: &str) -> Vec<&'a str> {
    code.match_indices(prefix)
        .filter(|(at, _)| !code[..*at].chars().next_back().is_some_and(|c| is_ident(c) || c == ':'))
        .map(|(at, _)| code[at + prefix.len()..].split(|c: char| !is_ident(c)).next().unwrap_or(""))
        .collect()
}

/// The effect a line names: a path through an effect module of `std`, a member of a `std::{...}`
/// group (`open` tracks a group that spans lines), or an I/O crate.
fn effect(code: &str, open: &mut bool) -> Option<String> {
    let group = if *open { Some(code) } else { code.split_once("std::{").map(|(_, rest)| rest) };
    if let Some(group) = group {
        *open = group.matches('}').count() <= group.matches('{').count();
    }
    let grouped = group.into_iter().flat_map(|g| g.split(|c: char| !is_ident(c))).find(|word| EFFECT_MODULES.contains(word));
    let direct = EFFECT_MODULES.iter().copied().find(|module| names_word(code, &format!("std::{module}")));
    let library = EFFECT_CRATES.iter().find(|krate| names_word(code, &format!("{krate}::")) || names_word(code, &format!("use {krate}")));
    direct.or(grouped).map(|module| format!("std::{module}")).or_else(|| library.map(|krate| (*krate).to_owned()))
}

/// The number of modules between `folder` and the module of `file`: `folder/x.rs` and
/// `folder/x/mod.rs` are 1.
pub(crate) fn depth_below(folder: &str, file: &str) -> usize {
    let path = file.strip_prefix(folder).unwrap_or(file).trim_start_matches('/');
    let parts: Vec<&str> = path.trim_end_matches(".rs").split('/').collect();
    parts.len() - usize::from(parts.last() == Some(&"mod"))
}

/// True when a CLI line names an infrastructure module other than the CLI: through
/// `infrastructure::<module>`, or through `super::` up to the infrastructure folder.
fn reaches_outbound(code: &str, file: &str) -> bool {
    let up = "super::".repeat(depth_below(&format!("src/{CLI}"), file) + 1);
    let outside = |module: &&str| *module != "cli" && *module != "super" && !module.is_empty();
    code.match_indices("infrastructure::").any(|(at, word)| code[at + word.len()..].split(|c: char| !is_ident(c)).next().is_some_and(|m| outside(&m)))
        || after_path_start(code, &up).iter().any(outside)
}

/// Domain and application code performs no external effect, and the CLI adapters neither perform
/// one nor reach an outbound adapter; one message per offending line.
///
/// # Errors
/// Returns the path and cause of a manifest or source file that cannot be read.
pub fn check_effects(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for (krate, src) in crates(root)? {
        for layer in PURE_LAYERS.iter().chain([&CLI]) {
            for source in sources(&src, &src.join(layer))? {
                let mut open = false;
                for (index, code) in source.lines.iter().enumerate() {
                    let at = format!("{}:{}", source.file, index + 1);
                    if let Some(effect) = effect(code, &mut open) {
                        found.push(format!("{krate}: {layer} performs an effect through {effect} in {at}"));
                    }
                    if *layer == CLI && reaches_outbound(code, &source.file) {
                        found.push(format!("{krate}: {layer} reaches an outbound adapter in {at}"));
                    }
                }
            }
        }
    }
    Ok(found)
}

pub(crate) fn children(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    paths.sort();
    paths
}

pub(crate) fn stem(path: &Path) -> String {
    path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The toolchain slices of a crate: `(layer, feature, toolchain)` for each `src/<layer>/<feature>/`
/// child named after a toolchain, as a folder or a file.
fn slices(src: &Path) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for layer in ["domain", "application", "infrastructure"] {
        for feature in children(&src.join(layer)).into_iter().filter(|path| path.is_dir()) {
            for child in children(&feature).into_iter().filter(|c| c.is_dir() || c.extension().is_some_and(|e| e == "rs")) {
                if TOOLCHAINS.contains(&stem(&child).as_str()) {
                    found.push((layer.to_owned(), stem(&feature), stem(&child)));
                }
            }
        }
    }
    found.dedup();
    found
}

/// No toolchain slice names another toolchain's slice, in its own feature or another one, except
/// the shared JVM code; the domain slices are shared vocabulary that any slice may use.
// shortcut: `<feature>::<toolchain>` is read as the slice of an application or infrastructure
// feature; tell the layers apart once a domain feature shares a name with one of them.
///
/// # Errors
/// Returns the path and cause of a manifest or source file that cannot be read.
pub fn check_toolchain_slices(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for (krate, src) in crates(root)? {
        let slices = slices(&src);
        for (layer, feature, toolchain) in &slices {
            let base = format!("src/{layer}/{feature}");
            let own = sources(&src, &src.join(layer).join(feature))?;
            let own = own.iter().filter(|s| s.file.starts_with(&format!("{base}/{toolchain}/")) || s.file == format!("{base}/{toolchain}.rs"));
            let others: Vec<&(String, String, String)> =
                slices.iter().filter(|(l, _, other)| other != toolchain && l != "domain" && !SHARED_SLICES.contains(&(toolchain.as_str(), other.as_str()))).collect();
            for source in own {
                let up = "super::".repeat(depth_below(&base, &source.file));
                for (index, code) in source.lines.iter().enumerate() {
                    let named = |(_, f, other): &&(String, String, String)| names_word(code, &format!("{f}::{other}")) || f == feature && after_path_start(code, &up).contains(&other.as_str());
                    if let Some((_, f, other)) = others.iter().copied().find(named) {
                        found.push(format!("{krate}: {toolchain} slice of {layer}/{feature} -> {other} slice of {f} in {}:{}", source.file, index + 1));
                    }
                }
            }
        }
    }
    Ok(found)
}
