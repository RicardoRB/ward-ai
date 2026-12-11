//! The typed checks of operands: the operands of `+`, template placeholders, and `any` values used
//! where their type is lost.

use super::{
    ARGUMENTS, EXPRESSION, SEQUENCE, TEMPLATE, TypedFind, ValueKind, children, is_any,
    is_primitive, is_untyped, type_of, value_kind,
};
use crate::domain::checks::lint::text::{
    TYPED_DECLARATION_PARTS, children_of, has_token, is_token, last, nodes_of, text_of,
};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The `allow-*` options of restrict-plus-operands: which operand kinds a `+` may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperandPolicy {
    /// Whether an `any` operand is allowed.
    pub allow_any: bool,
    /// Whether a boolean operand is allowed.
    pub allow_boolean: bool,
    /// Whether a `null` or `undefined` operand is allowed.
    pub allow_nullish: bool,
    /// Whether a number and a string may be added.
    pub allow_number_and_string: bool,
    /// Whether a regular expression operand is allowed.
    pub allow_regexp: bool,
    /// Whether the compound assignment `+=` is left unchecked.
    pub skip_compound: bool,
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
                && !self.policy.skip_compound)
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
                && !self.policy.allow_number_and_string)
    }

    const fn disallowed(&self, kind: ValueKind) -> bool {
        match kind {
            ValueKind::Any => !self.policy.allow_any,
            ValueKind::Boolean => !self.policy.allow_boolean,
            ValueKind::Nullish => !self.policy.allow_nullish,
            ValueKind::Regexp => !self.policy.allow_regexp,
            _ => false,
        }
    }
}

impl RestrictOperandsCheck {
    /// The kind of an operand; a nullable union counts as its other members, and nullish still
    /// follows the policy.
    fn operand_kind(&self, types: &UnitTypeFacts, node: &SyntaxNode) -> ValueKind {
        type_of(types, node).map_or(ValueKind::Other, |ty| {
            without_nullish(ty).map_or_else(
                || value_kind(ty),
                |kind| if self.policy.allow_nullish { kind } else { ValueKind::Nullish },
            )
        })
    }
}

/// The kind of the members of a union that are neither `null` nor `undefined`, when the type is
/// such a union with one kind left. A type that is no nullable union has none.
fn without_nullish(ty: &TypeRef) -> Option<ValueKind> {
    let parts = union_parts(&ty.name);
    let kept: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| *part != "null" && *part != "undefined")
        .collect();
    if ty.array_depth > 0 || parts.len() < 2 || kept.len() == parts.len() {
        return None;
    }
    let mut kinds: Vec<ValueKind> = Vec::new();
    for part in kept {
        let mut bare = TypeRef {
            name: part.to_owned(),
            arguments: Vec::new(),
            array_depth: 0,
            primitive: false,
        };
        bare.primitive = is_primitive(&bare);
        let kind = value_kind(&bare);
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    match kinds.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

/// The members of a printed union, split at its top-level bars.
fn union_parts(name: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth: i32 = 0;
    let mut start = 0;
    for (at, c) in name.char_indices() {
        match c {
            '<' | '(' | '{' | '[' => depth += 1,
            '>' | ')' | '}' | ']' => depth -= 1,
            '|' if depth == 0 => {
                parts.push(name[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(name[start..].trim());
    parts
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
    /// Whether an `any` placeholder is allowed.
    pub allow_any: bool,
    /// Whether an array placeholder is allowed.
    pub allow_array: bool,
    /// Whether a boolean placeholder is allowed.
    pub allow_boolean: bool,
    /// Whether a `null` or `undefined` placeholder is allowed.
    pub allow_nullish: bool,
    /// Whether a number or bigint placeholder is allowed.
    pub allow_number: bool,
    /// Whether a regular expression placeholder is allowed.
    pub allow_regexp: bool,
    /// Whether a `never` placeholder is allowed.
    pub allow_never: bool,
    /// The names of object types that are allowed, such as `Error`.
    pub allowed_types: BTreeSet<String>,
}

impl TemplatePolicy {
    /// Whether a placeholder of this kind is allowed by the kind options.
    const fn allows(&self, kind: ValueKind) -> bool {
        match kind {
            ValueKind::Any => self.allow_any,
            ValueKind::Array => self.allow_array,
            ValueKind::Boolean => self.allow_boolean,
            ValueKind::Nullish => self.allow_nullish,
            ValueKind::Number | ValueKind::Bigint => self.allow_number,
            ValueKind::Regexp => self.allow_regexp,
            ValueKind::Never => self.allow_never,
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

impl TypedFind for RestrictTemplateCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, TEMPLATE)
            .into_iter()
            .filter_map(|atom| match atom.children.as_slice() {
                [open, value, _] if is_token(Some(open), "${") => Some(value),
                _ => None,
            })
            .filter(|value| {
                type_of(types, value).is_some_and(|ty| {
                    !self.policy.allowed_types.contains(&ty.name)
                        && !self.policy.allows(value_kind(ty))
                })
            })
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

fn is_any_value(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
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

/// Whether a parameter takes an `any` value safely: it is `any` or `unknown`, or a rest parameter
/// of `any` or `unknown` elements.
fn accepts_any(parameter: &TypeRef) -> bool {
    is_untyped(parameter) || parameter.array_depth == 1 && matches!(parameter.name.as_str(), "any" | "unknown")
}

/// Whether a callee is `any`, or a member read from an `any` value, which reads as `any` too.
fn callee_is_any(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    is_any_value(types, node)
        || matches!(node.children.as_slice(), [object, dot, _] if is_token(Some(dot), ".") && callee_is_any(types, object))
}

/// The `any` arguments of the calls whose callee has a typed parameter for them: a callee that is
/// itself `any` has none to violate, and a parameter typed `any` or `unknown` accepts it safely.
/// An argument is `low` when the callee's signature is not known, as its parameter may take `any`.
fn arguments<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<(&'a SyntaxNode, Certainty)> {
    let mut found = Vec::new();
    for call in nodes_of(root, EXPRESSION) {
        let [.., callee, list] = call.children.as_slice() else { continue };
        if list.kind != ARGUMENTS || callee_is_any(types, callee) {
            continue;
        }
        let values = children(list, "argumentList").flat_map(|list| children(list, "argument")).filter_map(|argument| children(argument, EXPRESSION).next());
        let loose: Vec<(usize, &SyntaxNode)> = values.enumerate().filter(|(_, value)| is_any_value(types, value)).collect();
        if loose.is_empty() {
            continue;
        }
        let Some(target) = types.call_target(&call.span) else {
            found.extend(loose.into_iter().map(|(_, value)| (value, Certainty::Low)));
            continue;
        };
        for (index, value) in loose {
            let parameter = target.parameters.get(index).or_else(|| target.is_varargs.then(|| target.parameters.last()).flatten());
            if !parameter.is_some_and(accepts_any) {
                found.push((value, Certainty::High));
            }
        }
    }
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

fn sure(nodes: Vec<&SyntaxNode>) -> Vec<(&SyntaxNode, Certainty)> {
    nodes.into_iter().map(|node| (node, Certainty::High)).collect()
}

impl TypedFind for UnsafeAnyCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let found: Vec<(&SyntaxNode, Certainty)> = match self.site {
            UnsafeSite::Return => sure(returns(types, root)),
            UnsafeSite::Argument => arguments(types, root),
            UnsafeSite::Assignment => sure(declarations(types, root)),
            UnsafeSite::Call | UnsafeSite::Member => sure(self.expressions(types, root)),
        };
        found
            .into_iter()
            .map(|(node, certainty)| RuleMatch::at(node.span, self.message.clone()).with_certainty(certainty))
            .collect()
    }
}
