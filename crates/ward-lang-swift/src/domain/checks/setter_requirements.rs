//! `swift-unused-setter-value` over the project: an empty setter is right when a `{ get set }`
//! requirement of a protocol of the project asks for the property, because the type has to give a
//! setter and has nothing to store.
use super::accessors::unused_setter_value;
use super::inheritance::{FileSupertypes, Supertypes, file_supertypes, lineage, members, supertypes, type_declarations, type_name};
use super::over_facts::{FactsCheck, Place};
use super::trees::{child, compact, descendants, has_token, leaves, token};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::rule::ProjectMatch;

/// A property: its name, and whether it is `static`.
type Property = (String, bool);

/// The settable properties each protocol requires.
type Required<'a> = HashMap<&'a str, HashSet<&'a Property>>;

/// The project check of the rule.
pub struct UnusedSetterValue {
    /// The rule's message.
    pub message: String,
}

/// The empty setters of one type declaration.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct EmptySetters {
    /// The type and the `P` of each `where Self: P`.
    owners: Vec<String>,
    /// Each property with an empty setter, and the offset of its `set`.
    setters: Vec<(Property, usize)>,
}

/// What one file says about setters.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetterFacts {
    supertypes: FileSupertypes,
    /// The settable properties that the protocols of the file require.
    required: BTreeMap<String, BTreeSet<Property>>,
    /// The `set` of every setter that does not use its value.
    unused: Vec<Place>,
    /// The empty setters, kept only for a file with an unused one.
    empty: Vec<EmptySetters>,
}

impl FactsCheck for UnusedSetterValue {
    type Facts = SetterFacts;

    fn read(&self, root: &SyntaxNode) -> SetterFacts {
        let unused: Vec<Place> = unused_setter_value(root).into_iter().map(Place).collect();
        let empty = if unused.is_empty() { Vec::new() } else { empty_setters(root) };
        SetterFacts { supertypes: file_supertypes(root), required: required(root), unused, empty }
    }

    fn report(&self, files: BTreeMap<&str, SetterFacts>) -> Vec<ProjectMatch> {
        let supertypes = supertypes(files.values().map(|file| &file.supertypes));
        let mut required = Required::new();
        for (name, properties) in files.values().flat_map(|file| &file.required) {
            required.entry(name).or_default().extend(properties);
        }
        let mut found = Vec::new();
        for (path, file) in &files {
            let asked = asked_setters(&file.empty, &supertypes, &required);
            let spans = file.unused.iter().filter(|place| !asked.contains(&place.0.start_offset()));
            found.extend(spans.map(|place| ProjectMatch { path: (*path).to_owned(), span: Some(place.0), message: self.message.clone() }));
        }
        found
    }
}

fn required(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<Property>> {
    let mut required: BTreeMap<String, BTreeSet<Property>> = BTreeMap::new();
    for protocol in type_declarations(root).into_iter().filter(|d| d.kind == "protocol_declaration") {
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

fn empty_setters(root: &SyntaxNode) -> Vec<EmptySetters> {
    let mut found = Vec::new();
    for declaration in type_declarations(root) {
        let Some(name) = type_name(declaration) else {
            continue;
        };
        let setters: Vec<(Property, usize)> = members(declaration, &["variable_declaration"])
            .into_iter()
            .filter_map(|property| {
                let name = compact(child(property, "variable_name")?);
                Some(((name, is_static(property)), empty_setter(property)?))
            })
            .collect();
        if !setters.is_empty() {
            let owners = std::iter::once(name).chain(constrained_self(declaration)).collect();
            found.push(EmptySetters { owners, setters });
        }
    }
    found
}

/// The offsets of the `set` of every empty setter that a protocol asks for.
fn asked_setters(declarations: &[EmptySetters], supertypes: &Supertypes, required: &Required<'_>) -> HashSet<usize> {
    let mut asked = HashSet::new();
    for declaration in declarations {
        let protocols = declaration.owners.iter().flat_map(|owner| lineage(owner, supertypes));
        let properties: HashSet<&Property> = protocols.filter_map(|t| required.get(t.as_str())).flatten().copied().collect();
        asked.extend(declaration.setters.iter().filter(|(property, _)| properties.contains(property)).map(|(_, offset)| *offset));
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
