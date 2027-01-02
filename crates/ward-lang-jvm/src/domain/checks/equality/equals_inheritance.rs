//! A class whose `equals` and `hashCode` do not fit the ones it inherits, read from the declared
//! methods and the inherited methods of the member facts. It reports nothing when the member
//! facts of the class are unknown.
use crate::domain::checks::equality::effective_equals::{equals_of, inherited_equals, is_identity};
use crate::domain::checks::jnodes::{
    flat, holder_modifiers, is_object, kid, members_of, methods_of, modifiers, name, parameter_types,
};
use crate::domain::checks::members::FIELD;
use crate::domain::checks::finder_checks::TypedFind;
use crate::domain::types::equality::declaration_requires_super;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FactKind, TypeMembers, TypeShape, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const CLASS: &str = "classDeclaration";
const TYPE_TYPE: &str = "typeType";
const EQUALS: &str = "equals";
const HASH_CODE: &str = "hashCode";
const OBJECT: &str = "java.lang.Object";
/// The interfaces whose documentation fixes `equals` for every implementation.
const CONTRACTS: [&str; 4] = ["java.util.List", "java.util.Set", "java.util.Map", "java.util.Map.Entry"];

/// What the check looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// An `equals(Self)` and no `equals(Object)` in a class extending one that has it.
    CovariantEqualsOverInherited,
    /// Fields added to a superclass with `equals(Object)` without overriding it.
    FieldsWithoutEquals,
    /// A `hashCode()` in a class that inherits `equals(Object)` from `Object`.
    HashCodeWithObjectEquals,
    /// `equals` from an abstract class and `hashCode` from `Object`.
    InheritedEqualsWithObjectHashCode,
    /// An `equals(Object)` that tests `instanceof` its own class over a superclass that already
    /// has an `equals(Object)` other than the one of `Object`.
    NotSymmetric,
}

impl Mode {
    /// The mode written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "covariant-equals-over-inherited" => Some(Self::CovariantEqualsOverInherited),
            "fields-without-equals" => Some(Self::FieldsWithoutEquals),
            "hash-code-with-object-equals" => Some(Self::HashCodeWithObjectEquals),
            "inherited-equals-with-object-hash-code" => {
                Some(Self::InheritedEqualsWithObjectHashCode)
            }
            "not-symmetric" => Some(Self::NotSymmetric),
            _ => None,
        }
    }
}

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[CLASS, TYPE_TYPE], &[FactKind::Members, FactKind::Shape])
}

/// What a class declares and what it inherits.
struct Subject<'a> {
    visit: &'a Visit<'a>,
    own: Vec<&'a SyntaxNode>,
    members: &'a TypeMembers,
}

impl Subject<'_> {
    fn declares_equals(&self) -> bool {
        self.own.iter().any(|m| {
            let params = parameter_types(m);
            name(m) == EQUALS && params.len() == 1 && is_object(&params[0])
        })
    }

    fn declared(&self, wanted: &str, parameters: usize) -> Option<Span> {
        self.own
            .iter()
            .find(|m| name(m) == wanted && parameter_types(m).len() == parameters)
            .map(|m| identifier(m))
    }

    fn inherits_other_equals(&self) -> bool {
        inherits(self.members, EQUALS, 1, false)
    }
}

fn identifier(method: &SyntaxNode) -> Span {
    kid(method, "identifier").unwrap_or(method).span
}

fn inherits(members: &TypeMembers, wanted: &str, parameters: usize, object: bool) -> bool {
    members
        .inherited_methods
        .iter()
        .filter(|m| m.name == wanted && !m.is_static && m.parameters.len() == parameters)
        .filter(|m| parameters == 0 || m.parameters[0].name == OBJECT)
        .filter_map(|m| m.declaring_type.as_ref())
        .any(|declaring| (declaring.name == OBJECT) == object)
}

/// The finder of the `equals-inheritance` check.
pub fn equals_inheritance(mode: Mode) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == CLASS)
            .iter()
            .filter_map(|visit| {
                let members = types.members_of(&visit.node.span)?;
                let subject = Subject {
                    visit,
                    own: methods_of(visit.node),
                    members,
                };
                judge(mode, &subject, types)
            })
            .collect()
    })
}

fn judge(mode: Mode, subject: &Subject<'_>, types: &UnitTypeFacts) -> Option<Span> {
    match mode {
        Mode::CovariantEqualsOverInherited => covariant_over_inherited(subject),
        Mode::FieldsWithoutEquals => fields_without_equals(subject, types),
        Mode::HashCodeWithObjectEquals => hash_code_with_object_equals(subject),
        Mode::InheritedEqualsWithObjectHashCode => inherited_equals_object_hash(subject, types),
        Mode::NotSymmetric => not_symmetric(subject, types),
    }
}

fn covariant_over_inherited(subject: &Subject<'_>) -> Option<Span> {
    let type_name = name(subject.visit.node);
    let is_abstract = modifiers(subject.visit).iter().any(|m| m == "abstract");
    if is_abstract || subject.declares_equals() || !subject.inherits_other_equals() {
        return None;
    }
    subject
        .own
        .iter()
        .find(|m| name(m) == EQUALS && parameter_types(m) == [type_name.clone()])
        .map(|m| identifier(m))
}

fn not_symmetric(subject: &Subject<'_>, types: &UnitTypeFacts) -> Option<Span> {
    let class = subject.visit.node;
    let extends = class.children.iter().any(|c| c.kind == "'extends'");
    if !extends || !subject.inherits_other_equals() {
        return None;
    }
    let own = name(class);
    let shape = types.shape_of(&class.span);
    subject
        .own
        .iter()
        .find(|m| tests_own_class(m, &own))
        .filter(|m| !refines(m, subject.members, shape))
        .map(|_| class.span)
}

/// Whether `m` asks the inherited `equals` and that one already tells the classes apart, so no
/// instance of the superclass is equal to one of this class. An inherited body that cannot be read
/// may do so.
fn refines(m: &SyntaxNode, members: &TypeMembers, shape: Option<&TypeShape>) -> bool {
    declaration_requires_super(m)
        && inherited_equals(members, shape).is_some_and(|parent| {
            parent.is_abstract != Some(true) && parent.body.equals.as_ref().is_none_or(|body| body.compares_class)
        })
}

/// Whether `m` is `equals(Object)` and its body tests the parameter `instanceof` the class `own`.
fn tests_own_class(m: &SyntaxNode, own: &str) -> bool {
    let params = parameter_types(m);
    if name(m) != EQUALS || params.len() != 1 || !is_object(&params[0]) {
        return false;
    }
    let Some(parameter) = visits(m, &|k| k == "variableDeclaratorId").first().map(|v| flat(v.node))
    else {
        return false;
    };
    visits(m, &|k| k == "expression").iter().any(|visit| {
        matches!(visit.node.children.as_slice(), [operand, operator, tested]
            if operator.kind == "'instanceof'" && flat(operand) == parameter && names_type(tested, own))
    })
}

/// Whether the type or pattern `tested` is of the simple name `own`.
fn names_type(tested: &SyntaxNode, own: &str) -> bool {
    visits(tested, &|k| k == "classType").first().is_some_and(|class| {
        class.node.children.first().is_some_and(|first| first.kind == "typeIdentifier" && flat(first) == own)
    })
}

/// Whether one of the ancestors fixes what being equal means for every implementation.
fn has_contract(members: &TypeMembers) -> bool {
    members.ancestors.iter().any(|a| CONTRACTS.contains(&a.name.as_str()))
}

/// The names of the instance fields the class declares.
fn instance_fields(class: &SyntaxNode) -> Vec<String> {
    members_of(class)
        .into_iter()
        .filter(|member| member.node.kind == FIELD && !holder_modifiers(member.holder).iter().any(|m| m == "static"))
        .flat_map(|member| visits(member.node, &|k| k == "variableDeclaratorId").into_iter().map(|v| flat(v.node)).collect::<Vec<_>>())
        .collect()
}

/// Whether `method` takes no argument and only returns the field `field`.
fn returns_field(method: &SyntaxNode, field: &str) -> bool {
    let statements = visits(method, &|k| k == "blockStatement");
    parameter_types(method).is_empty()
        && matches!(statements.as_slice(), [only] if flat(only.node) == format!("return{field};") || flat(only.node) == format!("returnthis.{field};"))
}

/// Whether the inherited `equals` reads every one of `fields` through an accessor the class
/// implements.
fn read_by(subject: &Subject<'_>, parent: &CallTarget, fields: &[String]) -> bool {
    let Some(body) = &parent.body.equals else { return false };
    fields.iter().all(|field| {
        subject.own.iter().any(|m| body.accessors.contains(&name(m)) && returns_field(m, field))
    })
}

fn fields_without_equals(subject: &Subject<'_>, types: &UnitTypeFacts) -> Option<Span> {
    let class = subject.visit.node;
    let fields = instance_fields(class);
    if fields.is_empty() || subject.declares_equals() || !subject.inherits_other_equals() || has_contract(subject.members) {
        return None;
    }
    let parent = equals_of(subject.members, types.shape_of(&class.span))?;
    (!is_identity(parent) && !read_by(subject, parent, &fields)).then_some(class.span)
}

fn hash_code_with_object_equals(subject: &Subject<'_>) -> Option<Span> {
    let hash = subject.declared(HASH_CODE, 0)?;
    let fits = !subject.declares_equals()
        && inherits(subject.members, EQUALS, 1, true)
        && !subject.inherits_other_equals();
    fits.then_some(hash)
}

fn inherited_equals_object_hash(subject: &Subject<'_>, types: &UnitTypeFacts) -> Option<Span> {
    let class = subject.visit.node;
    let members = subject.members;
    let fits = !subject.declares_equals()
        && subject.declared(HASH_CODE, 0).is_none()
        && subject.inherits_other_equals()
        && inherits(members, HASH_CODE, 0, true)
        && !inherits(members, HASH_CODE, 0, false)
        && abstract_superclass(class, types);
    fits.then_some(class.span)
}

fn abstract_superclass(class: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    class.children.windows(2).any(|pair| {
        pair[0].kind == "'extends'"
            && pair[1].kind == TYPE_TYPE
            && types
                .shape_of(&pair[1].span)
                .is_some_and(|shape| shape.is_abstract)
    })
}
