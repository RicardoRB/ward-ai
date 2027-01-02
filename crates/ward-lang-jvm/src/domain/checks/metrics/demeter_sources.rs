//! What the law of Demeter reads of the tree before it follows a value: the expression each write
//! of a local gives it, what a pattern variable was tested from, the bodies of lambdas and classes
//! that capture locals, and the classes of the file.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::jnodes::{kid, name};
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const EXPRESSION: &str = "expression";
const LAMBDA: &str = "lambdaExpression";
const TYPES: [&str; 4] = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration"];
const ASSIGNMENT_PARTS: usize = 3;

/// A variable that a pattern binds.
struct Pattern<'a> {
    name: String,
    /// Where the pattern is.
    start: usize,
    /// The member of a class that holds it, which bounds where the variable lives.
    scope: (usize, usize),
    /// The value the pattern tests.
    tested: &'a SyntaxNode,
}

/// What the tree of a file says of where values come from.
#[derive(Default)]
pub(super) struct Sources<'a> {
    /// The expression each local is given, by the start of the name that is written; in the order
    /// of the file, so that the values settle the same way each run.
    values: BTreeMap<usize, &'a SyntaxNode>,
    patterns: Vec<Pattern<'a>>,
    /// The lambdas and class bodies, outer before inner.
    bodies: Vec<(usize, usize)>,
    /// The classes of the file with their qualified name.
    classes: Vec<((usize, usize), String)>,
}

impl<'a> Sources<'a> {
    pub(super) fn of(root: &'a SyntaxNode) -> Self {
        let mut sources = Self::default();
        let package = package_of(root);
        for visit in visits(root, &|_| true) {
            sources.read(&visit, &package);
        }
        sources
    }

    pub(super) fn values(&self) -> impl Iterator<Item = (&usize, &&'a SyntaxNode)> {
        self.values.iter()
    }

    /// The value that the nearest pattern before `at` in the same member tests to bind `name`.
    pub(super) fn pattern(&self, name: &str, at: usize) -> Option<&'a SyntaxNode> {
        self.patterns
            .iter()
            .filter(|pattern| pattern.name == name && pattern.start < at && pattern.scope.0 <= at && at <= pattern.scope.1)
            .max_by_key(|pattern| pattern.start)
            .map(|pattern| pattern.tested)
    }

    /// The lambdas and class bodies around `at`, the innermost first.
    pub(super) fn bodies_around(&self, at: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.bodies.iter().rev().copied().filter(move |(start, end)| *start <= at && at < *end)
    }

    /// Whether the value is of a class that holds it, which is a friend of the code.
    pub(super) fn is_of_enclosing_class(&self, expression: &SyntaxNode, types: &UnitTypeFacts) -> bool {
        let Some(found) = types.type_of(&expression.span) else { return false };
        let written = found.name.replace('$', ".");
        let at = expression.span.start_offset();
        self.classes
            .iter()
            .any(|((start, end), class)| *start <= at && at < *end && *class == written && found.array_depth == 0)
    }

    fn read(&mut self, visit: &Visit<'a>, package: &str) {
        let node = visit.node;
        let span = (node.span.start_offset(), node.span.end_offset());
        match node.kind.as_str() {
            "variableDeclarator" => self.declared(node, kid(node, "variableInitializer").and_then(|i| kid(i, EXPRESSION))),
            "localVariableDeclaration" | "resource" | "enhancedForControl" => self.declared(node, kid(node, EXPRESSION)),
            EXPRESSION => self.expression(visit),
            "switchExpression" | "statement" => self.case_patterns(visit),
            LAMBDA | "classBody" => self.bodies.push(span),
            kind if TYPES.contains(&kind) => self.classes.push((span, class_name(visit, package))),
            _ => {}
        }
    }

    /// The name that `node` declares, with `value` as what it holds.
    fn declared(&mut self, node: &'a SyntaxNode, value: Option<&'a SyntaxNode>) {
        let holder = kid(node, "variableDeclaratorId").unwrap_or(node);
        if let Some((identifier, value)) = kid(holder, "identifier").zip(value) {
            self.values.insert(identifier.span.start_offset(), value);
        }
    }

    fn expression(&mut self, visit: &Visit<'a>) {
        let node = visit.node;
        match node.children.as_slice() {
            [target, assign, value] if assign.kind == "'='" && node.children.len() == ASSIGNMENT_PARTS => {
                if let Some(identifier) = kid(target, "primary").and_then(|p| kid(p, "identifier")) {
                    self.values.insert(identifier.span.start_offset(), value);
                }
            }
            [tested, test, bound] if test.kind == "'instanceof'" => self.bind(visit, tested, bound),
            [receiver, _, call] if call.kind == "methodCall" => self.values.extend(lambda_values(receiver, node)),
            _ => {}
        }
    }

    /// The variables of the patterns in the labels of a `switch`, which test what it switches on.
    fn case_patterns(&mut self, visit: &Visit<'a>) {
        let node = visit.node;
        if node.children.first().is_none_or(|first| first.kind != "'switch'") {
            return;
        }
        let Some(tested) = kid(node, EXPRESSION) else { return };
        for label in all_descendants(node).into_iter().filter(|part| part.kind == "casePattern") {
            self.bind(visit, tested, label);
        }
    }

    fn bind(&mut self, visit: &Visit<'a>, tested: &'a SyntaxNode, pattern: &'a SyntaxNode) {
        let scope = visit
            .ancestors
            .iter()
            .rev()
            .find(|ancestor| ancestor.kind == "classBodyDeclaration")
            .map_or((0, usize::MAX), |member| (member.span.start_offset(), member.span.end_offset()));
        let start = pattern.span.start_offset();
        for bound in bound_names(pattern) {
            self.patterns.push(Pattern { name: bound, start, scope, tested });
        }
    }
}

/// The parameters of each lambda passed to `call`, by the start of their name, which hold what its
/// receiver does.
fn lambda_values<'a>(receiver: &'a SyntaxNode, call: &'a SyntaxNode) -> Vec<(usize, &'a SyntaxNode)> {
    call_arguments(call)
        .into_iter()
        .filter_map(|argument| kid(argument, LAMBDA).and_then(|lambda| kid(lambda, "lambdaParameters")))
        .flat_map(names_bound)
        .map(|identifier| (identifier.span.start_offset(), receiver))
        .collect()
}

/// The names a pattern binds. The grammar reads the name of `x instanceof Type name` as one more
/// part of the type, so the last part of a type is taken as a name too.
fn bound_names(pattern: &SyntaxNode) -> Vec<String> {
    if pattern.kind == "typeType" {
        let parts: Vec<&SyntaxNode> =
            all_descendants(pattern).into_iter().filter(|part| part.kind == "typeIdentifier").collect();
        return parts.split_last().filter(|(_, rest)| !rest.is_empty()).map(|(last, _)| text(last)).into_iter().collect();
    }
    names_bound(pattern).into_iter().map(text).collect()
}

/// The identifiers under `node` that are not part of a type.
fn names_bound(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        match child.kind.as_str() {
            "identifier" => found.push(child),
            "typeType" | "annotation" => {}
            _ => found.extend(names_bound(child)),
        }
    }
    found
}

fn package_of(root: &SyntaxNode) -> String {
    let declared = kid(root, "packageDeclaration").and_then(|package| kid(package, "qualifiedName"));
    declared.map(text).unwrap_or_default()
}

/// The qualified name of the type that `visit` declares.
fn class_name(visit: &Visit<'_>, package: &str) -> String {
    let outer = visit.ancestors.iter().filter(|ancestor| TYPES.contains(&ancestor.kind.as_str()));
    let names = outer.map(|declaration| name(declaration)).chain([name(visit.node)]);
    let written: Vec<String> = std::iter::once(package.to_owned()).filter(|p| !p.is_empty()).chain(names).collect();
    written.join(".")
}
