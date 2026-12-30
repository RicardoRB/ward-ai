//! The lint checks that read the type facts of TypeScript expressions. A fact the resolver cannot
//! answer is unknown, so a check reports nothing that depends on it.

mod assertions;
mod booleans;
mod conditions;
mod declared;
mod declared_result;
mod disposables;
mod enum_assignment;
mod operands;
mod promises;
mod redundant_assertion;
mod returns;
mod switches;
mod unsafe_arguments;
mod values;
mod void_promises;
mod voids;

pub use assertions::{NonNullableAssertionStyleCheck, UnsafeTypeAssertionCheck};
pub use booleans::BooleanLiteralCompareCheck;
pub use conditions::{StrictBooleanCheck, UnnecessaryConditionCheck};
pub use disposables::UseDisposablesCheck;
pub use enum_assignment::EnumAssignmentCheck;
pub use redundant_assertion::UnnecessaryAssertionCheck;
pub use returns::ReturnAwaitCheck;
pub use switches::SwitchExhaustivenessCheck;
pub use voids::{ConfusingVoidCheck, StrictVoidReturnCheck};
pub use operands::{
    OperandPolicy, RestrictOperandsCheck, RestrictTemplateCheck, TemplatePolicy, UnsafeAnyCheck,
    UnsafeSite,
};
pub use promises::{AwaitThenableCheck, FloatingPromiseCheck, MisusedPromiseCheck};
pub use values::{
    BaseToStringCheck, EnumComparisonCheck, NoArrayDeleteCheck, NoForInArrayCheck,
    OnlyThrowErrorCheck, UnaryMinusCheck, UnboundMethodCheck,
};

use crate::domain::checks::TYPED_NODES;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The expression nodes whose types the checks read.
const EXPRESSION: &str = "singleExpression";
const SEQUENCE: &str = "expressionSequence";
const TEMPLATE: &str = "templateStringAtom";
const ARGUMENTS: &str = "arguments";

/// What one typed check finds, given the type facts of a unit.
pub trait TypedFind: Send + Sync {
    /// The fact kinds the check reads; the type of each expression by default.
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type]
    }

    /// The nodes besides the expressions whose facts the check reads.
    fn declaring_nodes(&self) -> &'static [&'static str] {
        &[]
    }

    /// The places in `root` where the check fails, given the type facts.
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch>;

    /// Like [`Self::find`], with the scopes and graphs of the unit, for a check that also reads
    /// what the file writes; a check that does not ignores them.
    fn find_viewed(&self, root: &SyntaxNode, types: &UnitTypeFacts, _views: &UnitViews) -> Vec<RuleMatch> {
        self.find(root, types)
    }
}

/// A rule check around a [`TypedFind`]: it reports nothing without type facts.
#[derive(Debug, Clone)]
pub struct Typed<F> {
    find: F,
}

impl<F: TypedFind> Typed<F> {
    /// The check of `find`.
    #[must_use]
    pub const fn new(find: F) -> Self {
        Self { find }
    }
}

impl<F: TypedFind> RuleCheck for Typed<F> {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        let mut nodes = TYPED_NODES.to_vec();
        nodes.extend(self.find.declaring_nodes());
        FactNeed::of(&nodes, &self.find.kinds())
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        self.find.find(root, types)
    }

    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.find.find_viewed(root, types, views)
    }
}

/// The type of an expression node, if known.
fn type_of<'t>(types: &'t UnitTypeFacts, node: &SyntaxNode) -> Option<&'t TypeRef> {
    types.type_of(&node.span)
}

/// Whether a type is `any`, with no array.
fn is_any(ty: &TypeRef) -> bool {
    ty.name == "any" && ty.array_depth == 0
}

/// Whether a type is `any` or `unknown`.
fn is_untyped(ty: &TypeRef) -> bool {
    (ty.name == "any" || ty.name == "unknown") && ty.array_depth == 0
}

/// Whether a type is an array or a tuple of any element type.
fn is_array(ty: &TypeRef) -> bool {
    ty.array_depth > 0 || is_named(ty, "Array") || is_named(ty, "ReadonlyArray")
}

const VALUE_PRIMITIVES: [&str; 8] = [
    "string",
    "number",
    "boolean",
    "bigint",
    "null",
    "undefined",
    "void",
    "never",
];

/// Whether a type is a primitive value, such as a string, a number or a literal.
fn is_primitive(ty: &TypeRef) -> bool {
    ty.array_depth == 0
        && (ty.primitive || VALUE_PRIMITIVES.contains(&ty.name.as_str()) || is_literal(&ty.name))
}

/// Whether a value of this type may be a promise: an unknown value or a non-primitive.
fn is_maybe_awaitable(ty: &TypeRef) -> bool {
    is_untyped(ty) || !is_primitive(ty)
}

/// Whether a type is the named generic, such as `Promise<void>`, with no array.
fn is_named(ty: &TypeRef, name: &str) -> bool {
    ty.array_depth == 0
        && (ty.name == name
            || ty
            .name
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('<')))
}

/// Whether a type is a promise, possibly with its type argument.
fn is_promise(ty: &TypeRef) -> bool {
    is_named(ty, "Promise")
}

fn is_literal(name: &str) -> bool {
    name.starts_with('"')
        || name.starts_with('\'')
        || is_number_text(name)
        || name == "true"
        || name == "false"
}

/// The characters Java's `.` does not match.
const LINE_TERMINATORS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];

/// Whether `name` reads as a number: an optional `-`, then a digit or a `.` and a digit (`.5`), then
/// anything but a line terminator.
pub(super) fn is_number_text(name: &str) -> bool {
    let digits = name.strip_prefix('-').unwrap_or(name);
    crate::domain::types::starts_number(digits) && !digits.contains(LINE_TERMINATORS)
}

/// The kinds of value that the restrict-* rules tell apart, from a known type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueKind {
    /// The `any` type.
    Any,
    /// The `unknown` type, or a type the rules do not classify.
    Other,
    /// `boolean`, or a boolean literal.
    Boolean,
    /// `null`, `undefined` or `void`.
    Nullish,
    /// `number`, or a number literal.
    Number,
    /// `bigint`.
    Bigint,
    /// `string`, or a string literal.
    String,
    /// `never`.
    Never,
    /// `RegExp`.
    Regexp,
    /// An array or tuple.
    Array,
    /// An object, a class instance or a function.
    Object,
}

/// The kind of a type that the facts answered.
fn value_kind(ty: &TypeRef) -> ValueKind {
    let name = ty.name.as_str();
    if ty.array_depth == 0 && name == "any" {
        return ValueKind::Any;
    }
    if ty.array_depth > 0 || is_array_name(name) {
        return ValueKind::Array;
    }
    named_kind(name).unwrap_or_else(|| kind_by_pattern(ty))
}

fn named_kind(name: &str) -> Option<ValueKind> {
    Some(match name {
        "boolean" | "true" | "false" => ValueKind::Boolean,
        "null" | "undefined" | "void" => ValueKind::Nullish,
        "never" => ValueKind::Never,
        "RegExp" => ValueKind::Regexp,
        "number" => ValueKind::Number,
        "bigint" => ValueKind::Bigint,
        "string" => ValueKind::String,
        _ => return None,
    })
}

/// Classifies a literal type by its text, or an object type by its primitiveness.
fn kind_by_pattern(ty: &TypeRef) -> ValueKind {
    let name = ty.name.as_str();
    if is_number_text(name) {
        ValueKind::Number
    } else if name.starts_with('"') || name.starts_with('\'') {
        ValueKind::String
    } else if name != "unknown" && !is_primitive(ty) {
        ValueKind::Object
    } else {
        ValueKind::Other
    }
}

fn is_array_name(name: &str) -> bool {
    name == "Array"
        || name == "ReadonlyArray"
        || name.starts_with("Array<")
        || name.starts_with("ReadonlyArray<")
}

/// The first argument expression of an argument list, if any. TypeScript wraps the arguments in
/// an `argumentList`; JavaScript lists each `argument` directly.
fn first_argument(arguments: &SyntaxNode) -> Option<&SyntaxNode> {
    let direct = children(arguments, "argument");
    let wrapped = children(arguments, "argumentList").flat_map(|list| children(list, "argument"));
    direct
        .chain(wrapped)
        .find_map(|argument| children(argument, EXPRESSION).next())
}

/// The direct children of `node` of `kind`.
fn children<'a>(node: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    node.children.iter().filter(move |child| child.kind == kind)
}

/// Visits every node of `root` with its parent, in source order.
fn walk<'a>(
    node: &'a SyntaxNode,
    parent: Option<&'a SyntaxNode>,
    visit: &mut impl FnMut(&'a SyntaxNode, Option<&'a SyntaxNode>),
) {
    visit(node, parent);
    for child in &node.children {
        walk(child, Some(node), visit);
    }
}

/// A printed type without its spaces and with double-quoted literals, to compare it with a type
/// written in the source.
fn compact(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == '\'' { '"' } else { c })
        .collect()
}

/// The parts of a union, compacted; a type that is no union is its own only part.
fn compact_parts(text: &str) -> Vec<String> {
    promises::union_parts(&compact(text)).into_iter().map(str::to_owned).collect()
}

/// Whether a part of a union is `null`, `undefined` or `void`.
fn is_nullish_part(part: &str) -> bool {
    matches!(part, "null" | "undefined" | "void")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> TypeRef {
        TypeRef::of(name).expect("a type")
    }

    fn array(name: &str) -> TypeRef {
        TypeRef {
            array_depth: 1,
            ..named(name)
        }
    }

    #[test]
    fn a_type_has_the_kind_the_restrict_rules_read() {
        assert_eq!(value_kind(&named("any")), ValueKind::Any);
        assert_eq!(value_kind(&array("any")), ValueKind::Array);
        assert_eq!(value_kind(&named("Array<string>")), ValueKind::Array);
        assert_eq!(value_kind(&named("true")), ValueKind::Boolean);
        assert_eq!(value_kind(&named("-1")), ValueKind::Number);
        assert_eq!(value_kind(&named("'a'")), ValueKind::String);
        assert_eq!(value_kind(&named("unknown")), ValueKind::Other);
        assert_eq!(value_kind(&named("Foo")), ValueKind::Object);
        assert_eq!(value_kind(&named("void")), ValueKind::Nullish);
    }

    #[test]
    fn a_promise_and_a_primitive_are_told_apart() {
        assert!(is_promise(&named("Promise<void>")));
        assert!(!is_promise(&named("PromiseLike<void>")));
        assert!(!is_promise(&array("Promise")));
        assert!(is_primitive(&named("\"a\"")));
        assert!(!is_primitive(&named("Foo")));
        assert!(is_maybe_awaitable(&named("unknown")));
        assert!(is_array(&named("ReadonlyArray<number>")));
        assert!(is_any(&named("any")) && is_untyped(&named("unknown")));
    }
}
