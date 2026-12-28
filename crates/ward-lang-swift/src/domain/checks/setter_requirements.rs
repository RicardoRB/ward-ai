//! `swift-unused-setter-value` over the project: an empty setter is right when a `{ get set }`
//! requirement of a protocol of the project asks for the property, because the type has to give a
//! setter and has nothing to store.
use super::accessors::unused_setter_value;
use super::inheritance::{Supertypes, lineage, members, supertypes, type_declarations, type_name};
use super::trees::{child, compact, descendants, has_token, leaves, token};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

/// The settable properties each protocol requires: the name, and whether it is `static`.
type Required = HashMap<String, HashSet<(String, bool)>>;

/// The project check of the rule.
pub struct UnusedSetterValue {
    /// The rule's message.
    pub message: String,
}

impl ProjectCheck for UnusedSetterValue {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let supertypes = supertypes(trees);
        let required = required(trees);
        let mut found = Vec::new();
        for (path, tree) in trees {
            let asked = asked_setters(tree, &supertypes, &required);
            let spans = unused_setter_value(tree).into_iter().filter(|span| !asked.contains(&span.start_offset()));
            found.extend(spans.map(|span| ProjectMatch { path: path.clone(), span: Some(span), message: self.message.clone() }));
        }
        found
    }
}

fn required(trees: &BTreeMap<String, SyntaxNode>) -> Required {
    let mut required = Required::new();
    for protocol in trees.values().flat_map(type_declarations).filter(|d| d.kind == "protocol_declaration") {
        let Some(name) = type_name(protocol) else {
            continue;
        };
        for property in descendants(protocol, "protocol_property_declaration") {
            let settable = !descendants(property, "setter_keyword_clause").is_empty();
            if let Some(member) = child(property, "variable_name").filter(|_| settable) {
                required.entry(name.clone()).or_default().insert((compact(member), is_static(property)));
            }
        }
    }
    required
}

fn is_static(declaration: &SyntaxNode) -> bool {
    child(declaration, "variable_declaration_head").is_some_and(|head| has_token(head, "static") || has_token(head, "class"))
}

/// The offsets of the `set` of every empty setter that a protocol asks for.
fn asked_setters(tree: &SyntaxNode, supertypes: &Supertypes, required: &Required) -> HashSet<usize> {
    let mut asked = HashSet::new();
    for declaration in type_declarations(tree) {
        let Some(name) = type_name(declaration) else {
            continue;
        };
        let owners = std::iter::once(name).chain(constrained_self(declaration));
        let properties: HashSet<&(String, bool)> =
            owners.flat_map(|owner| lineage(&owner, supertypes)).filter_map(|t| required.get(&t)).flatten().collect();
        for property in members(declaration, &["variable_declaration"]) {
            let wanted = child(property, "variable_name").is_some_and(|n| properties.contains(&(compact(n), is_static(property))));
            asked.extend(empty_setter(property).filter(|_| wanted));
        }
    }
    asked
}

/// The `P` of each `where Self: P` of an extension, whose members can witness the requirements of `P`.
fn constrained_self(declaration: &SyntaxNode) -> Vec<String> {
    child(declaration, "generic_where_clause")
        .map(|clause| descendants(clause, "conformance_requirement"))
        .unwrap_or_default()
        .into_iter()
        .filter(|requirement| child(requirement, "self_requirement_type").is_some())
        .filter_map(|requirement| child(requirement, "type_identifier").map(compact))
        .collect()
}

fn empty_setter(property: &SyntaxNode) -> Option<usize> {
    let setter = child(child(property, "getter_setter_block")?, "setter_clause")?;
    let empty = leaves(child(setter, "code_block")?).len() == 2;
    let set = leaves(setter).into_iter().find(|leaf| token(leaf) == Some("set"))?;
    empty.then(|| set.span.start_offset())
}
