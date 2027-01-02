//! The ktlint checks that read declarations, calls and the file name.
use super::{child, index_of};
use crate::domain::checks::kotlin::source_tokens::{expression, file_start, statements, text_of};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, Visit, leaves, text, visits};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::RuleMatch;

const PROPERTY: &str = "propertyDeclaration";
const FUNCTION: &str = "functionDeclaration";
const CLASS: &str = "classDeclaration";
const OBJECT: &str = "objectDeclaration";
const TOP_LEVEL: &str = "topLevelObject";
const MODIFIERS: &str = "modifierList";
const IDENTIFIER: &str = "simpleIdentifier";
const PRIVATE: &str = "private";
const NOT_PUBLIC: [&str; 3] = [PRIVATE, "protected", "internal"];

static BACKING_NAME: LazyLock<Builtin> = LazyLock::new(|| pattern("_[a-z][a-zA-Z0-9]*"));
static PASCAL_CASE: LazyLock<Builtin> = LazyLock::new(|| pattern("[A-Z][A-Za-z\\d]*"));
static IDENTIFIER_OR_THIS: LazyLock<Builtin> =
    LazyLock::new(|| pattern("this|[A-Za-z_][A-Za-z0-9_]*"));
static TO_STRING_CALL: LazyLock<Builtin> =
    LazyLock::new(|| pattern("([A-Za-z_][A-Za-z0-9_]*)\\.toString\\(\\)"));

fn pattern(text: &str) -> Builtin {
    Builtin::new(text)
}

fn of_kind<'a>(root: &'a SyntaxNode, kind: &str) -> Vec<Visit<'a>> {
    visits(root, &|k| k == kind)
}

fn has_modifier(declaration: &SyntaxNode, modifier: &str) -> bool {
    declaration
        .children
        .iter()
        .filter(|c| c.kind == MODIFIERS)
        .flat_map(|modifiers| leaves(modifiers))
        .any(|leaf| text_of(leaf) == modifier)
}

/// Reports a property named `_name` that is not a valid backing property, as ktlint's
/// `backing-property-naming` does: it must be private, lower camel case after the underscore,
/// and have a public property `name` or getter `getName()` in the same class or file, or in the
/// outer class when a companion object holds it.
pub struct BackingPropertyNamingCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for BackingPropertyNamingCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in of_kind(root, PROPERTY) {
            let property = visit.node;
            let Some(name) = declared_name(property, "variableDeclaration") else {
                continue;
            };
            let text = text(name);
            let holders = correlate_holders(&visit.ancestors);
            if backing_candidate(property, &text) && !valid_backing(property, &text, &holders)
            {
                found.push(RuleMatch::at(name.span, self.message.replace("{value}", &text)));
            }
        }
        found
    }
}

fn backing_candidate(property: &SyntaxNode, name: &str) -> bool {
    name.starts_with('_') && name.chars().count() > 1 && !has_modifier(property, "override")
}

/// Where the public property of a backing property may be: the class body that holds it and, for
/// one in a companion object, the body of the outer class; the file for a top-level one.
fn correlate_holders<'a>(ancestors: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    let mut bodies = ancestors.iter().enumerate().rev().filter(|(_, a)| a.kind == "classBody");
    let Some((at, body)) = bodies.next() else {
        return ancestors.iter().filter(|a| a.kind == "kotlinFile").copied().collect();
    };
    let companion = at > 0 && ancestors[at - 1].kind == "companionObject";
    let outer = bodies.next().filter(|_| companion).map(|(_, outer)| *outer);
    std::iter::once(*body).chain(outer).collect()
}

fn valid_backing(property: &SyntaxNode, name: &str, holders: &[&SyntaxNode]) -> bool {
    BACKING_NAME.is_whole_match(name)
        && has_modifier(property, PRIVATE)
        && holders.iter().any(|body| has_public_correlate(body, &name[1..]))
}

fn has_public_correlate(body: &SyntaxNode, plain: &str) -> bool {
    members(body, PROPERTY)
        .into_iter()
        .find(|candidate| declared_text(candidate, "variableDeclaration") == plain)
        .or_else(|| getter(body, &format!("get{}", capitalize(plain))))
        .is_some_and(|correlate| NOT_PUBLIC.iter().all(|m| !has_modifier(correlate, m)))
}

fn getter<'a>(body: &'a SyntaxNode, name: &str) -> Option<&'a SyntaxNode> {
    members(body, FUNCTION)
        .into_iter()
        .filter(|candidate| declared_text(candidate, "identifier") == name)
        .find(|function| has_no_value_parameter(function))
}

fn has_no_value_parameter(function: &SyntaxNode) -> bool {
    function
        .children
        .iter()
        .filter(|c| c.kind == "functionValueParameters")
        .all(|parameters| {
            parameters
                .children
                .iter()
                .all(|c| c.kind != "functionValueParameter")
        })
}

fn members<'a>(body: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    body.children
        .iter()
        .filter(|c| c.kind == "classMemberDeclaration" || c.kind == "topLevelObject")
        .flat_map(|member| member.children.iter())
        .filter(|declaration| declaration.kind == kind)
        .collect()
}

fn declared_name<'a>(declaration: &'a SyntaxNode, group: &str) -> Option<&'a SyntaxNode> {
    declaration
        .children
        .iter()
        .filter(|c| c.kind == group)
        .flat_map(|c| c.children.iter())
        .find(|c| c.kind == IDENTIFIER)
}

fn declared_text(declaration: &SyntaxNode, group: &str) -> String {
    declared_name(declaration, group)
        .map(text)
        .unwrap_or_default()
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Reports a file with no code, as ktlint's `no-empty-file` does: no top-level declaration and
/// no file annotation. The finding sits at the start of the file.
pub struct EmptyFileCheck {
    /// The message of the finding.
    pub message: String,
}

impl RuleCheck for EmptyFileCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        if root.kind != "kotlinFile" || has_code(root) {
            return Vec::new();
        }
        vec![RuleMatch::at(file_start(), self.message.clone())]
    }
}

fn has_code(root: &SyntaxNode) -> bool {
    root.children.iter().any(|c| {
        c.kind == TOP_LEVEL
            || c.kind == "preamble" && c.children.iter().any(|p| p.kind == "fileAnnotations")
    })
}

/// Reports a file whose name does not follow its declarations, as ktlint's `filename` does: a
/// single class names the file, a single object too, and otherwise the name is Pascal case.
pub struct FilenameCheck {
    /// The message of the finding.
    pub message: String,
}

impl RuleCheck for FilenameCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let path = unit.path().replace('\\', "/");
        let name = path.rsplit('/').next().unwrap_or_default();
        if !name.ends_with(".kt") || name == "package.kt" {
            return Vec::new();
        }
        let base = name.split('.').next().unwrap_or_default();
        if matches_declarations(base, &public_declarations(root)) {
            return Vec::new();
        }
        vec![RuleMatch::at(file_start(), self.message.clone())]
    }
}

fn matches_declarations(base: &str, declarations: &[&SyntaxNode]) -> bool {
    let classes: Vec<&&SyntaxNode> = declarations.iter().filter(|d| d.kind == CLASS).collect();
    if let [class] = classes.as_slice() {
        let class_name = identifier(class);
        return if has_not_extending(declarations, &class_name) {
            PASCAL_CASE.is_whole_match(base)
        } else {
            base == class_name
        };
    }
    if let [only] = declarations
        && only.kind == OBJECT
    {
        return base == identifier(only);
    }
    PASCAL_CASE.is_whole_match(base)
}

fn has_not_extending(declarations: &[&SyntaxNode], class_name: &str) -> bool {
    declarations.iter().any(|d| {
        d.kind == OBJECT || d.kind == PROPERTY || d.kind == FUNCTION && !extends(d, class_name)
    })
}

fn extends(function: &SyntaxNode, class_name: &str) -> bool {
    function
        .children
        .iter()
        .filter(|c| c.kind == "receiverType")
        .any(|receiver| text(receiver).contains(class_name))
}

fn public_declarations(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    root.children
        .iter()
        .filter(|c| c.kind == TOP_LEVEL)
        .flat_map(|top| top.children.iter())
        .filter(|declaration| !has_modifier(declaration, PRIVATE))
        .collect()
}

fn identifier(declaration: &SyntaxNode) -> String {
    child(declaration, IDENTIFIER)
        .map(|name| text(name).replace('`', ""))
        .unwrap_or_default()
}

/// Reports a block body that only returns a value or throws, as ktlint's
/// `function-expression-body` does: it could be an expression body.
pub struct FunctionExpressionBodyCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for FunctionExpressionBodyCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        of_kind(root, FUNCTION)
            .into_iter()
            .filter_map(|visit| child(child(visit.node, "functionBody")?, "block"))
            .filter(|block| single_jump(block))
            .map(|block| RuleMatch::at(block.span, self.message.clone()))
            .collect()
    }
}

fn single_jump(block: &SyntaxNode) -> bool {
    child(block, "statements")
        .map(statements)
        .filter(|list| list.len() == 1)
        .and_then(|list| expression(list[0], "jumpExpression"))
        .is_some_and(return_or_throw_with_value)
}

fn return_or_throw_with_value(jump: &SyntaxNode) -> bool {
    let keyword = jump.children.first().map(text).unwrap_or_default();
    let has_value = jump.children.iter().any(|c| c.kind == "expression");
    keyword == "throw" || keyword == "return" && has_value
}

/// Reports a redundant string template, as ktlint's `string-template` does: `${x.toString()}`
/// (at the dot) and `${name}` where the braces are not needed (at the expression).
pub struct StringTemplateCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for StringTemplateCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in of_kind(root, "lineStringExpression") {
            if let Some(expression) = child(visit.node, "expression")
                && let Some(span) = template_span(&visit, expression)
            {
                found.push(RuleMatch::at(span, self.message.clone()));
            }
        }
        found
    }
}

fn template_span(visit: &Visit, expression: &SyntaxNode) -> Option<Span> {
    let text = text(expression);
    if let Some(call) = TO_STRING_CALL.whole_captures(&text) {
        return dot_span(expression, call.text(1).chars().count());
    }
    (IDENTIFIER_OR_THIS.is_whole_match(&text) && followed_by_literal_boundary(visit))
        .then_some(expression.span)
}

fn followed_by_literal_boundary(visit: &Visit) -> bool {
    let Some(parent) = visit.parent() else {
        return false;
    };
    let Some(next) =
        index_of(&parent.children, visit.node).and_then(|i| parent.children.get(i + 1))
    else {
        return false;
    };
    next.kind == "'\"'" || next.kind == "lineStringContent" && starts_with_plain_character(next)
}

fn starts_with_plain_character(content: &SyntaxNode) -> bool {
    let leaves = leaves(content);
    let Some(first) = leaves.first().filter(|leaf| leaf.kind == "LineStrText") else {
        return false;
    };
    text_of(first)
        .chars()
        .next()
        .is_some_and(|c| c != '_' && !c.is_alphanumeric())
}

fn dot_span(expression: &SyntaxNode, name_length: usize) -> Option<Span> {
    let start = expression.span;
    let column = start.start_column() + name_length;
    let offset = start.start_offset() + name_length;
    let line = start.start_line();
    Span::new(line, column, line, column + 1, offset, offset + 1).ok()
}

/// Reports empty parentheses before a trailing lambda, as ktlint's
/// `unnecessary-parentheses-before-trailing-lambda` does.
pub struct TrailingLambdaParenthesesCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for TrailingLambdaParenthesesCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in of_kind(root, "callSuffix") {
            for pair in visit.node.children.windows(2) {
                if empty_arguments(&pair[0]) && is_plain_lambda(&pair[1]) {
                    found.push(RuleMatch::at(pair[0].span, self.message.clone()));
                }
            }
        }
        found
    }
}

/// A lambda without a leading name: the grammar reads a bare name before a lambda, as in the
/// infix call `bind<T>() with singleton { }`, as an annotation of that lambda.
fn is_plain_lambda(node: &SyntaxNode) -> bool {
    node.kind == "annotatedLambda" && node.children.iter().all(|c| c.kind != "unescapedAnnotation")
}

fn empty_arguments(node: &SyntaxNode) -> bool {
    node.kind == "valueArguments" && node.children.iter().all(|c| c.kind != "valueArgument")
}

/// Reports an explicit `Unit` return type of a function with a block body, as ktlint's
/// `no-unit-return` does. The finding covers the type.
pub struct UnitReturnCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for UnitReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in of_kind(root, FUNCTION) {
            let function = visit.node;
            if has_unit_type(function) && has_block_body(function) {
                found.extend(
                    function
                        .children
                        .iter()
                        .filter(|c| c.kind == "type")
                        .map(|t| RuleMatch::at(t.span, self.message.clone())),
                );
            }
        }
        found
    }
}

fn has_unit_type(function: &SyntaxNode) -> bool {
    function
        .children
        .iter()
        .any(|c| c.kind == "type" && text(c) == "Unit")
}

fn has_block_body(function: &SyntaxNode) -> bool {
    function
        .children
        .iter()
        .filter(|c| c.kind == "functionBody")
        .flat_map(|body| body.children.iter())
        .any(|c| c.kind == "block")
}
