//! Reports each call whose resolved target meets every given criterion.
pub use super::call_exempt::Exempt;
use crate::domain::checks::equality::narrowed_operands::compared_as_strings;
use crate::domain::checks::collections::ordinal_position::positional;
use crate::domain::checks::finder_checks::{TypedFind, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, selects, spaced_text, text, visits};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const SEMICOLON: &str = "';'";
const METHOD_CALL: &str = "methodCall";
const EXPRESSION_LIST: &str = "expressionList";
const STATEMENT_PARTS: usize = 2;
const SWITCH_VALUE_PATH: [&str; 5] = [
    "blockStatement",
    "switchRuleOutcome",
    "switchLabeledRule",
    "switchExpression",
    "expression",
];

/// What a call must meet; an empty set or pattern places no limit.
pub struct Criteria {
    /// Qualified names of the type that declares the called method.
    pub declaring_types: BTreeSet<String>,
    /// Names of the called method, or `type#name` for a method of one type.
    pub names: BTreeSet<String>,
    /// Qualified names of the receiver's type.
    pub receiver_types: BTreeSet<String>,
    /// Whether the receiver must be an array.
    pub receiver_array: bool,
    /// A pattern found in the compact text of the call.
    pub text: Builtin,
    /// A pattern found in the text of the call with its tokens joined by one space.
    pub spaced_text: Builtin,
    /// Whether the call must be a statement, so its result is dropped.
    pub ignored: bool,
    /// Qualified names of the type of the first argument.
    pub argument_types: BTreeSet<String>,
    /// Qualified names of the type of at least one argument.
    pub any_argument_types: BTreeSet<String>,
    /// Whether at least one argument must be an array of primitives.
    pub argument_primitive_array: bool,
    /// Names of methods that are not reported when their receiver is a call of a method that
    /// another type declares: a value a library returns and the code converts at once.
    pub not_on_library_result: BTreeSet<String>,
    /// A shape of call that is left out although it meets the other criteria.
    pub exempt: Exempt,
}

/// Where a call must, and must not, sit; a selector is a node kind or `parent>child`.
#[derive(Debug, Clone, Default)]
pub struct CallContext {
    /// Selectors of which some ancestor must match, if not empty.
    pub inside: BTreeSet<String>,
    /// Selectors of which no ancestor may match.
    pub not_inside: BTreeSet<String>,
}

impl CallContext {
    fn admits(&self, ancestors: &[&SyntaxNode]) -> bool {
        let any = |set: &BTreeSet<String>, node: &SyntaxNode| {
            set.iter().any(|selector| selects(selector, node))
        };
        (self.inside.is_empty() || ancestors.iter().any(|a| any(&self.inside, a)))
            && !ancestors.iter().any(|a| any(&self.not_inside, a))
    }
}

/// What the check reads from the facts.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, "typeType"], &[FactKind::Call, FactKind::Type])
}

/// The finder of a call-match check.
pub fn finder(criteria: Criteria, context: CallContext) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| meets(&criteria, &context, visit, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn meets(c: &Criteria, ctx: &CallContext, visit: &Visit, types: &UnitTypeFacts) -> bool {
    let call = visit.node;
    types.call_target(&call.span).is_some_and(|target| {
        ctx.admits(&visit.ancestors)
            && declares(c, target)
            && receiver_meets(c, call, types)
            && argument_meets(c, call, types)
            && any_argument_meets(c, call, types)
            && !converts_library_result(c, call, target, types)
            && !positional(visit, target, types)
            && !compared_as_strings(visit, target, types)
            && !c.exempt.covers(visit, types)
            && c.text.is_match(&text(call))
            && c.spaced_text.is_match(&spaced_text(call))
            && (!c.ignored || (is_statement(call, visit) && !returns_void(target)))
    })
}

/// Whether the declared return type resolved to `void`.
fn returns_void(target: &CallTarget) -> bool {
    target
        .return_type
        .as_ref()
        .is_some_and(|ty| ty.primitive && ty.name == "void")
}

fn declares(c: &Criteria, target: &CallTarget) -> bool {
    let owner = target.declaring_type.as_ref().map(|t| t.name.as_str());
    owner.is_some_and(|owner| {
        (c.declaring_types.is_empty() || c.declaring_types.contains(owner))
            && (c.names.is_empty()
                || c.names.contains(&target.name)
                || c.names.contains(&format!("{owner}#{}", target.name)))
    })
}

fn receiver_meets(c: &Criteria, call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if c.receiver_types.is_empty() && !c.receiver_array {
        return true;
    }
    call.children
        .first()
        .filter(|part| part.kind == EXPRESSION)
        .and_then(|part| types.type_of(&part.span))
        .is_some_and(|receiver| {
            (!c.receiver_array || receiver.array_depth > 0)
                && (c.receiver_types.is_empty() || c.receiver_types.contains(&receiver.name))
        })
}

/// Whether a `null` passed for this variadic parameter can only be the whole array, as the elements
/// are primitive.
#[must_use]
pub fn takes_only_the_array(parameter: &TypeRef) -> bool {
    parameter.primitive && parameter.array_depth == 1
}

/// The argument expressions of a call, in order.
#[must_use]
pub fn call_arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    call.children
        .iter()
        .filter(|part| part.kind == METHOD_CALL)
        .flat_map(|method| descendants(method, EXPRESSION_LIST))
        .next()
        .map(|list| {
            list.children
                .iter()
                .filter(|node| node.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the call is one of the named methods on the result of a call that another type
/// declares, as in `certificate.getNotBefore().toInstant()`.
fn converts_library_result(
    c: &Criteria,
    call: &SyntaxNode,
    target: &CallTarget,
    types: &UnitTypeFacts,
) -> bool {
    c.not_on_library_result.contains(&target.name)
        && call
            .children
            .first()
            .filter(|part| part.kind == EXPRESSION)
            .and_then(|receiver| types.call_target(&receiver.span))
            .is_some_and(|source| source.declaring_type != target.declaring_type)
}

fn argument_meets(c: &Criteria, call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    c.argument_types.is_empty()
        || call_arguments(call)
            .first()
            .and_then(|argument| types.type_of(&argument.span))
            .is_some_and(|ty| c.argument_types.contains(&ty.name))
}

fn any_argument_meets(c: &Criteria, call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    // `asList` of several arrays makes a list of arrays on purpose.
    if c.argument_primitive_array && lists_several_arrays(call, types) {
        return false;
    }
    (c.any_argument_types.is_empty() && !c.argument_primitive_array)
        || call_arguments(call)
            .iter()
            .filter_map(|argument| types.type_of(&argument.span))
            .any(|ty| any_type_meets(c, ty))
}

/// Whether the call is `asList` of two or more arguments that are all arrays.
fn lists_several_arrays(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let list = call.children.iter().find(|part| part.kind == METHOD_CALL);
    let arguments = call_arguments(call);
    list.is_some_and(|method| method.children.iter().any(|c| c.kind == "identifier" && text(c) == "asList"))
        && arguments.len() > 1
        && arguments.iter().all(|argument| {
            types.type_of(&argument.span).is_some_and(|ty| ty.array_depth > 0)
        })
}

fn any_type_meets(c: &Criteria, ty: &TypeRef) -> bool {
    let array = ty.array_depth > 0;
    let type_ok =
        c.any_argument_types.is_empty() || (!array && c.any_argument_types.contains(&ty.name));
    let array_ok = !c.argument_primitive_array || (array && ty.primitive);
    type_ok && array_ok
}

/// Whether the call is a whole expression statement, as in `call();`.
fn is_statement(call: &SyntaxNode, visit: &Visit) -> bool {
    let Some(parent) = visit.parent() else {
        return false;
    };
    parent.kind == STATEMENT
        && parent.children.len() == STATEMENT_PARTS
        && parent.children[0].span == call.span
        && parent.children[1].kind == SEMICOLON
        && !yields(&visit.ancestors[..visit.ancestors.len() - 1])
}

/// Whether the statement gives the value of a switch expression, not of a switch statement.
pub(super) fn yields(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.len() >= SWITCH_VALUE_PATH.len()
        && SWITCH_VALUE_PATH
            .iter()
            .zip(ancestors.iter().rev())
            .all(|(kind, node)| node.kind == *kind)
}
