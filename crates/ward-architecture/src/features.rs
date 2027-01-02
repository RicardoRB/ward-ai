//! The feature graph of a layer: the top-level modules of `src/<layer>/` are its features, and a
//! feature that names another one of the same layer is an edge. A cycle between features fails,
//! as `ArchitectureFeatureGraphTest` did in 0.12.x.

use super::boundaries::{children, crates, depth_below, is_ident, stem};
use super::uses::imports;
use super::{code_of, relative, rust_files};
use std::fs;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const LAYERS: &[&str] = &["domain", "application", "infrastructure"];

/// The folders below a layer whose own folders and files are features too, as `(crate, folder)`:
/// the subjects of the Java and Kotlin checks.
const SUBJECT_FOLDERS: &[(&str, &str)] = &[("ward-lang-jvm", "domain/checks")];

/// The features of one layer: its folders and its files other than `mod.rs`.
fn features(layer: &Path) -> BTreeSet<String> {
    children(layer)
        .into_iter()
        .filter(|c| c.is_dir() || c.extension().is_some_and(|e| e == "rs"))
        .map(|c| stem(&c))
        .filter(|name| name != "mod")
        .collect()
}

/// The first identifier of each element of what follows `prefix`: one path (`prefix x::y`) or a
/// group (`prefix {x, y::z}`). `code` is a whole file on one line.
fn named_after(code: &str, prefix: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in code.match_indices(prefix) {
        if code[..at].chars().next_back().is_some_and(|c| is_ident(c) || c == ':') {
            continue;
        }
        let rest = &code[at + prefix.len()..];
        match rest.strip_prefix('{') {
            Some(group) => found.extend(group_heads(group)),
            None => found.push(rest.split(|c: char| !is_ident(c)).next().unwrap_or("").to_owned()),
        }
    }
    found
}

/// The first identifier of every top-level element of a group whose `{` was already consumed.
fn group_heads(group: &str) -> Vec<String> {
    let mut heads = Vec::new();
    let mut depth = 0;
    let mut head_open = true;
    for word in group.split_inclusive(|c: char| !is_ident(c)) {
        let (ident, sep) = word.split_at(word.find(|c: char| !is_ident(c)).unwrap_or(word.len()));
        if depth == 0 && head_open && !ident.is_empty() {
            heads.push(ident.to_owned());
        }
        head_open = false;
        for c in sep.chars() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => return heads,
                '}' => depth -= 1,
                ',' if depth == 0 => head_open = true,
                _ => head_open |= depth == 0 && head_open && c.is_whitespace(),
            }
        }
    }
    heads
}

/// The path of the module a file defines, from the crate root: `domain/a/b.rs` is `domain::a::b`.
fn module_path(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = path.trim_end_matches(".rs").split('/').map(str::to_owned).collect();
    if parts.last().is_some_and(|p| p == "mod") {
        parts.pop();
    }
    parts
}

/// An import path made absolute from the crate root, or `None` when it leaves the crate.
fn absolute(path: &[String], module: &[String]) -> Option<Vec<String>> {
    let (first, rest) = path.split_first()?;
    let mut base: Vec<String> = match first.as_str() {
        "crate" => Vec::new(),
        "self" => module.to_vec(),
        "super" => module[..module.len().saturating_sub(1)].to_vec(),
        _ => return None,
    };
    let mut rest = rest;
    while first == "super" && rest.first().is_some_and(|s| s == "super") {
        base.pop();
        rest = &rest[1..];
    }
    base.extend(rest.iter().cloned());
    Some(base)
}

/// The names that the `mod.rs` of a folder re-exports, with the feature that defines each.
fn reexports(src: &Path, folder: &str, known: &BTreeSet<String>) -> BTreeMap<String, String> {
    let segments: Vec<String> = folder.split('/').map(str::to_owned).collect();
    let text = fs::read_to_string(src.join(folder).join("mod.rs")).unwrap_or_default();
    let code = text.lines().map(code_of).collect::<Vec<_>>().join(" ");
    imports(&code)
        .into_iter()
        .filter_map(|import| {
            let target = absolute(&import.path, &segments).unwrap_or_else(|| [segments.clone(), import.path.clone()].concat());
            let feature = target.get(if target.starts_with(&segments) { segments.len() } else { 0 })?;
            known.contains(feature).then(|| (import.name, feature.clone()))
        })
        .collect()
}

/// The edges `feature -> feature` of one folder, a layer or one below it such as
/// `domain/checks`, read from all code including the tests, as the 0.12.x test did.
fn edges(src: &Path, layer: &str) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let known = features(&src.join(layer));
    let reexported = reexports(src, layer, &known);
    let segments: Vec<String> = layer.split('/').map(str::to_owned).collect();
    let root = format!("crate::{}::", segments.join("::"));
    let folder = format!("src/{layer}");
    let mut edges: BTreeMap<String, BTreeSet<String>> = known.iter().map(|f| (f.clone(), BTreeSet::new())).collect();
    for path in rust_files(&src.join(layer)) {
        let file = relative(src, &path);
        let path = file.strip_prefix(&format!("{folder}/")).unwrap_or(&file);
        let owner = path.split('/').next().map(|p| p.trim_end_matches(".rs")).unwrap_or("");
        if !known.contains(owner) {
            continue;
        }
        let text = fs::read_to_string(src.join(layer).join(path)).map_err(|e| format!("{file}: {e}"))?;
        let code = text.lines().map(code_of).collect::<Vec<_>>().join(" ");
        let up = "super::".repeat(depth_below(&folder, &file));
        let module = module_path(file.trim_start_matches("src/"));
        let used = imports(&code).into_iter().filter_map(|import| {
            let full = absolute(&import.path, &module)?;
            let name = full.get(segments.len())?;
            full.starts_with(&segments).then(|| reexported.get(name).cloned().unwrap_or_else(|| name.clone()))
        });
        let inline = named_after(&code, &root).into_iter().chain(named_after(&code, &up));
        let inline = inline.map(|name| reexported.get(&name).cloned().unwrap_or(name));
        for target in used.chain(inline).filter(|t| t != owner && known.contains(t)) {
            edges.entry(owner.to_owned()).or_default().insert(target);
        }
    }
    Ok(edges)
}

/// The features that lie on a cycle, grouped by cycle (the strongly connected components of more
/// than one feature), found by mutual reachability.
fn cycles(edges: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    let reach = |from: &str| {
        let mut seen = BTreeSet::new();
        let mut todo = vec![from.to_owned()];
        while let Some(next) = todo.pop() {
            for to in edges.get(&next).into_iter().flatten() {
                if seen.insert(to.clone()) {
                    todo.push(to.clone());
                }
            }
        }
        seen
    };
    let mut done = BTreeSet::new();
    let mut found = Vec::new();
    for feature in edges.keys() {
        if done.contains(feature) {
            continue;
        }
        let mut group: Vec<String> = reach(feature).into_iter().filter(|other| reach(other).contains(feature)).collect();
        if group.contains(feature) {
            group.push(feature.clone());
            group.sort();
            group.dedup();
            done.extend(group.iter().cloned());
            found.push(group);
        }
    }
    found
}

/// No two or more top-level features of one layer of a crate use each other in a cycle; one
/// message per cycle, naming the crate, the layer and the features.
// shortcut: a feature names another through `crate::<layer>::x` or `super::` paths; a path that
// goes through a `use crate::{...}` group or a re-export under another name is not seen.
///
/// # Errors
/// Returns the path and cause of a manifest or source file that cannot be read.
pub fn check_feature_cycles(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for (krate, src) in crates(root)? {
        for layer in LAYERS {
            for cycle in cycles(&edges(&src, layer)?) {
                found.push(format!("{krate}: {layer} features form a cycle: {}", cycle.join(", ")));
            }
        }
    }
    Ok(found)
}

/// No two or more subjects of a folder of [`SUBJECT_FOLDERS`] use each other in a cycle, a
/// subject being one of its folders or files; one message per cycle, naming them.
///
/// # Errors
/// Returns the path and cause of a manifest or source file that cannot be read.
pub fn check_subject_cycles(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for (krate, src) in crates(root)? {
        for (_, folder) in SUBJECT_FOLDERS.iter().filter(|(name, _)| *name == krate) {
            for cycle in cycles(&edges(&src, folder)?) {
                found.push(format!("{krate}: {folder} subjects form a cycle: {}", cycle.join(", ")));
            }
        }
    }
    Ok(found)
}
