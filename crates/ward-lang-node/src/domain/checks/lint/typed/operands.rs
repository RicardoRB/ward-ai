//! The typed checks of operands: the operands of `+`, template placeholders, and `any` values used
//! where their type is lost.

use super::{
    ARGUMENTS, EXPRESSION, SEQUENCE, TEMPLATE, TypedFind, ValueKind, children, is_any,
    is_primitive, type_of, unsafe_arguments, value_kind,
};
use crate::domain::checks::type_text::split_outer;
use crate::domain::flags::Flags;
use crate::domain::checks::lint::text::{
    TYPED_DECLARATION_PARTS, children_of, has_token, is_token, last, nodes_of, text_of,
};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{ScopeView, UnitViews};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The `allow-*` options of restrict-plus-operands: which operand kinds a `+` may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperandPolicy(Flags);

impl OperandPolicy {
    /// An `any` operand is allowed.
    pub const ALLOW_ANY: u16 = 1;
    /// A boolean operand is allowed.
    pub const ALLOW_BOOLEAN: u16 = 2;
    /// A `null` or `undefined` operand is allowed.
    pub const ALLOW_NULLISH: u16 = 4;
    /// A number and a string may be added.
    pub const ALLOW_NUMBER_AND_STRING: u16 = 8;
    /// A regular expression operand is allowed.
    pub const ALLOW_REGEXP: u16 = 16;
    /// The compound assignment `+=` is left unchecked.
    pub const SKIP_COMPOUND: u16 = 32;

    /// The policy with the options that are on.
    #[must_use]
    pub const fn new(flags: Flags) -> Self {
        Self(flags)
    }

    const fn has(self, flag: u16) -> bool {
        self.0.has(flag)
    }
}

/// Reports a `+` whose operands the policy does not allow. An object or array operand is never
/// allowed; the other kinds follow the policy, and an unknown operand is never reported.
#[derive(Debug, Clone)]
pub struct RestrictOperandsCheck {
    policy: OperandPolicy,
    message: String,
}

impl RestrictOperandsCheck {
    /// The check with the rule's options and message.
    #[must_use]
    pub const fn new(policy: OperandPolicy, message: String) -> Self {
        Self { policy, message }
    }

    /// Whether the operator is a plus, or `+=` unless the policy skips it.
    fn is_plus(&self, operator: &SyntaxNode) -> bool {
        is_token(Some(operator), "+")
            || (operator.kind == "assignmentOperator"
                && has_token(operator, "+=")
                && !self.policy.has(OperandPolicy::SKIP_COMPOUND))
    }

    fn mixes_badly(&self, left: ValueKind, right: ValueKind) -> bool {
        if is_object_kind(left) || is_object_kind(right) {
            return true;
        }
        if is_mix(left, right, ValueKind::Number, ValueKind::Bigint) {
            return true;
        }
        self.disallowed(left)
            || self.disallowed(right)
            || (is_mix(left, right, ValueKind::Number, ValueKind::String)
                && !self.policy.has(OperandPolicy::ALLOW_NUMBER_AND_STRING))
    }

    const fn disallowed(&self, kind: ValueKind) -> bool {
        match kind {
            ValueKind::Any => !self.policy.has(OperandPolicy::ALLOW_ANY),
            ValueKind::Boolean => !self.policy.has(OperandPolicy::ALLOW_BOOLEAN),
            ValueKind::Nullish => !self.policy.has(OperandPolicy::ALLOW_NULLISH),
            ValueKind::Regexp => !self.policy.has(OperandPolicy::ALLOW_REGEXP),
            _ => false,
        }
    }
}

impl RestrictOperandsCheck {
    /// The kind of an operand. A union counts as the one kind its members share, a nullable union
    /// as its other members with nullish still following the policy, and a union of several kinds
    /// as an object, which no `+` accepts.
    fn operand_kind(&self, types: &UnitTypeFacts, node: &SyntaxNode) -> ValueKind {
        let Some(ty) = type_of(types, node) else {
            return ValueKind::Other;
        };
        let kinds: Vec<ValueKind> = member_kinds(ty).into_iter().map(|(_, kind)| kind).collect();
        let nullable = kinds.len() > 1 && kinds.contains(&ValueKind::Nullish);
        let mut rest: Vec<ValueKind> = Vec::new();
        for kind in kinds.into_iter().filter(|kind| *kind != ValueKind::Nullish || !nullable) {
            if !rest.contains(&kind) {
                rest.push(kind);
            }
        }
        match rest.as_slice() {
            [_] if nullable && !self.policy.has(OperandPolicy::ALLOW_NULLISH) => ValueKind::Nullish,
            [one] => *one,
            // a union of several kinds is neither a number nor a string: an invalid operand
            _ => ValueKind::Object,
        }
    }
}

/// The name and kind of each member of a type that is a union, or of the type alone.
fn member_kinds(ty: &TypeRef) -> Vec<(String, ValueKind)> {
    if ty.array_depth > 0 {
        return vec![(ty.name.clone(), ValueKind::Array)];
    }
    let parts = split_outer(&ty.name, '|');
    if parts.len() == 1 && !is_composite(parts[0]) {
        return vec![(ty.name.clone(), value_kind(ty))];
    }
    parts.into_iter().map(|part| (part.to_owned(), part_kind(part))).collect()
}

/// Whether a printed member is written with more than a name: `Readonly<T>`, an intersection, an
/// array suffix or a qualified name such as an enum member.
fn is_composite(part: &str) -> bool {
    part.starts_with("Readonly<")
        || split_outer(part, '&').len() > 1
        || part.ends_with("[]")
        || is_qualified(part)
}

/// Whether the name is `Owner.member`, as the type of an enum member is written.
fn is_qualified(part: &str) -> bool {
    part.contains('.')
        && part.chars().next().is_some_and(|first| first.is_alphabetic() || first == '_' || first == '$')
        && part.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
}

/// The kind of one member of a union. `Readonly<T>` is `T`, an intersection with a primitive is
/// that primitive, an enum member is not judged, and a member that is no primitive is an object.
fn part_kind(part: &str) -> ValueKind {
    if let Some(inner) = part.strip_prefix("Readonly<").and_then(|rest| rest.strip_suffix('>')) {
        return part_kind(inner.trim());
    }
    let intersected = split_outer(part, '&');
    if intersected.len() > 1 {
        return intersected
            .into_iter()
            .map(part_kind)
            .find(|kind| matches!(kind, ValueKind::String | ValueKind::Number | ValueKind::Bigint | ValueKind::Boolean))
            .unwrap_or(ValueKind::Object);
    }
    if part.ends_with("[]") {
        return ValueKind::Array;
    }
    if is_qualified(part) {
        return ValueKind::Other;
    }
    let mut bare = TypeRef {
        name: part.to_owned(),
        arguments: Vec::new(),
        array_depth: 0,
        primitive: false,
    };
    bare.primitive = is_primitive(&bare);
    value_kind(&bare)
}

const fn is_object_kind(kind: ValueKind) -> bool {
    matches!(kind, ValueKind::Object | ValueKind::Array)
}

/// Whether the operands are one of each kind, in either order.
fn is_mix(left: ValueKind, right: ValueKind, one: ValueKind, other: ValueKind) -> bool {
    (left == one && right == other) || (left == other && right == one)
}

impl TypedFind for RestrictOperandsCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| match node.children.as_slice() {
                [left, operator, right] => {
                    self.is_plus(operator)
                        && self.mixes_badly(self.operand_kind(types, left), self.operand_kind(types, right))
                }
                _ => false,
            })
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// The options of restrict-template-expressions: which value kinds a template placeholder may
/// take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplatePolicy {
    /// The kinds of placeholder that are allowed, as the bits of [`TemplatePolicy`].
    pub kinds: Flags,
    /// The names of object types that are allowed, such as `Error`.
    pub allowed_types: BTreeSet<String>,
}

impl TemplatePolicy {
    /// An `any` placeholder is allowed.
    pub const ALLOW_ANY: u16 = 1;
    /// An array placeholder is allowed.
    pub const ALLOW_ARRAY: u16 = 2;
    /// A boolean placeholder is allowed.
    pub const ALLOW_BOOLEAN: u16 = 4;
    /// A `null` or `undefined` placeholder is allowed.
    pub const ALLOW_NULLISH: u16 = 8;
    /// A number or bigint placeholder is allowed.
    pub const ALLOW_NUMBER: u16 = 16;
    /// A regular expression placeholder is allowed.
    pub const ALLOW_REGEXP: u16 = 32;
    /// A `never` placeholder is allowed.
    pub const ALLOW_NEVER: u16 = 64;

    /// Whether a placeholder of this kind is allowed by the kind options.
    const fn allows(&self, kind: ValueKind) -> bool {
        match kind {
            ValueKind::Any => self.kinds.has(Self::ALLOW_ANY),
            ValueKind::Array => self.kinds.has(Self::ALLOW_ARRAY),
            ValueKind::Boolean => self.kinds.has(Self::ALLOW_BOOLEAN),
            ValueKind::Nullish => self.kinds.has(Self::ALLOW_NULLISH),
            ValueKind::Number | ValueKind::Bigint => self.kinds.has(Self::ALLOW_NUMBER),
            ValueKind::Regexp => self.kinds.has(Self::ALLOW_REGEXP),
            ValueKind::Never => self.kinds.has(Self::ALLOW_NEVER),
            ValueKind::Object => false,
            ValueKind::Other | ValueKind::String => true,
        }
    }
}

/// Reports a template placeholder whose known type the policy does not allow in a string.
#[derive(Debug, Clone)]
pub struct RestrictTemplateCheck {
    policy: TemplatePolicy,
    message: String,
}

impl RestrictTemplateCheck {
    /// The check with the rule's options and message.
    #[must_use]
    pub const fn new(policy: TemplatePolicy, message: String) -> Self {
        Self { policy, message }
    }
}

impl RestrictTemplateCheck {
    /// Whether a member of the type is neither an allowed type nor an allowed kind of value.
    fn reports(&self, ty: &TypeRef) -> bool {
        member_kinds(ty).into_iter().any(|(name, kind)| {
            !self.policy.allowed_types.contains(&name) && !self.policy.allows(kind)
        })
    }
}

impl TypedFind for RestrictTemplateCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        // a tagged template hands its placeholders to the tag function, which formats them itself
        let tagged: BTreeSet<Span> = nodes_of(root, EXPRESSION)
            .into_iter()
            .flat_map(|node| node.children.iter().filter(|child| child.kind == "templateStringLiteral"))
            .flat_map(|literal| literal.children.iter().map(|atom| atom.span))
            .collect();
        nodes_of(root, TEMPLATE)
            .into_iter()
            .filter(|atom| !tagged.contains(&atom.span))
            .filter_map(|atom| match atom.children.as_slice() {
                [open, value, _] if is_token(Some(open), "${") => Some(value),
                _ => None,
            })
            .filter(|value| type_of(types, value).is_some_and(|ty| self.reports(ty)))
            .map(|value| RuleMatch::at(value.span, self.message.clone()))
            .collect()
    }
}

/// The places where an `any` value is unsafe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsafeSite {
    /// The callee of a call.
    Call,
    /// The object of a member access.
    Member,
    /// The value of a return statement.
    Return,
    /// An argument of a call.
    Argument,
    /// The initializer of a declaration with an explicit type.
    Assignment,
}

/// The `no-unsafe-*` checks that report an `any`-typed value used where its type is lost: a call,
/// a member access, a returned value, an argument or a declaration.
#[derive(Debug, Clone)]
pub struct UnsafeAnyCheck {
    site: UnsafeSite,
    message: String,
}

impl UnsafeAnyCheck {
    /// The check for one site with the message of the rule.
    #[must_use]
    pub const fn new(site: UnsafeSite, message: String) -> Self {
        Self { site, message }
    }

    /// The expressions whose subject the site reads, for a call or a member access.
    fn expressions<'a>(&self, types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| {
                self.subject_of(node)
                    .is_some_and(|subject| is_any_value(types, subject))
            })
            .collect()
    }

    /// The operand whose type the site reads, or none when this node is another form.
    fn subject_of<'a>(&self, node: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
        match (self.site, node.children.as_slice()) {
            (UnsafeSite::Call, [callee, arguments]) if arguments.kind == ARGUMENTS => Some(callee),
            (UnsafeSite::Member, [object, dot, _])
                if is_token(Some(dot), ".") && object.kind == EXPRESSION =>
            {
                Some(object)
            }
            _ => None,
        }
    }
}

pub(super) fn is_any_value(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    type_of(types, node).is_some_and(is_any)
}

/// Whether a function node declares `any` or `unknown` as its return type: its returns are then
/// intentional, whatever they return.
fn declares_untyped_return(node: &SyntaxNode) -> bool {
    let owner = children_of(node, "callSignature").into_iter().next().unwrap_or(node);
    children_of(owner, "typeAnnotation")
        .first()
        .is_some_and(|annotation| matches!(text_of(annotation).replace(':', "").trim(), "any" | "unknown"))
}

fn is_function_node(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "arrowFunctionDeclaration" | "anonymousFunction" | "generatorMethod")
        || !children_of(node, "callSignature").is_empty()
}

fn collect_returns<'a>(types: &UnitTypeFacts, node: &'a SyntaxNode, exempt: bool, found: &mut Vec<&'a SyntaxNode>) {
    let exempt = if is_function_node(node) { declares_untyped_return(node) } else { exempt };
    if node.kind == "returnStatement" && !exempt {
        found.extend(children(node, SEQUENCE).filter(|value| is_any_value(types, value)));
    }
    for child in &node.children {
        collect_returns(types, child, exempt, found);
    }
}

fn returns<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    collect_returns(types, root, false, &mut found);
    found
}

fn declarations<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    nodes_of(root, "variableDeclaration")
        .into_iter()
        .filter_map(|declaration| {
            let annotations = children_of(declaration, "typeAnnotation");
            let declared = annotations
                .first()
                .map(|annotation| text_of(annotation).replace(':', ""));
            let typed = annotations.len() == 1
                && declaration.children.len() == TYPED_DECLARATION_PARTS
                && declared.is_some_and(|ty| ty != "any" && ty != "unknown");
            last(declaration).filter(|init| typed && is_any_value(types, init))
        })
        .collect()
}

impl UnsafeAnyCheck {
    /// The places of the site's unsafe values; `scopes` says what the file itself writes, which
    /// the argument site also reads.
    fn found(&self, root: &SyntaxNode, types: &UnitTypeFacts, scopes: Option<&ScopeView>) -> Vec<RuleMatch> {
        let found = match self.site {
            UnsafeSite::Return => returns(types, root),
            UnsafeSite::Argument => unsafe_arguments::find(root, types, scopes),
            UnsafeSite::Assignment => declarations(types, root),
            UnsafeSite::Call | UnsafeSite::Member => self.expressions(types, root),
        };
        found.into_iter().map(|node| RuleMatch::at(node.span, self.message.clone())).collect()
    }
}

impl TypedFind for UnsafeAnyCheck {
    /// The argument site reads the signature of the callee, which only a call fact gives.
    fn kinds(&self) -> Vec<FactKind> {
        match self.site {
            UnsafeSite::Argument => vec![FactKind::Type, FactKind::Call],
            _ => vec![FactKind::Type],
        }
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.found(root, types, None)
    }

    fn find_viewed(&self, root: &SyntaxNode, types: &UnitTypeFacts, views: &UnitViews) -> Vec<RuleMatch> {
        self.found(root, types, views.scopes.as_ref())
    }
}
