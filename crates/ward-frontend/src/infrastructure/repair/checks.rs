//! The checks every list of repairs has to pass, used by the tests of each language.

use super::{Lists, Repair};
use tree_sitter::Node;

/// How a language read one example.
pub(crate) struct Read {
    /// Every node of the tree with its kind and bytes (see [`outline`]).
    pub(crate) tree: String,
    pub(crate) failed: bool,
    /// The names of the repairs that were kept.
    pub(crate) applied: Vec<&'static str>,
}

/// Every node of a tree, so two trees are equal only when a rule could not tell them apart.
pub(crate) fn outline(node: Node) -> String {
    let mut cursor = node.walk();
    let children: Vec<String> = node.children(&mut cursor).map(outline).collect();
    format!("({} {}..{} {})", node.kind(), node.start_byte(), node.end_byte(), children.join(" "))
}

/// What is wrong with the lists of `language`, one line each, naming the language and the repair.
/// `read` parses a text with the lists it is given.
pub(crate) fn faults<T>(language: &str, lists: &Lists<T>, read: impl Fn(&str, &Lists<T>) -> Read) -> Vec<String> {
    let mut faults = Vec::new();
    let mut names = Vec::new();
    for repair in lists.rewrites.iter().chain(lists.repairs) {
        let mut fault = |what: &str| faults.push(format!("{language} repair `{}` {what}", repair.name));
        if names.contains(&repair.name) {
            fault("has the name of another one");
        }
        names.push(repair.name);
        if repair.example.trim().is_empty() {
            fault("has no example");
            continue;
        }
        let rewrites = without(lists.rewrites, repair.name);
        let repairs = without(lists.repairs, repair.name);
        let with = read(repair.example, lists);
        let alone = read(repair.example, &Lists { rewrites: &rewrites, repairs: &repairs });
        if with.failed {
            fault("has an example that is not read");
        }
        if repairs.len() < lists.repairs.len() {
            if !alone.failed {
                fault("has an example that is read without it");
            }
            if !with.applied.contains(&repair.name) {
                fault("is not applied to its example");
            }
        } else if alone.tree == with.tree {
            fault("has an example that gives the same tree without it");
        }
    }
    faults
}

fn without<T>(list: &[Repair<T>], name: &str) -> Vec<Repair<T>> {
    list.iter()
        .filter(|repair| repair.name != name)
        .map(|repair| Repair { name: repair.name, example: repair.example, edits: repair.edits })
        .collect()
}
