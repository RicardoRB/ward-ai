//! `swift-async-without-await`, as `SwiftAsyncWithoutAwaitCheck` finds it over the whole project:
//! an `async` function with no `await` that witnesses no `async` requirement of a protocol its type
//! conforms to, in the project or in the SDK table, and that the project never uses as a value,
//! which would fix its type.
use super::function_values::{FileUses, ValueUses};
use super::inheritance::{FileSupertypes, Supertypes, file_supertypes, lineage, supertypes, type_declarations, type_name};
use super::over_facts::{FactsCheck, Place};
use super::trees::{child, compact, descendants, has_token, token};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::rule::ProjectMatch;

const SDK: &str = include_str!("../../../../../crates/ward-lang-swift/resources/dev/ward/analysis/lang/swift/sdk/async-requirements.txt");
type Table = HashMap<String, HashSet<String>>;

/// The project check of the rule.
pub struct AsyncWithoutAwait {
    /// The rule's message.
    pub message: String,
}

/// An `async` function that awaits nothing and may not have to be `async`.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Candidate {
    /// The type it is a member of.
    type_: Option<String>,
    key: String,
    place: Place,
}

/// What one file says about `async` functions and the uses of functions.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsyncFacts {
    supertypes: FileSupertypes,
    /// The keys of the `async` requirements of each protocol of the file.
    requirements: BTreeMap<String, BTreeSet<String>>,
    /// In document order.
    candidates: Vec<Candidate>,
    uses: FileUses,
}

impl FactsCheck for AsyncWithoutAwait {
    type Facts = AsyncFacts;

    fn read(&self, root: &SyntaxNode) -> AsyncFacts {
        let mut candidates = Vec::new();
        scan(root, None, &mut candidates);
        AsyncFacts { supertypes: file_supertypes(root), requirements: requirements(root), candidates, uses: FileUses::read(root) }
    }

    fn report(&self, files: BTreeMap<&str, AsyncFacts>) -> Vec<ProjectMatch> {
        let supertypes = supertypes(files.values().map(|file| &file.supertypes));
        let witnessed = witnessed_keys(files.values(), &supertypes);
        let candidates = || files.values().flat_map(|file| &file.candidates);
        let wanted = candidates().flat_map(|c| [name_of(&c.key), c.key.as_str()]).collect();
        let values = ValueUses::join(files.values().map(|file| &file.uses), &supertypes, &wanted);
        let mut found = Vec::new();
        for (path, file) in &files {
            let kept = |candidate: &Candidate| {
                candidate.type_.as_ref().and_then(|type_| witnessed.get(type_)).is_some_and(|keys| keys.contains(&candidate.key))
                    || values.contains(candidate.type_.as_deref(), name_of(&candidate.key), &candidate.key)
            };
            found.extend(file.candidates.iter().filter(|c| !kept(c)).map(|c| ProjectMatch {
                path: (*path).to_owned(),
                span: Some(c.place.0),
                message: self.message.clone(),
            }));
        }
        found
    }
}

/// The function name of a key.
fn name_of(key: &str) -> &str {
    key.split('(').next().unwrap_or_default()
}

fn scan(node: &SyntaxNode, type_: Option<&str>, found: &mut Vec<Candidate>) {
    if node.kind == "function_declaration" && reportable(node) {
        found.push(Candidate { type_: type_.map(str::to_owned), key: key(node), place: Place(node.span) });
    }
    let inner = match node.kind.as_str() {
        "function_declaration" | "closure_expression" => None,
        _ => type_name(node).or_else(|| type_.map(str::to_owned)),
    };
    node.children.iter().for_each(|child| scan(child, inner.as_deref(), found));
}

fn sdk_requirements() -> Table {
    let mut table = Table::new();
    for line in SDK.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('|').collect();
        if let [type_, key] = fields[..] {
            table.entry(type_.trim().to_owned()).or_default().insert(key.trim().to_owned());
        }
    }
    table
}

fn requirements(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut requirements: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for protocol in type_declarations(root).into_iter().filter(|d| d.kind == "protocol_declaration") {
        let Some(name) = type_name(protocol) else {
            continue;
        };
        for method in descendants(protocol, "protocol_method_declaration").into_iter().filter(|m| is_async(m)) {
            requirements.entry(name.clone()).or_default().insert(key(method));
        }
    }
    requirements
}

/// The `async` requirements of each type, those of the SDK table included.
fn witnessed_keys<'a>(files: impl Iterator<Item = &'a AsyncFacts>, supertypes: &Supertypes) -> Table {
    let mut requirements = sdk_requirements();
    for (name, keys) in files.flat_map(|file| &file.requirements) {
        requirements.entry(name.clone()).or_default().extend(keys.iter().cloned());
    }
    let keys = |type_: &String| lineage(type_, supertypes).iter().filter_map(|t| requirements.get(t)).flatten().cloned().collect();
    supertypes.keys().map(|type_| (type_.clone(), keys(type_))).collect()
}

/// Whether what the function itself says leaves it open that it need not be `async`.
fn reportable(function: &SyntaxNode) -> bool {
    is_async(function)
        && !has_token(function, "await")
        // an `async let` needs an `async` context even when nothing awaits it
        && !binds_async_let(function)
        && !carries(function, "override")
        // `@concurrent` is only valid on an async function, so it cannot be dropped.
        && !carries(function, "concurrent")
}

/// Whether the function's own body, not a closure or a function inside it, has an `async let`.
fn binds_async_let(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| match child.kind.as_str() {
        "closure_expression" | "function_declaration" => false,
        "constant_declaration" => child.children.iter().any(|part| token(part) == Some("async")) || binds_async_let(child),
        _ => binds_async_let(child),
    })
}

/// Whether the modifiers or attributes of the function hold `word`. An `override` has the
/// signature of the superclass, not its own.
fn carries(function: &SyntaxNode, word: &str) -> bool {
    function
        .children
        .iter()
        .filter(|c| c.kind.starts_with("declaration_modifier") || c.kind.ends_with("_head"))
        .any(|c| has_token(c, word))
}

fn is_async(function: &SyntaxNode) -> bool {
    child(function, "function_signature").is_some_and(|signature| signature.children.iter().any(|c| token(c) == Some("async")))
}

/// `name(label:label:)`, the key a requirement and its witness share.
fn key(function: &SyntaxNode) -> String {
    let mut key = child(function, "function_name").map(compact).unwrap_or_default();
    key.push('(');
    for parameter in child(function, "function_signature").map(|s| descendants(s, "parameter")).unwrap_or_default() {
        let label = child(parameter, "external_parameter_name").or_else(|| child(parameter, "local_parameter_name"));
        key.push_str(&label.map(compact).unwrap_or_default());
        key.push(':');
    }
    key.push(')');
    key
}

#[cfg(test)]
mod tests {
    use super::sdk_requirements;

    #[test]
    fn the_sdk_table_is_read() {
        assert!(!sdk_requirements().is_empty());
    }
}
