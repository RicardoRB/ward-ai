//! The values the names of one file are given, which say what a content type can be.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// What the file says the names hold.
#[derive(Default)]
pub struct Values<'a> {
    /// Every value a local, field or constant of a name is given.
    pub given: BTreeMap<String, Vec<&'a SyntaxNode>>,
    /// The names of parameters, whose values the file does not show.
    pub parameters: BTreeSet<String>,
    /// The values the methods of a name return.
    pub returned: BTreeMap<String, Vec<&'a SyntaxNode>>,
    /// The types the file declares.
    pub types: BTreeSet<String>,
}

impl<'a> Values<'a> {
    pub fn of(root: &'a SyntaxNode) -> Self {
        let mut values = Values::default();
        values.visit(root);
        values
    }

    fn visit(&mut self, node: &'a SyntaxNode) {
        match node.kind.as_str() {
            "parameter" | "explicit_anonymous_function_parameter" => {
                self.parameters.extend(node.child("identifier").map(text));
            }
            "local_variable_declarator" => self.give(node, "local_variable_initializer"),
            "variable_declarator" => self.give(node, "variable_initializer"),
            "constant_declarator" => self.give(node, "constant_expression"),
            "method_declaration" | "local_function_declaration" => self.method(node),
            "class_declaration" | "struct_declaration" | "record_declaration" => {
                self.types.extend(node.child("identifier").map(text));
            }
            _ => {}
        }
        node.children.iter().for_each(|part| self.visit(part));
    }

    /// The value of a declarator, which is its child of kind `value`.
    fn give(&mut self, declarator: &'a SyntaxNode, value: &str) {
        if let Some((name, value)) = declarator.child("identifier").zip(declarator.children.iter().find(|c| c.kind == value)) {
            self.given.entry(text(name)).or_default().push(value);
        }
    }

    fn method(&mut self, node: &'a SyntaxNode) {
        let written = node.child("member_name").unwrap_or(node);
        let Some((name, body)) = written.child("identifier").zip(node.child("method_body")) else { return };
        let arrow = body.children.first().is_some_and(|c| c.fields.get("text").is_some_and(|t| t == "=>"));
        let found = self.returned.entry(text(name)).or_default();
        if arrow {
            found.extend(body.children_of("expression"));
        } else {
            returns_of(body, found);
        }
    }
}

fn text(node: &SyntaxNode) -> String {
    crate::domain::syntax::text(node)
}

/// The values of each `return` of a body, not of the lambdas and local functions in it.
fn returns_of<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if matches!(node.kind.as_str(), "lambda_expression" | "local_function_declaration") {
        return;
    }
    if node.kind == "return_statement" {
        found.extend(node.child("expression"));
    }
    node.children.iter().for_each(|part| returns_of(part, found));
}
