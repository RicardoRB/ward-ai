//! Reports array method callbacks that do not return a value, like ESLint
//! `array-callback-return`. A method name alone says nothing: only a receiver known to be an
//! array counts.

use crate::domain::checks::TYPED_NODES;
use super::array_receiver::Arrays;
use super::completion::{completes, has_try};
use super::support::{falls_off_end, first_leaf, graph_of, graphs_of, leaf_text, returns_in};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews, visits};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The children of a member access: the object, `.` and the name.
const MEMBER_ACCESS_PARTS: usize = 3;

/// The array methods whose callback must return a value (`forEach` must not).
static TARGET_METHODS: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(
        "every|filter|find(Last)?(Index)?|flatMap|forEach|map|reduce(Right)?|some|sort|toSorted",
    )
});

/// The ESLint options of the check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArrayCallbackOptions {
    /// A bare `return;` counts as a return.
    pub allow_implicit: bool,
    /// `forEach` callbacks are checked for returned values.
    pub check_for_each: bool,
    /// A `forEach` callback may return a `void` expression.
    pub allow_void: bool,
}

/// Reports the first-argument callback of an array method call whose end is reachable or that
/// returns without a value; for `forEach`, with `checkForEach`, it reports the returned values
/// instead. Without a graph, a callback with no return at all counts as falling off its end.
pub struct NodeArrayCallbackReturnCheck {
    options: ArrayCallbackOptions,
    message: String,
}

impl NodeArrayCallbackReturnCheck {
    /// The check with the ESLint options and the message of each finding.
    #[must_use]
    pub const fn new(options: ArrayCallbackOptions, message: String) -> Self {
        Self { options, message }
    }

    fn found(
        &self,
        root: &SyntaxNode,
        graphs: &[ControlFlowGraph],
        view: Option<&ScopeView>,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        let arrays = Arrays::new(root, view, types);
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == "singleExpression") {
            let Some(method) = target_method(visit.node) else { continue };
            if let Some(function) = first_argument_function(visit.node)
                && arrays.holds(&visit.node.children[0].children[0], &visit.ancestors)
            {
                self.check_callback(function, &method, graphs, &mut found);
            }
        }
        found
    }

    fn check_callback(
        &self,
        function: &SyntaxNode,
        method: &str,
        graphs: &[ControlFlowGraph],
        found: &mut Vec<RuleMatch>,
    ) {
        let for_each = method == "forEach";
        if for_each && !self.options.check_for_each {
            return;
        }
        if is_expression_body(function) {
            if for_each && !voided_arrow(function, self.options.allow_void) {
                found.push(RuleMatch::at(report_span(function), self.message.clone()));
            }
            return;
        }
        self.check_block_body(function, for_each, graphs, found);
    }

    fn check_block_body(
        &self,
        function: &SyntaxNode,
        for_each: bool,
        graphs: &[ControlFlowGraph],
        found: &mut Vec<RuleMatch>,
    ) {
        let mut returns = Vec::new();
        returns_in(&function.children, &mut returns);
        let end_reachable = reaches_end(function, graphs, returns.is_empty());
        if !for_each && end_reachable {
            found.push(RuleMatch::at(report_span(function), self.message.clone()));
        }
        for statement in returns {
            if self.reports_return(statement, for_each) {
                found.push(RuleMatch::at(statement.span, self.message.clone()));
            }
        }
    }

    fn reports_return(&self, statement: &SyntaxNode, for_each: bool) -> bool {
        let valued = statement
            .children
            .iter()
            .any(|child| child.kind == "expressionSequence");
        if for_each {
            return valued && !(self.options.allow_void && voided_return(statement));
        }
        !self.options.allow_implicit && !valued
    }
}

/// The name of the array method `call` calls through a member, when it is a target method.
fn target_method(call: &SyntaxNode) -> Option<String> {
    let children = &call.children;
    if children.len() != 2
        || children[1].kind != "arguments"
        || children[0].kind != "singleExpression"
    {
        return None;
    }
    let member = &children[0].children;
    if member.len() != MEMBER_ACCESS_PARTS || leaf_text(&member[1]) != "." {
        return None;
    }
    let name = leaf_text(&member[2]);
    TARGET_METHODS.is_whole_match(&name).then_some(name)
}

/// The function of the first argument of `call`, when it is one.
fn first_argument_function(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let items = call.children[1].children.iter().flat_map(|child| {
        if child.kind == "argumentList" {
            child.children.iter().collect::<Vec<_>>()
        } else {
            vec![child]
        }
    });
    let argument = items.into_iter().find(|item| item.kind == "argument")?;
    let expression = argument
        .children
        .iter()
        .find(|child| child.kind == "singleExpression")?;
    function_of(expression)
}

/// The arrow or function expression an argument is; an async callback is left out.
fn function_of(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &expression.children {
        if leaf_text(first_leaf(child)) == "async" {
            return None;
        }
        if child.kind == "arrowFunctionDeclaration" {
            return Some(child);
        }
        if child.kind == "anonymousFunction" {
            return child
                .children
                .iter()
                .find(|inner| inner.kind == "arrowFunctionDeclaration")
                .or(Some(child));
        }
    }
    None
}

/// Whether the end of a block-bodied callback can be reached. A body with a `try` is read from
/// its statements, since its graph joins the paths of the `try`, `catch` and `finally`.
fn reaches_end(function: &SyntaxNode, graphs: &[ControlFlowGraph], no_returns: bool) -> bool {
    match function_body(function) {
        Some(body) if has_try(body) => completes(body),
        _ => graph_of(graphs, function).map_or(no_returns, falls_off_end),
    }
}

fn function_body(function: &SyntaxNode) -> Option<&SyntaxNode> {
    function.children.iter().find_map(|child| {
        if child.kind == "functionBody" {
            return Some(child);
        }
        child
            .children
            .iter()
            .find(|inner| inner.kind == "functionBody")
    })
}

fn is_expression_body(function: &SyntaxNode) -> bool {
    arrow_token(function).is_some() && !has_block_body(function)
}

/// Where a callback is reported: its arrow, or the whole function.
fn report_span(function: &SyntaxNode) -> Span {
    arrow_token(function).map_or(function.span, |arrow| arrow.span)
}

fn arrow_token(function: &SyntaxNode) -> Option<&SyntaxNode> {
    function
        .children
        .iter()
        .find(|child| child.children.is_empty() && leaf_text(child) == "=>")
}

fn has_block_body(function: &SyntaxNode) -> bool {
    function.children.iter().any(|child| {
        child.kind == "functionBody"
            || child
                .children
                .iter()
                .any(|inner| inner.kind == "functionBody")
    })
}

fn voided_arrow(function: &SyntaxNode, allow_void: bool) -> bool {
    allow_void
        && function
            .children
            .iter()
            .filter(|child| {
                matches!(
                    child.kind.as_str(),
                    "singleExpression" | "arrowFunctionBody"
                )
            })
            .any(starts_with_void)
}

fn voided_return(statement: &SyntaxNode) -> bool {
    statement
        .children
        .iter()
        .filter(|child| child.kind == "expressionSequence")
        .any(starts_with_void)
}

fn starts_with_void(node: &SyntaxNode) -> bool {
    leaf_text(first_leaf(node)) == "void"
}

impl RuleCheck for NodeArrayCallbackReturnCheck {
    /// Without scopes and types, only a receiver that is itself an array counts.
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        self.found(root, &[], None, &UnitTypeFacts::default())
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&TYPED_NODES, &[FactKind::Type])
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.found(root, graphs_of(views), views.scopes.as_ref(), &UnitTypeFacts::default())
    }

    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.found(root, graphs_of(views), views.scopes.as_ref(), types)
    }
}
