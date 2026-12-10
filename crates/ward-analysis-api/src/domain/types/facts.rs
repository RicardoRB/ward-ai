//! The facts a type resolver can give about a span.

use super::refs::{TypeRef, TypeShape};
use std::collections::BTreeMap;

/// A kind of fact to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FactKind {
    /// The type of an expression.
    Type,
    /// The shape of a declared type.
    Shape,
    /// The target of a call.
    Call,
    /// Annotations.
    Annotations,
    /// The methods a method overrides.
    Overrides,
    /// The exceptions a call may throw.
    Throws,
    /// The value of a constant expression.
    Constant,
    /// The members of a type.
    Members,
}

/// The value of a constant expression.
#[derive(Debug, Clone, PartialEq)]
pub enum ConstantValue {
    /// A string.
    Text(String),
    /// A boolean.
    Bool(bool),
    /// An integer.
    Long(i64),
    /// A floating point number.
    Double(f64),
}

/// A field of a type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldRef {
    /// The name.
    pub name: String,
    /// The type, when known.
    pub ty: Option<TypeRef>,
    /// Whether the field is static.
    pub is_static: bool,
    /// The annotations.
    pub annotations: Vec<String>,
}

/// The method a call resolves to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CallTarget {
    /// The type that declares the method.
    pub declaring_type: Option<TypeRef>,
    /// The method name.
    pub name: String,
    /// The parameter types.
    pub parameters: Vec<TypeRef>,
    /// The return type, when known.
    pub return_type: Option<TypeRef>,
    /// Whether the method is static.
    pub is_static: bool,
    /// Whether the last parameter is variadic.
    pub is_varargs: bool,
    /// The annotations of the method.
    pub annotations: Vec<String>,
    /// The annotations of each parameter.
    pub parameter_annotations: Vec<Vec<String>>,
    /// The annotations of the declaring type.
    pub declaring_annotations: Vec<String>,
    /// Other methods this one is compatible with.
    pub compatible_with: Vec<String>,
    /// The type parameters of the method.
    pub type_parameters: Vec<String>,
    /// The type parameters of the declaring type.
    pub declaring_type_parameters: Vec<String>,
    /// Whether the method is final, when known.
    pub is_final: Option<bool>,
    /// The annotation values of the method, by annotation.
    pub annotation_values: BTreeMap<String, Vec<String>>,
    /// The annotation values of the declaring type, by annotation.
    pub declaring_annotation_values: BTreeMap<String, Vec<String>>,
    /// Whether the method is abstract, when known.
    pub is_abstract: Option<bool>,
}

/// The members of a type and what it inherits.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeMembers {
    /// The methods the type declares.
    pub methods: Vec<CallTarget>,
    /// How many declared methods are left out of `methods` because a type they name is unknown.
    pub unresolved_methods: usize,
    /// The fields the type declares.
    pub fields: Vec<FieldRef>,
    /// The supertypes, all the way up.
    pub ancestors: Vec<TypeRef>,
    /// The annotations of the type.
    pub annotations: Vec<String>,
    /// The methods the type inherits.
    pub inherited_methods: Vec<CallTarget>,
    /// The fields the type inherits.
    pub inherited_fields: Vec<FieldRef>,
    /// The annotation values of the type, by annotation.
    pub annotation_values: BTreeMap<String, Vec<String>>,
    /// The components of a record.
    pub components: Vec<TypeComponent>,
}

/// A component of a record, or any other part with a type, a shape and members.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeComponent {
    /// The type.
    pub ty: Option<TypeRef>,
    /// The shape.
    pub shape: Option<TypeShape>,
    /// The members.
    pub members: Option<TypeMembers>,
}

impl TypeComponent {
    /// Whether the type, the shape and the members are all known.
    #[must_use]
    pub const fn known(&self) -> bool {
        self.ty.is_some() && self.shape.is_some() && self.members.is_some()
    }
}

/// Every fact known about one span; an unknown one is empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpanFacts {
    /// The type of the expression.
    pub ty: Option<TypeRef>,
    /// The shape of the type.
    pub shape: Option<TypeShape>,
    /// The call target.
    pub call: Option<CallTarget>,
    /// The annotations.
    pub annotations: Vec<String>,
    /// The nullness scopes in force.
    pub scopes: Vec<String>,
    /// The overridden methods.
    pub overrides: Vec<CallTarget>,
    /// The exceptions thrown.
    pub thrown: Vec<TypeRef>,
    /// The constant value.
    pub constant: Option<ConstantValue>,
    /// The members of the type, shared by every span of that type.
    pub members: Option<std::sync::Arc<TypeMembers>>,
}
