//! The one pass over a file that collects what it binds.

use super::super::tree::{child_of, has_child};
use super::DELAY_NAMES;
use super::bound::{Bound, Function};
use super::syntax::{SINGLE, first_word, function_of, object_pattern, required_module, single_word, unwrapped};
use crate::domain::project::imports::{ImportedName, imported_names};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

/// What the file `root` binds.
pub(super) fn bound_of(root: &SyntaxNode) -> Bound<'_> {
    let mut collector = Collector { bound: Bound { imports: imported_names(root), ..Bound::default() } };
    collector.collect(root);
    collector.bound
}

struct Collector<'t> {
    bound: Bound<'t>,
}

impl<'t> Collector<'t> {
    fn collect(&mut self, node: &'t SyntaxNode) {
        match node.kind.as_str() {
            "functionDeclaration" => self.function_declaration(node),
            "variableDeclaration" => self.variable(node),
            "methodDefinition" | "propertyMemberDeclaration" | "fieldDefinition" => self.member(node),
            "formalParameterArg" | "requiredParameter" | "optionalParameter" => self.parameter(node),
            "arrowFunctionParameters" => self.bare_parameter(node),
            _ => {}
        }
        for child in &node.children {
            self.collect(child);
        }
    }

    fn function_declaration(&mut self, node: &'t SyntaxNode) {
        if let Some(name) = child_of(node, "identifier").and_then(first_word) {
            self.bound.declared.insert(name.to_owned());
            self.bound.functions.entry(name.to_owned()).or_default().push(Function { node });
        }
    }

    fn variable(&mut self, node: &'t SyntaxNode) {
        let Some(equals) = node.children.iter().position(|child| child.kind == "'='") else {
            return;
        };
        let (Some(pattern), Some(value)) = (node.children.first(), node.children.get(equals + 1)) else {
            return;
        };
        if let Some(required) = destructured_require(pattern, value) {
            self.require_members(required);
            return;
        }
        let Some(name) = single_word(pattern) else {
            self.bound.declared.extend(leaves(pattern).into_iter().map(|leaf| leaf_text(leaf).to_owned()));
            self.renamed(pattern);
            return;
        };
        self.bound.declared.insert(name.to_owned());
        match function_of(value) {
            Some(function) => self.bound.functions.entry(name.to_owned()).or_default().push(Function { node: function }),
            None => self.bound.values.entry(name.to_owned()).or_default().push(value),
        }
    }

    /// Keeps `const { other: sleep } = value` as a value of `sleep`: it takes a member of another
    /// name.
    fn renamed(&mut self, pattern: &'t SyntaxNode) {
        let properties = object_pattern(pattern).into_iter().flat_map(|object| &object.children);
        for property in properties.filter(|property| has_child(property, "':'")) {
            let words = leaves(property);
            let (Some(member), Some(local)) = (words.first(), words.last()) else {
                continue;
            };
            let (member, local) = (leaf_text(member), leaf_text(local));
            if DELAY_NAMES.contains(&local) && !DELAY_NAMES.contains(&member) {
                self.bound.values.entry(local.to_owned()).or_default().push(property);
            }
        }
    }

    /// Reads `const { a, b: c } = require('m')` as the named imports it stands for.
    fn require_members(&mut self, required: Required<'t>) {
        for RequiredMember { member, local, node } in required.members {
            self.bound.declared.insert(local.clone());
            self.bound.imports.push(ImportedName { member, local, specifier: required.module.clone(), span: node.span });
        }
    }

    fn member(&mut self, node: &'t SyntaxNode) {
        let name = child_of(node, "classElementName").or_else(|| child_of(node, "propertyName")).and_then(first_word);
        let function = if child_of(node, "functionBody").is_some() {
            Some(node)
        } else {
            child_of(node, "initializer").and_then(|initializer| child_of(initializer, SINGLE)).and_then(function_of)
        };
        if let (Some(name), Some(function)) = (name, function) {
            self.bound.methods.entry(name.to_owned()).or_default().push(Function { node: function });
        }
    }

    fn parameter(&mut self, node: &'t SyntaxNode) {
        let pattern = node.children.iter().find(|child| !matches!(child.kind.as_str(), "accessibilityModifier" | "typeAnnotation"));
        for leaf in pattern.into_iter().flat_map(leaves) {
            self.bind_parameter(leaf_text(leaf));
        }
    }

    /// `name => ..`, whose parameter stands without a list.
    fn bare_parameter(&mut self, node: &'t SyntaxNode) {
        if child_of(node, "formalParameterList").is_none()
            && let Some(name) = first_word(node)
        {
            self.bind_parameter(name);
        }
    }

    fn bind_parameter(&mut self, name: &str) {
        self.bound.declared.insert(name.to_owned());
        self.bound.parameters.insert(name.to_owned());
    }
}

/// The members that a `require()` pattern binds, and the module they come from.
struct Required<'t> {
    module: String,
    members: Vec<RequiredMember<'t>>,
}

struct RequiredMember<'t> {
    member: String,
    local: String,
    /// The node of the local name.
    node: &'t SyntaxNode,
}

fn destructured_require<'t>(pattern: &'t SyntaxNode, value: &SyntaxNode) -> Option<Required<'t>> {
    let module = required_module(unwrapped(value))?;
    let object = object_pattern(pattern)?;
    let properties = object.children.iter().filter(|property| property.kind == "propertyAssignment");
    let members = properties.filter_map(required_member).collect();
    Some(Required { module, members })
}

fn required_member(property: &SyntaxNode) -> Option<RequiredMember<'_>> {
    let words = leaves(property);
    let (member, local) = (words.first()?, words.last()?);
    Some(RequiredMember { member: leaf_text(member).to_owned(), local: leaf_text(local).to_owned(), node: local })
}
