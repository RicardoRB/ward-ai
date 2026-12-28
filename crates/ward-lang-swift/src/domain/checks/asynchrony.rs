//! `swift-async-without-await`, as `SwiftAsyncWithoutAwaitCheck` finds it over the whole project:
//! an `async` function with no `await` that witnesses no `async` requirement of a protocol its type
//! conforms to, in the project or in the SDK table, and that the project never uses as a value,
//! which would fix its type.
use super::function_values::ValueUses;
use super::inheritance::{Supertypes, lineage, supertypes, type_declarations, type_name};
use super::trees::{child, compact, descendants, has_token, token};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const SDK: &str = include_str!("../../../../../crates/ward-lang-swift/resources/dev/ward/analysis/lang/swift/sdk/async-requirements.txt");
type Table = HashMap<String, HashSet<String>>;

/// The project check of the rule.
pub struct AsyncWithoutAwait {
    /// The rule's message.
    pub message: String,
}

impl ProjectCheck for AsyncWithoutAwait {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let supertypes = supertypes(trees);
        let project = Kept { witnessed: witnessed_keys(trees, &supertypes), values: ValueUses::collect(trees, &supertypes) };
        let mut found = Vec::new();
        for (path, tree) in trees {
            self.scan(tree, None, &project, path, &mut found);
        }
        found
    }
}

/// What keeps a function `async` that awaits nothing.
struct Kept {
    /// The `async` requirements of each type.
    witnessed: Table,
    values: ValueUses,
}

impl AsyncWithoutAwait {
    fn scan(&self, node: &SyntaxNode, type_: Option<&str>, project: &Kept, path: &str, found: &mut Vec<ProjectMatch>) {
        if node.kind == "function_declaration" && reportable(node, type_, project) {
            found.push(ProjectMatch { path: path.to_owned(), span: Some(node.span), message: self.message.clone() });
        }
        let inner = match node.kind.as_str() {
            "function_declaration" | "closure_expression" => None,
            _ => type_name(node).or_else(|| type_.map(str::to_owned)),
        };
        node.children.iter().for_each(|child| self.scan(child, inner.as_deref(), project, path, found));
    }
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

fn witnessed_keys(trees: &BTreeMap<String, SyntaxNode>, supertypes: &Supertypes) -> Table {
    let mut requirements = sdk_requirements();
    for protocol in trees.values().flat_map(type_declarations).filter(|d| d.kind == "protocol_declaration") {
        let Some(name) = type_name(protocol) else {
            continue;
        };
        for method in descendants(protocol, "protocol_method_declaration").into_iter().filter(|m| is_async(m)) {
            requirements.entry(name.clone()).or_default().insert(key(method));
        }
    }
    let keys = |type_: &String| lineage(type_, supertypes).iter().filter_map(|t| requirements.get(t)).flatten().cloned().collect();
    supertypes.keys().map(|type_| (type_.clone(), keys(type_))).collect()
}

fn reportable(function: &SyntaxNode, type_: Option<&str>, project: &Kept) -> bool {
    let key = key(function);
    let name = key.split('(').next().unwrap_or_default();
    is_async(function)
        && !has_token(function, "await")
        && !carries(function, "override")
        // `@concurrent` is only valid on an async function, so it cannot be dropped.
        &&!carries(function, "concurrent")
        && !type_.and_then(|type_| project.witnessed.get(type_)).is_some_and(|keys| keys.contains(&key))
        && !project.values.contains(type_, name, &key)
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
