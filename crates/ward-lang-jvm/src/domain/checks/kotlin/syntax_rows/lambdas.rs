//! The finders that read lambdas and `when` branches: the implicit `it` of a lambda that spans
//! lines, braces around a one-line branch, and a lambda that could follow the parentheses.
use super::callee::{Args, ends_in_lambda};
use super::receivers::MemberCall;
use super::visibility::{Callee, File};
use super::{Options, child, operand};
use crate::domain::checks::kotlin::source_tokens::{descendants, text_of};
use crate::domain::checks::finder_checks::{Hit, TypedHitCheck, TypedHitFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const POSTFIX: &str = "postfixUnaryExpression";
const OPERATION: &str = "postfixUnaryOperation";

/// A call that ends in a lambda inside its parentheses.
struct LambdaCall<'n, 'a> {
    node: &'a SyntaxNode,
    ancestors: &'n [&'a SyntaxNode],
    name: String,
    args: Args,
}

impl<'n, 'a> LambdaCall<'n, 'a> {
    fn of(node: &'a SyntaxNode, ancestors: &'n [&'a SyntaxNode]) -> Option<Self> {
        let [head, operation, ..] = node.children.as_slice() else { return None };
        let suffix = child(operation, "callSuffix").filter(|suffix| ends_in_lambda(suffix))?;
        let head = operand(head);
        (head.kind == "simpleIdentifier").then(|| Self { node, ancestors, name: text(head), args: Args::of(suffix) })
    }

    /// Whether the functions of other files that the call without a receiver reaches put the
    /// lambda last, when the facts name no callee and such functions exist.
    fn by_declarations(&self, file: &File<'_>, imported: Option<&str>) -> Option<bool> {
        if file.target_of(self.node, &self.name).is_some() {
            return None;
        }
        let found = file.top_level_elsewhere(&self.name, imported, &self.args);
        (!found.is_empty()).then(|| found.iter().all(|signature| signature.takes_last(self.args.count())))
    }

    /// Whether the facts of the callee put the lambda last, when they name the callee.
    fn by_facts(&self, file: &File<'_>) -> Option<bool> {
        let target = file.target_of(self.node, &self.name)?;
        let count = self.args.count();
        if !target.body.declared_by_project {
            return Some(target.parameters.len() == count && !target.is_varargs);
        }
        let declaring = target.declaring_type.as_ref()?;
        let found = if file.declares_class(&declaring.name) {
            file.members_of_target(target, &self.args)
        } else {
            file.members_elsewhere(&declaring.name, &target.name, &self.args)
        };
        Some(!found.is_empty() && found.iter().all(|signature| signature.takes_last(count)))
    }

    /// Whether a call without a receiver can take its lambda after the parentheses.
    fn unqualified(&self, file: &File<'a>, standard: &BTreeSet<String>) -> bool {
        match file.resolve(&self.name, &self.args, self.ancestors) {
            Callee::Declared(found) => found.iter().all(|signature| signature.takes_last(self.args.count())),
            Callee::Value => false,
            Callee::Hidden => self.by_facts(file) == Some(true),
            Callee::Imported(path) if !path.starts_with("kotlin.") => {
                self.by_facts(file).or_else(|| self.by_declarations(file, Some(&path))) == Some(true)
            }
            Callee::Imported(_) => self.by_facts(file).unwrap_or_else(|| standard.contains(&self.name)),
            Callee::Free => {
                let found = self.by_facts(file).or_else(|| self.by_declarations(file, None));
                found.unwrap_or_else(|| standard.contains(&self.name))
            }
        }
    }

    /// Whether a member call can take its lambda after the parentheses.
    fn qualified(&self, file: &File<'a>, standard: &BTreeSet<String>) -> bool {
        if let Some(found) = file.member_signatures(&self.name, &self.args, self.ancestors) {
            return found.iter().all(|signature| signature.takes_last(self.args.count()));
        }
        self.by_facts(file).unwrap_or_else(|| {
            let call = MemberCall { name: &self.name, args: &self.args, standard };
            file.receiver_takes_last(&call, self.ancestors)
        })
    }
}

/// A call whose last argument is a lambda inside the parentheses that could be written after them.
/// It is reported when the callee is known to take it last: by its declaration in the file, by the
/// facts, or as one of the functions of the standard library in `standard`, called without a
/// receiver or on a receiver known to have no member of that name.
#[must_use]
pub fn unnecessary_braces_around_trailing_lambda(standard: BTreeSet<String>, message: String) -> TypedHitCheck {
    let need = FactNeed::of(&["userType", POSTFIX, "classDeclaration", "atomicExpression"], &[FactKind::Call, FactKind::Members]);
    let find: TypedHitFind = Box::new(move |root, types| {
        let file = File::new(root, types);
        visits(root, &|kind| kind == POSTFIX)
            .into_iter()
            .filter_map(|visit| {
                let call = LambdaCall::of(visit.node, &visit.ancestors)?;
                let member = visit.parent().is_some_and(|parent| parent.kind == OPERATION);
                let fits = if member { call.qualified(&file, &standard) } else { call.unqualified(&file, &standard) };
                fits.then(|| Hit::at(visit.node.span))
            })
            .collect()
    });
    TypedHitCheck::new(message, need, find)
}

/// A lambda that spans several lines, declares no parameter and reads the implicit `it`.
#[must_use]
pub fn multiline_lambda_it_parameter(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "functionLiteral")
        .into_iter()
        // Inside a lambda with an implicit `it` of its own, an `it` may belong to that one, as the
        // lambda here may take no parameter, which the syntax cannot tell.
        .filter(|visit| visit.ancestors.iter().all(|a| a.kind != "functionLiteral" || child(a, "lambdaParameters").is_some()))
        .map(|visit| visit.node)
        .filter(|lambda| {
            child(lambda, "lambdaParameters").is_none()
                && lambda.span.start_line() != lambda.span.end_line()
                && reads_it(lambda)
        })
        .map(|lambda| RuleMatch::at(lambda.span, options.say("")))
        .collect()
}

/// Whether the body reads `it` itself: a nested lambda without parameters has an `it` of its own.
fn reads_it(lambda: &SyntaxNode) -> bool {
    lambda
        .children
        .iter()
        .filter(|c| c.kind == "statements")
        .any(|statements| names_it(statements, false))
}

/// Whether a statement of the list is a declaration.
fn declares(list: &SyntaxNode) -> bool {
    list.children
        .iter()
        .filter(|c| c.kind == "statement")
        .any(|statement| child(statement, "declaration").is_some())
}

/// Whether `node` reads `it`; `member` is true where the node names a member after a dot.
fn names_it(node: &SyntaxNode, member: bool) -> bool {
    let mut parts = node.children.iter().filter(|c| c.kind != "NL");
    let after_dot = parts.next().is_some_and(|c| c.kind == "memberAccessOperator");
    match node.kind.as_str() {
        "functionLiteral" if child(node, "lambdaParameters").is_none() => false,
        "simpleIdentifier" => !member && node.children.first().is_some_and(|name| text_of(name) == "it"),
        "postfixUnaryOperation" => node.children.iter().filter(|c| c.kind != "NL").enumerate().any(|(at, c)| names_it(c, after_dot && at == 1)),
        "postfixUnaryExpression" => node.children.iter().enumerate().any(|(at, c)| names_it(c, member && at == 0)),
        _ => node.children.iter().any(|c| names_it(c, member && node.children.len() == 1)),
    }
}

/// A `when` branch whose single statement is in braces that open and close on one line, unless the
/// statement is a declaration, which needs the braces.
#[must_use]
pub fn braces_on_when_statements(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "whenEntry")
        .into_iter()
        .filter_map(|visit| child(visit.node, "controlStructureBody").and_then(|body| child(body, "block")))
        .filter(|block| {
            block.span.start_line() == block.span.end_line()
                && child(block, "statements").is_some_and(|list| {
                    descendants(list).iter().filter(|n| n.kind == "statement").count() == 1
                })
                && !child(block, "statements").is_some_and(declares)
        })
        .map(|block| RuleMatch::at(block.span, options.say("")))
        .collect()
}
