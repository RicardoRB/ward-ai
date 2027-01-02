//! The rules about fields that must not be null and are not set by every constructor.
use super::flow::{Call, assigns, call, is_assignment_of, non_null};
use super::model::{Field, Method, Type};
use super::syntax;
use super::values::shadowed;
use super::lifecycle::called_after_construction;
use super::set_up::always_set_up;
use super::{Unit, hit};
use crate::domain::checks::finder_checks::Hit;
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

/// A field of a type without constructors that is not set by an initializer block, nor by a method
/// that sets the object up.
pub(super) fn field_no_init(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        let lombok = ty.annotations.iter().any(|name| CONSTRUCTORS.contains(&name.as_str()));
        if ty.methods.iter().any(|method| method.constructor) || lombok {
            continue;
        }
        hits.extend(
            unset(&unit.types, ty)
                .iter()
                .filter(|field| !set_by_container(unit, ty, &field.name) && !always_set_up(unit, ty, &field.name))
                .map(|field| hit(field.node, field.name.clone())),
        );
    }
    hits
}

/// A constructor that leaves a field that must not be null unset, which no method that the
/// container calls next sets either.
pub(super) fn method_no_init(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        for method in ty.methods.iter().filter(|m| m.constructor && m.body.is_some()) {
            if delegates(method) || jpa_constructor(ty, method) || syntax::always_throws(method.body) {
                continue;
            }
            let mut missing = missing(&unit.types, ty, method);
            missing.retain(|name| !set_by_container(unit, ty, name));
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
            for field in unset(&unit.types, ty) {
                if let Some(read) = first_read(method, &field.name)
                    && !set_by_a_call_before(&unit.types, ty, method, &field.name, read)
                {
                    hits.push(hit(read, field.name.clone()));
                }
            }
        }
    }
    hits
}

/// Whether a method that the container calls once the object is built sets the field.
fn set_by_container(unit: &Unit<'_>, ty: &Type<'_>, name: &str) -> bool {
    called_after_construction(unit, ty).into_iter().any(|method| {
        // A `@PostConstruct` method counts as it did before the others did: with a set anywhere.
        let every_path = !method.notes.has("PostConstruct");
        let setter = Setter { types: &unit.types, name, every_path };
        setter.sets(ty, method.body, &shadowed(method))
    })
}

/// The fields that no initializer block or initializer method sets.
fn unset<'a, 'b>(types: &[Type<'a>], ty: &'b Type<'a>) -> Vec<&'b Field<'a>> {
    ty.fields
        .iter()
        .filter(|field| required(ty, field) && !initialized_elsewhere(types, ty, &field.name))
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

fn initialized_elsewhere(types: &[Type<'_>], ty: &Type<'_>, name: &str) -> bool {
    let none = BTreeSet::new();
    let setter = Setter { types, name, every_path: false };
    ty.initializers
        .iter()
        .any(|init| setter.sets(ty, Some(init), &none))
        || ty
        .methods
        .iter()
        .filter(|method| INITIALIZERS.iter().any(|note| method.notes.has(note)))
        .any(|method| setter.sets(ty, method.body, &none))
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

fn missing(types: &[Type<'_>], ty: &Type<'_>, constructor: &Method<'_>) -> Vec<String> {
    let hidden = shadowed(constructor);
    unset(types, ty)
        .iter()
        .map(|field| field.name.clone())
        .filter(|name| !Setter { types, name, every_path: false }.sets(ty, constructor.body, &hidden))
        .collect()
}

/// Whether a method called before `read` in the constructor sets the field `name`.
fn set_by_a_call_before(
    types: &[Type<'_>],
    ty: &Type<'_>,
    constructor: &Method<'_>,
    name: &str,
    read: &SyntaxNode,
) -> bool {
    let setter = Setter { types, name, every_path: false };
    syntax::expressions(constructor.body)
        .into_iter()
        .filter(|expression| expression.span.end_offset() <= read.span.start_offset())
        .filter_map(call)
        .any(|found| setter.called(ty, &found, &mut BTreeSet::new()))
}

/// What sets the field `name`: an assignment, or a call of a method of the type that assigns it.
pub(super) struct Setter<'u, 'a> {
    pub types: &'u [Type<'a>],
    pub name: &'u str,
    /// Whether the field must be set on every way through a body, not only somewhere in it.
    pub every_path: bool,
}

impl<'a> Setter<'_, 'a> {
    pub fn sets(&self, ty: &Type<'a>, body: Option<&SyntaxNode>, hidden: &BTreeSet<String>) -> bool {
        self.reaches(ty, body, hidden, &mut BTreeSet::new())
    }

    /// Like [`Setter::sets`]; `seen` holds the start of each method already followed.
    fn reaches(
        &self,
        ty: &Type<'a>,
        body: Option<&SyntaxNode>,
        hidden: &BTreeSet<String>,
        seen: &mut BTreeSet<usize>,
    ) -> bool {
        if self.every_path {
            return body.is_some_and(|body| {
                syntax::on_every_path(body, self.name, &mut |expression| {
                    is_assignment_of(expression, self.name, hidden)
                        || call(expression).is_some_and(|found| self.called(ty, &found, &mut seen.clone()))
                })
            });
        }
        assigns(body, self.name, hidden)
            || syntax::expressions(body)
                .into_iter()
                .filter_map(call)
                .any(|found| self.called(ty, &found, seen))
    }

    /// Whether every method that the call can name sets the field: a method of `ty` by name and
    /// number of arguments, or one of a type around it that is handed `this`.
    fn called(&self, ty: &Type<'a>, found: &Call<'_>, seen: &mut BTreeSet<usize>) -> bool {
        let Some(owner) = self.owner(ty, found) else {
            return false;
        };
        let named: Vec<&Method<'a>> = owner
            .methods
            .iter()
            .filter(|m| !m.constructor && m.name == found.name && m.params.len() == found.args.len())
            .collect();
        let own = std::ptr::eq(owner, ty);
        !named.is_empty()
            && named.iter().all(|method| {
                self.sets_on_this(found, method)
                    || (own
                        && seen.insert(method.node.span.start_offset())
                        && self.reaches(ty, method.body, &shadowed(method), seen))
            })
    }

    /// The type whose method the call names: `ty` or a type around it.
    fn owner<'t>(&'t self, ty: &'t Type<'a>, found: &Call<'_>) -> Option<&'t Type<'a>> {
        let span = ty.node.span;
        let around = self.types.iter().rev().filter(|outer| {
            outer.node.span.start_offset() <= span.start_offset()
                && span.end_offset() <= outer.node.span.end_offset()
        });
        let mut around = around.filter(|outer| outer.methods.iter().any(|m| m.name == found.name));
        match found.receiver.as_str() {
            "this" => Some(ty),
            "" => around.next(),
            written => around.find(|outer| outer.name == written),
        }
    }

    /// Whether the method assigns the field of the parameter that the call hands `this` to.
    fn sets_on_this(&self, found: &Call<'_>, method: &Method<'a>) -> bool {
        found.args.iter().zip(&method.params).any(|(argument, param)| {
            let target = format!("{}.{}", param.name, self.name);
            text(argument) == "this"
                && syntax::expressions(method.body).into_iter().any(|expression| {
                    syntax::operator(expression) == "=" && text(&expression.children[0]) == target
                })
        })
    }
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
