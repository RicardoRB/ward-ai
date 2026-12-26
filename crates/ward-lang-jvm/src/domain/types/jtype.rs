//! A Java type as a class file or a source declaration writes it, and the operations on it that
//! need no class lookup. Class names are binary names: dots for packages, `$` for nested classes.
use std::collections::HashMap;

pub(super) const OBJECT: &str = "java.lang.Object";
pub(super) const STRING: &str = "java.lang.String";
/// The name of the type of `null`.
pub(super) const NULL: &str = "<null>";
const NUMERIC: [&str; 6] = ["byte", "short", "int", "long", "float", "double"];
pub(crate) const BOXES: [(&str, &str); 8] = [
    ("boolean", "java.lang.Boolean"),
    ("byte", "java.lang.Byte"),
    ("short", "java.lang.Short"),
    ("char", "java.lang.Character"),
    ("int", "java.lang.Integer"),
    ("long", "java.lang.Long"),
    ("float", "java.lang.Float"),
    ("double", "java.lang.Double"),
];

/// Type variables bound to the types they stand for.
pub(super) type Bindings = HashMap<String, JType>;

/// A written type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum JType {
    Primitive(String),
    Class { name: String, args: Vec<JType> },
    Array(Box<JType>),
    Var(String),
    Wildcard { bound: Option<Box<JType>>, upper: bool },
}

/// Building and testing types.
impl JType {
    pub(super) fn class(name: &str) -> Self {
        Self::Class { name: name.to_owned(), args: Vec::new() }
    }

    pub(super) fn primitive(name: &str) -> Self {
        Self::Primitive(name.to_owned())
    }

    pub(super) fn object() -> Self {
        Self::class(OBJECT)
    }

    pub(super) fn array_of(component: Self, dimensions: usize) -> Self {
        (0..dimensions).fold(component, |inner, _| Self::Array(Box::new(inner)))
    }

    pub(super) fn is_primitive(&self) -> bool {
        matches!(self, Self::Primitive(name) if name != "void")
    }

    pub(super) fn is_null(&self) -> bool {
        matches!(self, Self::Class { name, .. } if name == NULL)
    }

    pub(super) fn is_named(&self, wanted: &str) -> bool {
        matches!(self, Self::Class { name, .. } if name == wanted)
    }

    pub(super) fn is_primitive_named(&self, wanted: &str) -> bool {
        matches!(self, Self::Primitive(name) if name == wanted)
    }
}

/// Converting types.
impl JType {
    /// The wrapper class of a primitive, or the type itself.
    pub(super) fn boxed(&self) -> Self {
        match self {
            Self::Primitive(name) => BOXES
                .iter()
                .find(|(primitive, _)| primitive == name)
                .map_or_else(|| self.clone(), |(_, boxed)| Self::class(boxed)),
            other => other.clone(),
        }
    }

    /// The primitive a wrapper class stands for, or the type itself.
    pub(super) fn unboxed(&self) -> Self {
        match self {
            Self::Class { name, .. } => BOXES
                .iter()
                .find(|(_, boxed)| boxed == name)
                .map_or_else(|| self.clone(), |(primitive, _)| Self::primitive(primitive)),
            other => other.clone(),
        }
    }

    /// The class name of this type's erasure, `Object` when it is no class.
    pub(super) fn erased_name(&self) -> &str {
        match self {
            Self::Class { name, .. } => name,
            _ => OBJECT,
        }
    }

    /// The same type with the variables of `bindings` replaced.
    pub(super) fn substitute(&self, bindings: &Bindings) -> Self {
        if bindings.is_empty() {
            return self.clone();
        }
        match self {
            Self::Var(name) => bindings.get(name).cloned().unwrap_or_else(|| self.clone()),
            Self::Class { name, args } => Self::Class {
                name: name.clone(),
                args: args.iter().map(|arg| arg.substitute(bindings)).collect(),
            },
            Self::Array(component) => Self::Array(Box::new(component.substitute(bindings))),
            Self::Wildcard { bound: Some(bound), upper } => Self::Wildcard {
                bound: Some(Box::new(bound.substitute(bindings))),
                upper: *upper,
            },
            other => other.clone(),
        }
    }
}

/// Whether primitive `from` widens to or equals primitive `to`.
pub(super) fn widens(from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    let index = |name: &str| NUMERIC.iter().position(|each| *each == name);
    if from == "char" {
        return index(to) >= index("int");
    }
    matches!((index(from), index(to)), (Some(source), Some(target)) if source < target)
}

/// The binary numeric promotion of two types, none when one is not numeric.
pub(super) fn promote(left: &JType, right: &JType) -> Option<JType> {
    let (JType::Primitive(a), JType::Primitive(b)) = (left.unboxed(), right.unboxed()) else {
        return None;
    };
    if a == "boolean" || b == "boolean" {
        return None;
    }
    let wide = ["double", "float", "long"].into_iter().find(|w| a == *w || b == *w);
    Some(JType::primitive(wide.unwrap_or("int")))
}
