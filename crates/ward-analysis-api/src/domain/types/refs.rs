//! A reference to a type and the shape of a declared one.

use crate::domain::error::InvalidArgument;

/// A type by name, with its type arguments and array depth.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeRef {
    /// The qualified name, never blank.
    pub name: String,
    /// The type arguments.
    pub arguments: Vec<TypeRef>,
    /// How many array dimensions the type has.
    pub array_depth: usize,
    /// Whether the type is a primitive.
    pub primitive: bool,
}

impl TypeRef {
    /// A type that has no arguments, is no array and is not a primitive.
    ///
    /// # Errors
    /// Fails when the name is blank.
    pub fn of(name: impl Into<String>) -> Result<Self, InvalidArgument> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(InvalidArgument::new("invalid type reference"));
        }
        Ok(Self {
            name,
            arguments: Vec::new(),
            array_depth: 0,
            primitive: false,
        })
    }

    /// The name followed by `[]` for each array dimension.
    #[must_use]
    pub fn display(&self) -> String {
        format!("{}{}", self.name, "[]".repeat(self.array_depth))
    }
}

/// What kind of declaration a type is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeKind {
    /// A class.
    Class,
    /// An interface.
    Interface,
    /// An enum.
    Enum,
    /// A record.
    Record,
    /// An annotation.
    Annotation,
    /// A struct.
    Struct,
    /// A delegate.
    Delegate,
}

/// The modifiers and supertypes of a declared type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeShape {
    /// The kind of declaration.
    pub kind: TypeKind,
    /// Whether the type is abstract.
    pub is_abstract: bool,
    /// Whether the type is final.
    pub is_final: bool,
    /// Whether the type is sealed.
    pub is_sealed: bool,
    /// The direct supertypes.
    pub supertypes: Vec<TypeRef>,
}
