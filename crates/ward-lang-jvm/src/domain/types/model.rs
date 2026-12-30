//! The classes the typer knows: from a class file, or from a source declaration.
use super::holds::Summary;
use super::jtype::JType;
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::types::ConstantValue;

pub(super) const PUBLIC: u16 = 0x0001;
pub(super) const PRIVATE: u16 = 0x0002;
pub(super) const PROTECTED: u16 = 0x0004;
pub(super) const STATIC: u16 = 0x0008;
pub(super) const FINAL: u16 = 0x0010;
pub(super) const VARARGS: u16 = 0x0080;
pub(super) const ABSTRACT: u16 = 0x0400;
/// Not a JVM flag: the Kotlin function is `suspend`, so the JVM method takes a trailing `Continuation`.
pub(super) const SUSPEND: u16 = 0x2000;
/// A source method that no subclass can override and whose body always throws.
pub(super) const NEVER_RETURNS: u16 = 0x4000;
pub(super) const CONSTRUCTOR: &str = "<init>";

/// The element values of annotations by `<annotation>#<element>`: strings, class names, enum
/// constant names, booleans and numbers as text, a list of them for an array.
pub(super) type AnnotationValues = BTreeMap<String, Vec<String>>;

/// The name a parameter gets in place of an annotation when its type is a variable that admits null.
/// It ends as `@Nullable` does and is no annotation of any library, so only the last part matches it.
pub(crate) const NULLABLE_BOUND: &str = "ward.bound.Nullable";
/// The annotation whose value names the type parameter a parameter must be compatible with.
pub(super) const COMPATIBLE_WITH: &str = "com.google.errorprone.annotations.CompatibleWith";

/// What a class is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

/// A declared type parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TypeParam {
    pub name: String,
    pub bounds: Vec<JType>,
}

/// A field of a class.
#[derive(Debug, Clone)]
pub(super) struct JvmField {
    pub name: String,
    pub access: u16,
    pub ty: JType,
    pub constant: Option<ConstantValue>,
    pub annotations: Vec<String>,
}

/// A method or constructor of a class.
#[derive(Debug, Clone)]
pub(super) struct JvmMethod {
    pub name: String,
    pub access: u16,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<JType>,
    pub returns: JType,
    pub thrown: Vec<JType>,
    pub annotations: Vec<String>,
    pub param_annotations: Vec<Vec<String>>,
    /// The `@CompatibleWith` value of each parameter, empty text for none.
    pub compatible_with: Vec<String>,
    pub annotation_values: AnnotationValues,
    /// The name of each parameter, in order of `params`; empty when the declaration does not give them.
    pub param_names: Vec<String>,
    /// What the body does, when the method is an `equals(Object)` whose body was read.
    pub equals: Option<RawEquals>,
    /// What the body says its result, or the object a constructor builds, holds; only for a
    /// method of a Java source.
    pub holds: Option<Arc<Summary>>,
}

/// The whole body of an `equals(Object)` that is a single `return`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnlyReturn {
    /// `return this == o;`
    Identity,
    /// `return super.equals(o);`
    AsksSuper,
}

/// What the body of an `equals(Object)` does on its own, before the inherited `equals` it asks is
/// looked at.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct RawEquals {
    /// What the whole body is, when it is a single `return` of a known form.
    pub only: Option<OnlyReturn>,
    /// It compares `getClass()` of `this` with the one of the argument.
    pub compares_class: bool,
    /// Equality needs `super.equals(o)` to be true.
    pub requires_super: bool,
    /// The simple names of the types the argument is tested with or cast to, sorted.
    pub accepts: Vec<String>,
    /// The methods without parameters it calls on `this` or on the argument, sorted.
    pub accessors: Vec<String>,
}

impl JvmMethod {
    pub(super) fn is_static(&self) -> bool {
        self.access & STATIC != 0
    }

    pub(super) fn is_suspend(&self) -> bool {
        self.access & SUSPEND != 0
    }

    pub(super) fn is_varargs(&self) -> bool {
        self.access & VARARGS != 0
    }

    pub(super) fn is_constructor(&self) -> bool {
        self.name == CONSTRUCTOR
    }

    /// Whether this is `equals(Object)`.
    pub(super) fn is_object_equals(&self) -> bool {
        self.name == "equals" && !self.is_static() && self.params.len() == 1 && self.params[0] == JType::object()
    }
}

/// A method the source declares that the class model leaves out of its methods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unresolved {
    pub name: String,
    pub arity: Arity,
}

/// The numbers of arguments a method can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Arity {
    pub least: usize,
    /// None for a variable arity method.
    pub most: Option<usize>,
}

impl Arity {
    pub(super) fn takes(self, arguments: usize) -> bool {
        arguments >= self.least && self.most.is_none_or(|most| arguments <= most)
    }
}

/// A class, interface, enum, record or annotation type.
#[derive(Debug, Clone)]
pub(super) struct JvmClass {
    pub name: String,
    pub kind: Kind,
    pub access: u16,
    pub superclass: Option<JType>,
    pub interfaces: Vec<JType>,
    pub type_params: Vec<TypeParam>,
    pub fields: Vec<JvmField>,
    pub methods: Vec<JvmMethod>,
    /// The methods declared in source whose parameter or return type did not resolve. They are no
    /// candidates of a lookup, but a call of their name may reach them.
    pub unresolved: Vec<Unresolved>,
    pub annotations: Vec<String>,
    pub annotation_values: AnnotationValues,
    pub member_classes: Vec<String>,
    pub sealed: bool,
    /// Whether a supertype the source writes resolves to no class, so it is missing above.
    pub unresolved_supertype: bool,
}

impl JvmClass {
    pub(super) fn is_abstract(&self) -> bool {
        self.access & ABSTRACT != 0 || matches!(self.kind, Kind::Interface | Kind::Annotation)
    }

    pub(super) fn is_final(&self) -> bool {
        self.access & FINAL != 0
    }

    /// The direct supertypes: the superclass, then the interfaces.
    /// Whether the class can have instances of its own: not abstract, not an interface.
    pub(super) fn is_concrete(&self) -> bool {
        !matches!(self.kind, Kind::Interface | Kind::Annotation) && self.access & ABSTRACT == 0
    }

    pub(super) fn supertypes(&self) -> Vec<&JType> {
        self.superclass.iter().chain(self.interfaces.iter()).collect()
    }

    /// The package of the class: its binary name up to the last dot.
    pub(super) fn package(&self) -> &str {
        self.name.rsplit_once('.').map_or("", |(package, _)| package)
    }
}
