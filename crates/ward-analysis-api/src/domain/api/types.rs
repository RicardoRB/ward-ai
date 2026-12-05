//! Types of the API surface: locations, visibility, type references and types.

use super::member::{ApiMember, ApiMemberKind};

/// Where a declaration starts: a path with `/` separators, 1-based line and column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiLocation {
    /// The path of the file.
    pub path: String,
    /// The 1-based line.
    pub line: usize,
    /// The 1-based column.
    pub column: usize,
}

/// How far a declaration can be seen, widest last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ApiVisibility {
    /// Only the declaring class.
    Private,
    /// The package.
    Package,
    /// Subclasses and the package.
    Protected,
    /// Everyone.
    Public,
}

impl ApiVisibility {
    /// Whether this is narrower than `other`.
    #[must_use]
    pub fn less_visible_than(self, other: Self) -> bool {
        self < other
    }

    /// The lowercase name used in signatures.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Package => "package",
            Self::Protected => "protected",
            Self::Public => "public",
        }
    }
}

/// A type as the API shows it: the written text, a key that ignores the names of type variables,
/// and the erasure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiTypeRef {
    /// The text of the type.
    pub text: String,
    /// The comparison key.
    pub key: String,
    /// The erased type.
    pub erasure: String,
    /// Whether the type admits null.
    pub nullable: bool,
}

impl ApiTypeRef {
    /// The key of a type the source does not write.
    pub const INFERRED: &'static str = "<inferred>";

    /// Whether the source leaves the type to inference.
    #[must_use]
    pub fn is_inferred(&self) -> bool {
        self.key == Self::INFERRED
    }

    /// A non-nullable reference whose text, key and erasure are `name`.
    #[must_use]
    pub fn of(name: &str) -> Self {
        Self {
            text: name.to_owned(),
            key: name.to_owned(),
            erasure: name.to_owned(),
            nullable: false,
        }
    }
}

/// A declared type parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiTypeParameter {
    /// The name.
    pub name: String,
    /// The bounds.
    pub bounds: Vec<ApiTypeRef>,
    /// The variance, empty when the language has none.
    pub variance: String,
}

/// The kind of a declared type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiTypeKind {
    /// A class.
    Class,
    /// An interface.
    Interface,
    /// An enum.
    Enum,
    /// A record.
    Record,
    /// An annotation type.
    Annotation,
    /// A singleton object.
    Object,
}

impl ApiTypeKind {
    /// The lowercase name used in signatures.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Interface => "interface",
            Self::Enum => "enum",
            Self::Record => "record",
            Self::Annotation => "annotation",
            Self::Object => "object",
        }
    }
}

/// A declared type with its members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiType {
    /// The qualified name.
    pub name: String,
    /// The kind.
    pub kind: ApiTypeKind,
    /// The visibility.
    pub visibility: ApiVisibility,
    /// Whether no class can extend it.
    pub is_final: bool,
    /// Whether only a closed set of types can extend it.
    pub is_sealed: bool,
    /// Whether it cannot be instantiated.
    pub is_abstract: bool,
    /// The type parameters.
    pub type_parameters: Vec<ApiTypeParameter>,
    /// The direct supertypes.
    pub supertypes: Vec<ApiTypeRef>,
    /// The members, whatever their visibility.
    pub members: Vec<ApiMember>,
    /// Where the declaration starts.
    pub location: ApiLocation,
}

impl ApiType {
    /// Whether code outside can extend or implement the type.
    #[must_use]
    pub fn extendable(&self) -> bool {
        if self.is_final || self.is_sealed {
            return false;
        }
        match self.kind {
            ApiTypeKind::Interface => true,
            ApiTypeKind::Class => self.members.iter().any(|member| {
                member.kind == ApiMemberKind::Constructor
                    && matches!(
                        member.visibility,
                        ApiVisibility::Public | ApiVisibility::Protected
                    )
            }),
            _ => false,
        }
    }

    /// Whether the type itself is public or protected.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        matches!(
            self.visibility,
            ApiVisibility::Public | ApiVisibility::Protected
        )
    }

    /// Whether outside code can use `member` of this type.
    #[must_use]
    pub fn exposes(&self, member: &ApiMember) -> bool {
        member.visibility == ApiVisibility::Public
            || member.visibility == ApiVisibility::Protected && self.extendable()
    }
}
