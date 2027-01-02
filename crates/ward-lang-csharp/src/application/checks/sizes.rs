//! The size checks of C# that the generic checks cannot state: the parameter count of a declaration
//! whose signature is set in that declaration, and the nesting depth of the control statements.

use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The statements that open a level of nesting.
const NESTING: [&str; 8] = [
    "if_statement",
    "for_statement",
    "foreach_statement",
    "while_statement",
    "do_statement",
    "switch_statement",
    "try_statement",
    "using_statement",
];

/// The nodes that start a new body: nesting inside them is counted from zero.
const RESETS: [&str; 3] = ["lambda_expression", "anonymous_method_expression", "local_function_declaration"];

fn fill(message: &str, value: usize, max: usize) -> String {
    message.replace("{value}", &value.to_string()).replace("{max}", &max.to_string())
}

/// `csharp-parameter-count`: a method or constructor with more than `max` parameters, unless its
/// signature is fixed by another declaration that is written elsewhere: an `override`, or an
/// explicit interface implementation (`void IShape.Draw(...)`).
struct ParameterCount {
    max: usize,
    message: String,
}

impl ParameterCount {
    fn has_modifier(member: &SyntaxNode, keyword: &str) -> bool {
        member.children.iter().filter(|child| child.kind == "modifier").any(|modifier| modifier.children.iter().any(|token| token.kind == format!("'{keyword}'")))
    }

    fn is_explicit_implementation(declaration: &SyntaxNode) -> bool {
        declaration.children.iter().filter(|child| child.kind == "member_name").any(|name| name.children.iter().any(|part| part.kind == "'.'"))
    }

    fn parameters(declaration: &SyntaxNode) -> usize {
        declaration.children.iter().filter(|child| child.kind == "parameter_list").map(|list| list.children.iter().filter(|parameter| parameter.kind == "parameter").count()).sum()
    }

    fn check_member(&self, member: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        if Self::has_modifier(member, "override") {
            return;
        }
        for body in member.children.iter().filter(|child| child.kind == "member_body") {
            for declaration in body.children.iter().filter(|child| matches!(child.kind.as_str(), "method_declaration" | "constructor_declaration")) {
                let count = Self::parameters(declaration);
                if count > self.max && !Self::is_explicit_implementation(declaration) {
                    found.push(RuleMatch::at(declaration.span, fill(&self.message, count, self.max)));
                }
            }
        }
    }
}

impl RuleCheck for ParameterCount {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            if node.kind == "member_declaration" {
                self.check_member(node, &mut found);
            }
            pending.extend(node.children.iter());
        }
        found.sort_by_key(|found| found.span.map(|span| (span.start_line(), span.start_column())));
        found
    }
}

/// `csharp-nesting-depth`: the first control statement that sits more than `max` statements deep.
/// An `else if` continues the chain of its `if` and opens no level; a lambda, an anonymous method
/// and a local function start again from zero.
struct NestingDepth {
    max: usize,
    message: String,
}

/// A node to visit: its depth (the levels open around it) and whether it is the `if` that follows an
/// `else`.
struct Pending<'a> {
    node: &'a SyntaxNode,
    depth: usize,
    after_else: bool,
}

impl NestingDepth {
    fn level(node: &SyntaxNode, depth: usize, after_else: bool) -> usize {
        if node.kind == "if_statement" && after_else {
            depth
        } else if NESTING.contains(&node.kind.as_str()) {
            depth + 1
        } else {
            depth
        }
    }

    fn children<'a>(node: &'a SyntaxNode, depth: usize, after_else: bool) -> Vec<Pending<'a>> {
        let wrapper = node.children.len() == 1;
        let mut previous_is_else = false;
        node.children
            .iter()
            .map(|child| {
                let pending = Pending { node: child, depth, after_else: (previous_is_else && child.kind == "embedded_statement") || (wrapper && after_else) };
                previous_is_else = child.kind == "'else'";
                pending
            })
            .collect()
    }
}

impl RuleCheck for NestingDepth {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let mut pending = vec![Pending { node: root, depth: 0, after_else: false }];
        while let Some(Pending { node, depth, after_else }) = pending.pop() {
            let depth = if RESETS.contains(&node.kind.as_str()) { 0 } else { depth };
            let level = Self::level(node, depth, after_else);
            let continues = node.kind == "if_statement" && after_else;
            if level == self.max + 1 && !continues && NESTING.contains(&node.kind.as_str()) {
                found.push(RuleMatch::at(node.span, fill(&self.message, level, self.max)));
            }
            pending.extend(Self::children(node, level, after_else && !NESTING.contains(&node.kind.as_str())));
        }
        found.sort_by_key(|found| found.span.map(|span| (span.start_line(), span.start_column())));
        found
    }
}

/// `csharp-parameter-count` with its `max` and `message`.
fn parameter_count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(ParameterCount { max: body.integer("max")?, message: body.required("message")? })))
}

/// `csharp-nesting-depth` with its `max` and `message`.
fn nesting_depth(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(NestingDepth { max: body.integer("max")?, message: body.required("message")? })))
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("csharp-nesting-depth".to_owned(), CheckFactory::new(nesting_depth)),
        ("csharp-parameter-count".to_owned(), CheckFactory::new(parameter_count)),
    ]
}
