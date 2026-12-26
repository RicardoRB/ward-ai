//! The check of a function's javadoc tags against its signature, a port of Checkstyle's
//! JavadocMethod.

use super::javadoc::MODIFIERS;
use super::tree::{COMMENT, first_identifier, first_leaf, is_javadoc, is_nonempty, raw_text};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::RuleMatch;

use crate::domain::syntax::text;

static PARAM: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("@param\\s+(?:\\{[^}]*\\}\\s*)?\\[?([A-Za-z_$][\\w$]*)")
});
/// A block that declares a type (`@callback`, `@typedef`) documents no function below it.
static TYPE_BLOCK: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("@(?:callback|typedef)\\b"));
static TYPE_TAG: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("@type\\b"));
static RETURN: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("@returns?\\b"));

const METHODS: [&str; 3] = [
    "functionDeclaration",
    "methodDefinition",
    "constructorDeclaration",
];
const PARAMETERS: [&str; 5] = [
    "formalParameterArg",
    "lastFormalParameterArg",
    "requiredParameter",
    "optionalParameter",
    "restParameter",
];

/// Reports each javadoc of a function, method or constructor whose tags do not match its
/// signature: an untyped parameter without `@param`, a `@param` that names no parameter, and a non-void
/// function with no return type without `@return`. `{value}` in the message describes the problem.
#[derive(Debug, Clone)]
pub struct JavadocMethodCheck {
    allow_missing_param_tags: bool,
    allow_missing_return_tag: bool,
    message: String,
}

/// The tokens, javadocs and methods by the start of their first token.
#[derive(Default)]
struct Gathered<'t> {
    tokens: Vec<&'t SyntaxNode>,
    javadocs: Vec<&'t SyntaxNode>,
    methods: BTreeMap<usize, &'t SyntaxNode>,
}

impl<'t> Gathered<'t> {
    fn collect(&mut self, node: &'t SyntaxNode) {
        if node.kind == COMMENT {
            if is_javadoc(node) {
                self.javadocs.push(node);
            }
            return;
        }
        if METHODS.contains(&node.kind.as_str()) {
            self.methods
                .insert(first_leaf(node).span.start_offset(), node);
        }
        if node.children.is_empty() {
            if is_nonempty(node) {
                self.tokens.push(node);
            }
            return;
        }
        for child in &node.children {
            self.collect(child);
        }
    }

    /// The method whose first token follows the javadoc, skipping leading modifiers.
    fn method_after(&self, javadoc: &SyntaxNode) -> Option<&'t SyntaxNode> {
        let end = javadoc.span.end_offset();
        let mut at = self
            .tokens
            .iter()
            .position(|token| token.span.start_offset() >= end)?;
        while at < self.tokens.len() && MODIFIERS.contains(&raw_text(self.tokens[at])) {
            at += 1;
        }
        let token = self.tokens.get(at)?;
        self.methods.get(&token.span.start_offset()).copied()
    }
}

/// The parts of a function that hold the parameters of other functions: the body and the types, and
/// the kinds of a function nested in another, whose parameters and returns are its own.
const NESTED: [&str; 9] = [
    "functionBody",
    "arrowFunctionBody",
    "typeAnnotation",
    "typeParameters",
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "classDeclaration",
];

/// The names of the parameters, each with whether it has a type annotation: in TypeScript the
/// type already says what a `@param` tag would repeat.
fn parameters(node: &SyntaxNode, found: &mut Vec<(String, bool)>) {
    if PARAMETERS.contains(&node.kind.as_str()) {
        if let Some(name) = first_identifier(node) {
            let typed = node.children.iter().any(|child| child.kind == "typeAnnotation");
            found.push((text(name), typed));
        }
        return;
    }
    for child in node.children.iter().filter(|child| !NESTED.contains(&child.kind.as_str())) {
        parameters(child, found);
    }
}

fn parameter_names(node: &SyntaxNode, names: &mut Vec<String>) {
    let mut found = Vec::new();
    parameters(node, &mut found);
    names.extend(found.into_iter().map(|(name, _)| name));
}

/// The return annotation of a TypeScript signature, which sits under its call signature.
fn return_annotation(method: &SyntaxNode) -> Option<&SyntaxNode> {
    let signature = method
        .children
        .iter()
        .find(|child| child.kind == "callSignature")?;
    signature
        .children
        .iter()
        .find(|part| part.kind == "typeAnnotation")
}

/// Whether the function returns a value: a return type other than void, or a return in its body.
/// A `return` statement with a value anywhere in the body; a `return` in a string is no statement.
fn has_value_return(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        (child.kind == "returnStatement" && child.children.iter().any(|part| part.kind == "expressionSequence"))
            || (!NESTED.contains(&child.kind.as_str()) && has_value_return(child))
    })
}

fn returns_value(method: &SyntaxNode) -> bool {
    return_annotation(method).map_or_else(
        || has_value_return(method),
        |annotation| text(annotation).replace(':', "") != "void",
    )
}

impl JavadocMethodCheck {
    /// The check with its two allowances and the message.
    #[must_use]
    pub const fn new(
        allow_missing_param_tags: bool,
        allow_missing_return_tag: bool,
        message: String,
    ) -> Self {
        Self {
            allow_missing_param_tags,
            allow_missing_return_tag,
            message,
        }
    }

    fn problems(&self, javadoc: &SyntaxNode, method: &SyntaxNode) -> Vec<String> {
        let comment = raw_text(javadoc);
        let documented: BTreeSet<String> = PARAM
            .captures_all(comment)
            .iter()
            .map(|found| found.text(1).to_owned())
            .collect();
        let mut parameters_found = Vec::new();
        parameters(method, &mut parameters_found);
        let names: Vec<String> = parameters_found.iter().map(|(name, _)| name.clone()).collect();
        let mut problems = Vec::new();
        if !self.allow_missing_param_tags {
            problems.extend(
                parameters_found
                    .iter()
                    .filter(|(name, typed)| !typed && !documented.contains(name))
                    .map(|(name, _)| format!("expected @param tag for '{name}'")),
            );
        }
        problems.extend(
            documented
                .iter()
                .filter(|name| !names.contains(name))
                .map(|name| format!("unused @param tag for '{name}'")),
        );
        if !self.allow_missing_return_tag
            && return_annotation(method).is_none()
            && returns_value(method)
            && !RETURN.is_match(comment)
            && !TYPE_TAG.is_match(comment)
        {
            problems.push("expected @return tag".to_owned());
        }
        problems
    }
}

impl RuleCheck for JavadocMethodCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut gathered = Gathered::default();
        gathered.collect(root);
        let mut found = Vec::new();
        for javadoc in &gathered.javadocs {
            let Some(method) = gathered.method_after(javadoc) else {
                continue;
            };
            if TYPE_BLOCK.is_match(raw_text(javadoc)) {
                continue;
            }
            for problem in self.problems(javadoc, method) {
                let message = self.message.replace("{value}", &problem);
                found.push(RuleMatch::at(javadoc.span, message));
            }
        }
        found
    }
}

/// Reports each javadoc of a function whose `@param` tags name its parameters in another order
/// than the signature does. Tags that name no parameter, and parameters without a tag, are the
/// business of the method check and are left out of the comparison.
#[derive(Debug, Clone)]
pub struct JavadocParamOrderCheck {
    message: String,
}

impl JavadocParamOrderCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The documented parameters in tag order; the dotted tags of a property (`@param opts.x`) repeat
/// the name of their parameter and count once.
fn documented_in_order(comment: &str, names: &[String]) -> Vec<String> {
    let mut written: Vec<String> = PARAM
        .captures_all(comment)
        .iter()
        .map(|found| found.text(1).to_owned())
        .filter(|name| names.contains(name))
        .collect();
    written.dedup();
    written
}

impl RuleCheck for JavadocParamOrderCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut gathered = Gathered::default();
        gathered.collect(root);
        gathered
            .javadocs
            .iter()
            .filter(|javadoc| !TYPE_BLOCK.is_match(raw_text(javadoc)))
            .filter_map(|javadoc| Some((*javadoc, gathered.method_after(javadoc)?)))
            .filter(|(javadoc, method)| {
                let mut names = Vec::new();
                parameter_names(method, &mut names);
                let written = documented_in_order(raw_text(javadoc), &names);
                let wanted: Vec<String> = names.iter().filter(|name| written.contains(name)).cloned().collect();
                written != wanted
            })
            .map(|(javadoc, _)| RuleMatch::at(javadoc.span, self.message.clone()))
            .collect()
    }
}
