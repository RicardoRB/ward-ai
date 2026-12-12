//! `swift-async-without-await`, as `SwiftAsyncWithoutAwaitCheck` finds it over the whole project:
//! an `async` function with no `await` that witnesses no `async` requirement of a protocol its type
//! conforms to, in the project or in the SDK table.
use super::trees::{child, compact, descendants, has_token, token};
use super::types::{declared_name, inherited};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const SDK: &str = include_str!("../../../../../crates/ward-lang-swift/resources/dev/ward/analysis/lang/swift/sdk/async-requirements.txt");
const TYPES: [&str; 6] = [
    "class_declaration",
    "struct_declaration",
    "enum_declaration",
    "actor_declaration",
    "extension_declaration",
    "protocol_declaration",
];

type Table = HashMap<String, HashSet<String>>;

/// The project check of the rule.
pub struct AsyncWithoutAwait {
    /// The rule's message.
    pub message: String,
}

impl ProjectCheck for AsyncWithoutAwait {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let witnessed = witnessed_keys(trees);
        let mut found = Vec::new();
        for (path, tree) in trees {
            self.scan(tree, None, &witnessed, path, &mut found);
        }
        found
    }
}

impl AsyncWithoutAwait {
    fn scan(&self, node: &SyntaxNode, type_: Option<&str>, witnessed: &Table, path: &str, found: &mut Vec<ProjectMatch>) {
        if node.kind == "function_declaration" && reportable(node, type_, witnessed) {
            found.push(ProjectMatch { path: path.to_owned(), span: Some(node.span), message: self.message.clone() });
        }
        let named = TYPES.contains(&node.kind.as_str()).then(|| declared_name(node));
        let inner = match named {
            _ if matches!(node.kind.as_str(), "function_declaration" | "closure_expression") => None,
            Some(name) => name,
            None => type_.map(str::to_owned),
        };
        node.children.iter().for_each(|child| self.scan(child, inner.as_deref(), witnessed, path, found));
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

fn witnessed_keys(trees: &BTreeMap<String, SyntaxNode>) -> Table {
    let mut requirements = sdk_requirements();
    let mut inherits = Table::new();
    for tree in trees.values() {
        for kind in TYPES {
            for declaration in descendants(tree, kind) {
                record(declaration, &mut requirements, &mut inherits);
            }
        }
    }
    inherits.keys().map(|type_| (type_.clone(), closure(type_, &requirements, &inherits))).collect()
}

fn record(declaration: &SyntaxNode, requirements: &mut Table, inherits: &mut Table) {
    let Some(name) = declared_name(declaration) else {
        return;
    };
    inherits.entry(name.clone()).or_default().extend(inherited(declaration));
    if declaration.kind == "protocol_declaration" {
        for method in descendants(declaration, "protocol_method_declaration").into_iter().filter(|m| is_async(m)) {
            requirements.entry(name.clone()).or_default().insert(key(method));
        }
    }
}

fn closure(type_: &str, requirements: &Table, inherits: &Table) -> HashSet<String> {
    let mut keys = HashSet::new();
    let mut seen = HashSet::new();
    let mut pending = vec![type_.to_owned()];
    while let Some(next) = pending.pop() {
        if seen.insert(next.clone()) {
            keys.extend(requirements.get(&next).into_iter().flatten().cloned());
            pending.extend(inherits.get(&next).into_iter().flatten().cloned());
        }
    }
    keys
}

fn reportable(function: &SyntaxNode, type_: Option<&str>, witnessed: &Table) -> bool {
    is_async(function)
        && !has_token(function, "await")
        && !carries(function, "override")
        // `@concurrent` is only valid on an async function, so it cannot be dropped.
        && !carries(function, "concurrent")
        && !type_.and_then(|type_| witnessed.get(type_)).is_some_and(|keys| keys.contains(&key(function)))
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
