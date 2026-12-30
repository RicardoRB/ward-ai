//! What the collections of a written Swift type give, for `swift-redundant-nil-coalescing`: an
//! element by subscript, or what a member that picks one returns.
use super::nil_declarations::Optionality;
use super::nil_types::TypeNames;
use ward_analysis_api::domain::ir::SyntaxNode;

/// A member of an array or a set that gives one of its elements, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Member {
    First,
    Last,
    FirstWhere,
    LastWhere,
    Min,
    Max,
    RandomElement,
    PopLast,
}

impl Member {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::First | Self::FirstWhere => "first",
            Self::Last | Self::LastWhere => "last",
            Self::Min => "min",
            Self::Max => "max",
            Self::RandomElement => "randomElement",
            Self::PopLast => "popLast",
        }
    }

    /// A set has no order to take the last element of.
    fn of_a_set(self) -> bool {
        !matches!(self, Self::Last | Self::LastWhere | Self::PopLast)
    }
}

/// The collection types the rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Collection {
    Array,
    Set,
    Dictionary,
}

/// What a subscript of a value of `type_` is: an element of `[V]` is optional when `V` is; a
/// lookup in `[K: V]` adds one level to that.
pub(super) fn element(types: &TypeNames, type_: &SyntaxNode) -> Optionality {
    match collection(types, type_) {
        Some((Collection::Array, value)) => types.of_value(value, 0),
        Some((Collection::Dictionary, value)) => types.of_value(value, 1),
        _ => Optionality::Unknown,
    }
}

/// What `member` of a value of `type_` is: one optional more than an element.
pub(super) fn member(types: &TypeNames, type_: &SyntaxNode, member: Member) -> Optionality {
    match collection(types, type_) {
        Some((Collection::Array, value)) => types.of_value(value, 1),
        Some((Collection::Set, value)) if member.of_a_set() => types.of_value(value, 1),
        _ => Optionality::Unknown,
    }
}

/// The collection a type that is not optional names, with the type of its values.
fn collection<'t>(types: &TypeNames, type_: &'t SyntaxNode) -> Option<(Collection, &'t SyntaxNode)> {
    let (marks, core) = types.peel(type_);
    if marks != 0 {
        return None;
    }
    let sugar = core.children.iter().find(|c| matches!(c.kind.as_str(), "array_type" | "dictionary_type"));
    if let Some(sugar) = sugar {
        let kind = if sugar.kind == "array_type" { Collection::Array } else { Collection::Dictionary };
        return sugar.children.iter().rfind(|c| c.kind == "type_").map(|value| (kind, value));
    }
    let (name, arguments) = types.standard_generic(core)?;
    match (name, arguments.as_slice()) {
        ("Array", [value]) => Some((Collection::Array, value)),
        ("Set", [value]) => Some((Collection::Set, value)),
        ("Dictionary", [_, value]) => Some((Collection::Dictionary, value)),
        _ => None,
    }
}
