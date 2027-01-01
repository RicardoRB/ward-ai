//! One walk of a file: what it declares, and what each of its names refers to.

use super::syntax::{child, declared_name, joined, only_child_chain};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{Binding, ReferenceAccess, UnitScopes};
use ward_analysis_engine::domain::check::{ScopeView, Visit, leaf_text, leaves, visits};

/// The nodes that declare a name that may carry a type or an initial value.
const VARIABLES: [&str; 9] = [
    "variableDeclaration",
    "requiredParameter",
    "optionalParameter",
    "restParameter",
    "formalParameterArg",
    "lastFormalParameterArg",
    "propertyMemberDeclaration",
    "fieldDefinition",
    "catchProduction",
];
const FUNCTIONS: [&str; 2] = ["functionDeclaration", "generatorFunctionDeclaration"];
const OTHERS: [&str; 4] = ["enumDeclaration", "classDeclaration", "interfaceDeclaration", "typeAliasDeclaration"];

#[derive(Default)]
pub(super) struct Index<'u> {
    pub(super) root: Option<&'u SyntaxNode>,
    /// The declarations of variables, parameters and fields, by the offset where the name starts.
    pub(super) declarations: BTreeMap<usize, Visit<'u>>,
    /// The function declarations, by the offset where the name starts.
    pub(super) functions: BTreeMap<usize, Visit<'u>>,
    /// The binding of each resolved name, by the offset where it is used.
    pub(super) references: BTreeMap<usize, &'u Binding>,
    /// The declarations whose variable is written again, by the offset where the name starts.
    pub(super) reassigned: BTreeSet<usize>,
    pub(super) scopes: Option<&'u UnitScopes>,
    pub(super) enums: BTreeMap<String, Vec<&'u SyntaxNode>>,
    /// The names of the classes and interfaces.
    pub(super) classes: BTreeSet<String>,
    /// The class declarations, by the offset where the name starts.
    pub(super) class_nodes: BTreeMap<usize, &'u SyntaxNode>,
    /// Where each declared name is first used, by the offset where its declaration starts.
    pub(super) first_uses: BTreeMap<usize, usize>,
    /// The interface declarations by name.
    pub(super) interfaces: BTreeMap<String, Vec<&'u SyntaxNode>>,
    /// The type aliases by name, none where one has parameters.
    pub(super) aliases: BTreeMap<String, Vec<Option<&'u SyntaxNode>>>,
}

impl<'u> Index<'u> {
    pub(super) fn new(root: &'u SyntaxNode, view: Option<&'u ScopeView>) -> Self {
        let mut index = Self { root: Some(root), scopes: view.map(ScopeView::scopes), ..Self::default() };
        index.read_references();
        let wanted = |kind: &str| VARIABLES.contains(&kind) || FUNCTIONS.contains(&kind) || OTHERS.contains(&kind);
        for visit in visits(root, &wanted) {
            index.declare(visit);
        }
        index
    }

    fn read_references(&mut self) {
        for reference in self.scopes.iter().flat_map(|scopes| scopes.references()) {
            let Some(binding) = &reference.resolved else { continue };
            let declared = binding.declaration.start_offset();
            self.references.insert(reference.span.start_offset(), binding);
            if reference.span.start_offset() != declared {
                let first = self.first_uses.entry(declared).or_insert_with(|| reference.span.start_offset());
                *first = (*first).min(reference.span.start_offset());
            }
            // the declaration writes its initial value at the name itself
            if reference.access != ReferenceAccess::Read && reference.span.start_offset() != declared {
                self.reassigned.insert(declared);
            }
        }
    }

    fn declare(&mut self, visit: Visit<'u>) {
        let node = visit.node;
        let kind = node.kind.as_str();
        if VARIABLES.contains(&kind) {
            if let Some(name) = declared_name(node) {
                self.declarations.insert(name.span.start_offset(), visit);
            }
            return;
        }
        let Some(name) = child(node, "identifier").map(only_child_chain) else { return };
        if FUNCTIONS.contains(&kind) {
            self.functions.insert(name.span.start_offset(), visit);
            return;
        }
        if kind == "classDeclaration" {
            self.class_nodes.insert(name.span.start_offset(), node);
        }
        let name = leaf_text(name).to_owned();
        match kind {
            "enumDeclaration" => self.enums.entry(name).or_default().push(node),
            "typeAliasDeclaration" => {
                let value = child(node, "type_").filter(|_| child(node, "typeParameters").is_none());
                self.aliases.entry(name).or_default().push(value);
            }
            "interfaceDeclaration" => {
                self.interfaces.entry(name.clone()).or_default().push(node);
                self.classes.insert(name);
            }
            _ => {
                self.classes.insert(name);
            }
        }
    }

    /// How many declarations of its name the scope of `binding` holds.
    pub(super) fn declarations_of(&self, binding: &Binding) -> usize {
        self.scopes
            .and_then(|scopes| scopes.scopes().get(binding.scope))
            .map_or(0, |scope| scope.bindings.iter().filter(|other| other.name == binding.name).count())
    }

    /// Whether the function declared at `declared` has a sibling of its name: an overload.
    pub(super) fn is_overloaded(&self, declared: usize) -> bool {
        self.overloads(declared).len() > 1
    }

    /// The function declarations of the name of the one declared at `declared`, in its statement
    /// list, which includes itself.
    pub(super) fn overloads(&self, declared: usize) -> Vec<&'u SyntaxNode> {
        let Some(function) = self.functions.get(&declared) else { return Vec::new() };
        let name = |visit: &Visit<'u>| child(visit.node, "identifier").map(joined);
        self.functions
            .values()
            .filter(|other| name(other) == name(function))
            .filter(|other| block_of(other).zip(block_of(function)).is_some_and(|(a, b)| std::ptr::eq(a, b)))
            .map(|other| other.node)
            .collect()
    }

    /// Whether the file binds `name` itself, as a value or a type.
    pub(super) fn declares_name(&self, name: &str) -> bool {
        self.scopes.is_some_and(|scopes| {
            scopes.scopes().iter().skip(1).any(|scope| scope.bindings.iter().any(|binding| binding.name == name))
        })
    }
}

/// The list of statements a declaration stands in.
fn block_of<'u>(visit: &Visit<'u>) -> Option<&'u SyntaxNode> {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|node| matches!(node.kind.as_str(), "sourceElements" | "statementList"))
        .copied()
}

/// The names of the members of an enum.
pub(super) fn members_of(enumeration: &SyntaxNode) -> Vec<String> {
    visits(enumeration, &|kind| kind == "enumMember")
        .into_iter()
        .filter_map(|member| child(member.node, "propertyName"))
        .map(|name| match leaves(name).as_slice() {
            [only] if only.kind == "StringLiteral" => {
                let text = leaf_text(only);
                text.get(1..text.len().saturating_sub(1)).unwrap_or(text).to_owned()
            }
            _ => joined(name),
        })
        .collect()
}
