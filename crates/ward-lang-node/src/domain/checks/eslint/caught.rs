//! The eslint check of a built-in error thrown in a `catch` without the caught error as cause.

use super::errors::argument_items;
use super::tree::{SEQUENCE, SINGLE, child_of, inner_of, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const NEW_WITH_CALLEE: usize = 3;
const CAUSE: &str = "cause";
const AGGREGATE: &str = "AggregateError";
const CAUSE_INDEX: usize = 1;
const AGGREGATE_CAUSE_INDEX: usize = 2;
const OBJECT: &str = "objectLiteral";
const BUILT_IN_ERRORS: [&str; 8] = [
    "Error",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SyntaxError",
    "TypeError",
    "URIError",
    AGGREGATE,
];
const FUNCTIONS: [&str; 7] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "constructorDeclaration",
    "classDeclaration",
    "classExpression",
];

/// The messages of [`PreserveCaughtErrorCheck`].
#[derive(Debug, Clone)]
pub struct CaughtErrorMessages {
    /// A thrown error without the caught error as its cause.
    pub missing_cause: String,
    /// A destructured catch parameter.
    pub partial: String,
    /// A catch without a parameter, when one is required.
    pub missing_parameter: String,
    /// A cause that is another value.
    pub incorrect_cause: String,
}

/// Reports a built-in error thrown inside a `catch` without the caught error as its `cause`, like
/// ESLint `preserve-caught-error`. A destructured catch parameter is reported at the catch clause;
/// a missing parameter is reported at the throw only when a catch parameter is required. Causes
/// that are not an object literal are not judged.
#[derive(Debug, Clone)]
pub struct PreserveCaughtErrorCheck {
    require_catch_parameter: bool,
    messages: CaughtErrorMessages,
}

/// The innermost catch parameter: its name, or none when the catch has no parameter.
#[derive(Debug, Clone)]
struct Caught(Option<String>);

/// A call or construction of a built-in error type: its name and its arguments.
struct BuiltInCall<'t> {
    name: String,
    arguments: &'t SyntaxNode,
}

impl PreserveCaughtErrorCheck {
    /// The check, with whether a catch must declare a parameter.
    #[must_use]
    pub const fn new(require_catch_parameter: bool, messages: CaughtErrorMessages) -> Self {
        Self {
            require_catch_parameter,
            messages,
        }
    }

    /// Walks the tree with the innermost catch parameter.
    fn walk(&self, node: &SyntaxNode, caught: Option<&Caught>, matches: &mut Vec<RuleMatch>) {
        if node.kind == "throwStatement"
            && let Some(scope) = caught
        {
            self.check_throw(node, scope, matches);
        }
        if node.kind == "catchProduction" {
            let inner = self.catch_of(node, matches);
            for child in &node.children {
                self.walk(child, inner.as_ref(), matches);
            }
            return;
        }
        // a method of a JavaScript object literal is a property with a function body
        let body = node.children.iter().any(|child| child.kind == "functionBody");
        let next = if body || FUNCTIONS.contains(&node.kind.as_str()) {
            None
        } else {
            caught
        };
        for child in &node.children {
            self.walk(child, next, matches);
        }
    }

    /// The catch clause's parameter; a destructured one is reported and its throws are not
    /// checked.
    fn catch_of(&self, clause: &SyntaxNode, matches: &mut Vec<RuleMatch>) -> Option<Caught> {
        let parameter = parameter_parts(clause);
        if let Some(identifier) = parameter.iter().find(|c| c.kind == "identifier") {
            return Some(Caught(Some(leaf_text(identifier))));
        }
        if parameter
            .iter()
            .any(|c| c.kind == OBJECT || c.kind == "arrayLiteral")
        {
            matches.push(RuleMatch::at(clause.span, self.messages.partial.clone()));
            return None;
        }
        Some(Caught(None))
    }

    fn check_throw(&self, statement: &SyntaxNode, caught: &Caught, matches: &mut Vec<RuleMatch>) {
        let Some(call) = thrown(statement).and_then(built_in_call) else {
            return;
        };
        match &caught.0 {
            None if self.require_catch_parameter => matches.push(RuleMatch::at(
                statement.span,
                self.messages.missing_parameter.clone(),
            )),
            None => {}
            Some(name) => self.check_cause(statement, &call, name, matches),
        }
    }

    fn check_cause(
        &self,
        statement: &SyntaxNode,
        call: &BuiltInCall<'_>,
        name: &str,
        matches: &mut Vec<RuleMatch>,
    ) {
        let values = argument_values(call.arguments);
        let index = if call.name == AGGREGATE {
            AGGREGATE_CAUSE_INDEX
        } else {
            CAUSE_INDEX
        };
        let Some(value) = values.get(index) else {
            matches.push(RuleMatch::at(
                statement.span,
                self.messages.missing_cause.clone(),
            ));
            return;
        };
        let Some(object) = object_of(value) else {
            return;
        };
        let cause = object.children.iter().find(|c| {
            c.kind == "propertyAssignment"
                && c.children.first().is_some_and(|k| leaf_text(k) == CAUSE)
        });
        match cause {
            None => matches.push(RuleMatch::at(
                statement.span,
                self.messages.missing_cause.clone(),
            )),
            Some(property) if !cause_is(property, name) => matches.push(RuleMatch::at(
                property
                    .children
                    .get(2)
                    .map_or(property.span, |value| value.span),
                self.messages.incorrect_cause.clone(),
            )),
            Some(_) => {}
        }
    }
}

impl RuleCheck for PreserveCaughtErrorCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.walk(root, None, &mut matches);
        matches
    }
}

/// The nodes of a catch clause's parameter, which the tree holds directly or in an assignable.
fn parameter_parts(clause: &SyntaxNode) -> Vec<&SyntaxNode> {
    clause
        .children
        .iter()
        .flat_map(|child| {
            if child.kind == "assignable" {
                child.children.iter().collect::<Vec<_>>()
            } else {
                vec![child]
            }
        })
        .collect()
}

/// The expression a throw statement throws, which a sequence may wrap.
fn thrown(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &statement.children {
        if child.kind == SINGLE {
            return Some(child);
        }
        if child.kind == SEQUENCE {
            return child_of(child, SINGLE);
        }
    }
    None
}

fn built_in_call(expression: &SyntaxNode) -> Option<BuiltInCall<'_>> {
    let children = &expression.children;
    let callee = usize::from(children.len() == NEW_WITH_CALLEE && leaf_text(&children[0]) == "new");
    if children.len() < callee + 2 {
        return None;
    }
    let name = leaf_text(&children[callee]);
    let arguments = &children[callee + 1];
    (arguments.kind == "arguments" && BUILT_IN_ERRORS.contains(&name.as_str()))
        .then_some(BuiltInCall { name, arguments })
}

/// The options argument must give the caught error as the cause.
fn cause_is(property: &SyntaxNode, name: &str) -> bool {
    let children = &property.children;
    children.len() == NEW_WITH_CALLEE
        && leaf_text(&children[0]) == CAUSE
        && leaf_text(&children[2]) == name
}

fn object_of(value: &SyntaxNode) -> Option<&SyntaxNode> {
    match inner_of(value).children.as_slice() {
        [only] if only.kind == OBJECT => Some(only),
        _ => None,
    }
}

fn argument_values(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    argument_items(arguments)
        .into_iter()
        .filter_map(|item| match item.kind.as_str() {
            SINGLE => Some(item),
            "argument" => child_of(item, SINGLE),
            _ => None,
        })
        .collect()
}
