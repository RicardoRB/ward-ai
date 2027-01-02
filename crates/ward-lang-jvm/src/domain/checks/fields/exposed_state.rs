//! Code that hands out or takes in mutable state of a class, as SpotBugs' exposure patterns do.
//!
//! In return mode a method returns a field of a mutable type, or a buffer that shares the array of
//! a field; in store mode a method stores a mutable parameter, or a buffer around an array
//! parameter, in a field. A name that a local or parameter shadows is not told apart, since the
//! syntax tree does not bind names.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jsyntax::{assignment_target, assignment_value, assignments, modifier_texts};
use crate::domain::checks::members::{self, declaration, declaration_of};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const WRAP: &str = "^(?:[\\w.]*\\.)?\\w*Buffer\\.wrap\\((?:this\\.)?(\\w+)(?:,[^()]*)?\\)$";
const DUPLICATE: &str = "^(?:this\\.)?(\\w+)\\.(?:duplicate|slice)\\(\\)$";
const BUFFER_TYPE: &str = "^(?:[\\w.]*\\.)?\\w*Buffer$";
const EMPTY_ARRAY: &str =
    "=(?:new[\\w.<>?]+(?:\\[])*\\[0](?:\\[])*|new[\\w.<>?]+\\[]\\{}|\\{})[,;]?$";
const RETURN_PARTS: usize = 3;
const STATIC: &str = "static";

/// How the state of an object escapes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Exposure {
    /// A parameter is stored in a field.
    Stored,
    /// A field is returned.
    Returned,
}

/// What a reported method does.
pub struct Criteria {
    /// Whether a parameter is stored in a field, or a field is returned.
    pub exposure: Exposure,
    /// Whether the fields are the static ones.
    pub static_fields: bool,
    /// Whether the exposed object is a buffer sharing an array, not the array itself.
    pub buffers: bool,
    /// A pattern the type text of the field or parameter contains.
    pub types: Builtin,
    /// Whether the returning method must be public and static.
    pub public_static_method: bool,
}

struct Patterns {
    wrap: Builtin,
    duplicate: Builtin,
    buffer_type: Builtin,
    empty_array: Builtin,
}

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

/// The finder of the `exposed-state` check; `{value}` is the field.
pub fn exposed_state(criteria: Criteria) -> FindBoxed {
    let patterns = Patterns {
        wrap: regex(WRAP),
        duplicate: regex(DUPLICATE),
        buffer_type: regex(BUFFER_TYPE),
        empty_array: regex(EMPTY_ARRAY),
    };
    Box::new(move |root, _| find(root, &criteria, &patterns))
}

fn find(root: &SyntaxNode, criteria: &Criteria, patterns: &Patterns) -> Vec<Hit> {
    let mut hits = Vec::new();
    for visit in visits(root, &|kind| kind == "classDeclaration") {
        let fields = field_types(visit.node, criteria, patterns);
        for member in callable_members(visit.node) {
            if criteria.exposure == Exposure::Stored {
                stores(member, &fields, criteria, patterns, &mut hits);
            } else if returner_meets(member, criteria) {
                returns(
                    declaration_of(member),
                    &fields,
                    criteria,
                    patterns,
                    &mut hits,
                );
            }
        }
    }
    hits
}

fn class_members(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    members::body(class)
        .map(members::members)
        .unwrap_or_default()
}

fn callable_members(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    class_members(class)
        .into_iter()
        .filter(|m| {
            declaration(m)
                .is_some_and(|d| d.kind == members::METHOD || d.kind == members::CONSTRUCTOR)
        })
        .collect()
}

/// The text of the type a declaration carries, empty when the frontend gave none.
fn type_text(declaration: &SyntaxNode) -> String {
    declaration
        .children
        .iter()
        .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
        .map(text)
        .unwrap_or_default()
}

fn field_names(field: &SyntaxNode) -> Vec<String> {
    all_descendants(field)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .flat_map(|id| id.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

/// The fields of the class, static or not as the criteria say, by name to type text; in store mode
/// the fields holding a zero-length array are kept, otherwise they are left out.
fn field_types(
    class: &SyntaxNode,
    criteria: &Criteria,
    patterns: &Patterns,
) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    for member in class_members(class) {
        let Some(field) = declaration(member).filter(|d| d.kind == members::FIELD) else {
            continue;
        };
        let is_static = modifier_texts(member).iter().any(|m| m == STATIC);
        let kept = (criteria.exposure == Exposure::Stored) || !patterns.empty_array.is_match(&text(field));
        if is_static == criteria.static_fields && kept {
            let ty = type_text(field);
            for name in field_names(field) {
                fields.insert(name, ty.clone());
            }
        }
    }
    fields
}

fn returner_meets(member: &SyntaxNode, criteria: &Criteria) -> bool {
    let modifiers = modifier_texts(member);
    let is_static = modifiers.iter().any(|m| m == STATIC);
    if criteria.public_static_method {
        return is_static && modifiers.iter().any(|m| m == "public");
    }
    !modifiers.iter().any(|m| m == "private") && is_static == criteria.static_fields
}

fn returns(
    method: &SyntaxNode,
    fields: &BTreeMap<String, String>,
    criteria: &Criteria,
    patterns: &Patterns,
    hits: &mut Vec<Hit>,
) {
    for node in all_descendants(method) {
        let parts = &node.children;
        if node.kind == "statement"
            && parts.len() == RETURN_PARTS
            && parts[0].kind == "'return'"
            && parts[1].kind == "expression"
        {
            let exposed = exposed_field(&text(&parts[1]), fields, criteria, patterns);
            if !exposed.is_empty() {
                hits.push(Hit::with(node.span, exposed));
            }
        }
    }
}

fn matches_type(names: &BTreeMap<String, String>, name: &str, criteria: &Criteria) -> bool {
    names
        .get(name)
        .is_some_and(|ty| criteria.types.is_match(ty))
}

fn exposed_field(
    value: &str,
    fields: &BTreeMap<String, String>,
    criteria: &Criteria,
    patterns: &Patterns,
) -> String {
    let bare = value.strip_prefix("this.").unwrap_or(value);
    if !criteria.buffers {
        return if matches_type(fields, bare, criteria) {
            bare.to_owned()
        } else {
            String::new()
        };
    }
    if let Some(wrapped) = patterns.wrap.whole_captures(value)
        && matches_type(fields, wrapped.text(1), criteria)
    {
        return wrapped.text(1).to_owned();
    }
    patterns
        .duplicate
        .whole_captures(value)
        .map(|shared| shared.text(1).to_owned())
        .filter(|name| {
            fields
                .get(name)
                .is_some_and(|ty| patterns.buffer_type.is_whole_match(ty))
        })
        .unwrap_or_default()
}

fn stores(
    member: &SyntaxNode,
    fields: &BTreeMap<String, String>,
    criteria: &Criteria,
    patterns: &Patterns,
    hits: &mut Vec<Hit>,
) {
    let callable = declaration_of(member);
    let parameters = parameters(callable);
    for assignment in assignments(callable) {
        let target = assignment_target(assignment);
        let field = target.strip_prefix("this.").unwrap_or(&target);
        let value = assignment_value(assignment);
        if fields.contains_key(field) && stores_parameter(&value, &parameters, criteria, patterns) {
            hits.push(Hit::with(assignment.span, field));
        }
    }
}

fn stores_parameter(
    value: &str,
    parameters: &BTreeMap<String, String>,
    criteria: &Criteria,
    patterns: &Patterns,
) -> bool {
    if !criteria.buffers {
        return matches_type(parameters, value, criteria);
    }
    patterns
        .wrap
        .whole_captures(value)
        .is_some_and(|wrapped| matches_type(parameters, wrapped.text(1), criteria))
}

fn parameters(callable: &SyntaxNode) -> BTreeMap<String, String> {
    let mut parameters = BTreeMap::new();
    for node in all_descendants(callable) {
        if node.kind == "formalParameter" {
            let ty = type_text(node);
            for id in node
                .children
                .iter()
                .filter(|c| c.kind == "variableDeclaratorId")
            {
                parameters.insert(text(id), ty.clone());
            }
        }
    }
    parameters
}
