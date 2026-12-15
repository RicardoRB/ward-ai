//! The rules about fields that must not be null and are not set by every constructor.
use super::flow::{assigns, non_null};
use super::model::{Field, Method, Type};
use super::values::shadowed;
use super::{Unit, hit};
use crate::domain::checks::support::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text};

const NULLNESS: [&str; 3] = ["NonNull", "Nonnull", "NotNull"];
const INITIALIZERS: [&str; 5] = ["Initializer", "BeforeEach", "BeforeAll", "Before", "BeforeClass"];
const JPA_TYPES: [&str; 3] = ["Entity", "Embeddable", "MappedSuperclass"];
const CONSTRUCTORS: [&str; 7] = [
    "AllArgsConstructor",
    "RequiredArgsConstructor",
    "NoArgsConstructor",
    "Data",
    "Value",
    "Builder",
    "SuperBuilder",
];

/// A field of a type without constructors that is not set by an initializer block.
pub(super) fn field_no_init(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        let lombok = ty.annotations.iter().any(|name| CONSTRUCTORS.contains(&name.as_str()));
        if ty.methods.iter().any(|method| method.constructor) || lombok {
            continue;
        }
        hits.extend(unset(ty).iter().map(|field| hit(field.node, field.name.clone())));
    }
    hits
}

/// A constructor that leaves a field that must not be null unset.
pub(super) fn method_no_init(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        for method in ty.methods.iter().filter(|m| m.constructor && m.body.is_some()) {
            if delegates(method) || jpa_constructor(ty, method) {
                continue;
            }
            let missing = missing(ty, method);
            if !missing.is_empty() {
                hits.push(hit(method.node, missing.join(", ")));
            }
        }
    }
    hits
}

/// A field that must not be null, read in a constructor before it is set.
pub(super) fn read_before_init(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        for method in ty.methods.iter().filter(|m| m.constructor && m.body.is_some()) {
            if delegates(method) {
                continue;
            }
            for field in unset(ty) {
                if let Some(read) = first_read(method, &field.name) {
                    hits.push(hit(read, field.name.clone()));
                }
            }
        }
    }
    hits
}

/// The fields that no initializer block or initializer method sets.
fn unset<'a, 'b>(ty: &'b Type<'a>) -> Vec<&'b Field<'a>> {
    ty.fields
        .iter()
        .filter(|field| required(ty, field) && !initialized_elsewhere(ty, &field.name))
        .collect()
}

fn required(ty: &Type<'_>, field: &Field<'_>) -> bool {
    let others = field
        .notes
        .names
        .iter()
        .any(|name| !NULLNESS.contains(&name.as_str()));
    !field.is_static
        && !field.init
        && !others
        && non_null(&field.notes, ty.marked, field.primitive())
}

fn initialized_elsewhere(ty: &Type<'_>, name: &str) -> bool {
    let none = BTreeSet::new();
    ty.initializers
        .iter()
        .any(|init| assigns(Some(init), name, &none))
        || ty
        .methods
        .iter()
        .filter(|method| INITIALIZERS.iter().any(|note| method.notes.has(note)))
        .any(|method| assigns(method.body, name, &none))
}

/// The empty no-argument constructor that JPA needs to create an entity.
fn jpa_constructor(ty: &Type<'_>, constructor: &Method<'_>) -> bool {
    constructor.params.is_empty()
        && constructor.body.is_some_and(|body| text(body) == "{}")
        && ty.annotations.iter().any(|name| JPA_TYPES.contains(&name.as_str()))
}

fn delegates(constructor: &Method<'_>) -> bool {
    constructor
        .body
        .is_some_and(|body| text(body).starts_with("{this("))
}

fn missing(ty: &Type<'_>, constructor: &Method<'_>) -> Vec<String> {
    let hidden = shadowed(constructor);
    unset(ty)
        .iter()
        .map(|field| field.name.clone())
        .filter(|name| !assigns(constructor.body, name, &hidden))
        .collect()
}

/// The first token of the constructor that reads the field `name`, unless the field is assigned
/// first or the name is hidden by a parameter or local.
fn first_read<'a>(method: &Method<'a>, name: &str) -> Option<&'a SyntaxNode> {
    if shadowed(method).contains(name) {
        return None;
    }
    let tokens = leaves(method.body?);
    let at = (0..tokens.len())
        .find(|&index| mentions(&tokens, index, name) && following(&tokens, index) != "(")?;
    (following(&tokens, at) != "=").then(|| tokens[at])
}

/// Whether the leaf at `index` is the field `name`, plain or after `this.`.
fn mentions(tokens: &[&SyntaxNode], index: usize, name: &str) -> bool {
    if leaf_text(tokens[index]) != name {
        return false;
    }
    let previous = if index > 0 { leaf_text(tokens[index - 1]) } else { "" };
    previous != "." || (index > 1 && leaf_text(tokens[index - 2]) == "this")
}

fn following<'a>(tokens: &[&'a SyntaxNode], index: usize) -> &'a str {
    tokens.get(index + 1).map_or("", |leaf| leaf_text(leaf))
}
