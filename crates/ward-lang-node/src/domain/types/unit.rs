//! One unit as the type facts see it, as 0.12.x `UnitModel` and `SiteDeclarer` index it: its
//! nodes by span, their parents, its name references and the sites that declare its names.

use super::program::Module;
use super::tree::{child, find, text, variable_name};
use std::collections::HashMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, NameReference, UnitScopes};
use ward_analysis_api::domain::types::UnitTypeFacts;

const PARAMETER_KINDS: [&str; 5] = ["requiredParameter", "optionalParameter", "restParameter", "formalParameterArg", "lastFormalParameterArg"];

/// What declares a name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SiteKind {
    Variable,
    Parameter,
    Function,
    Class,
}

/// The declaration of a name.
#[derive(Clone, Copy)]
pub struct Site<'t> {
    pub kind: SiteKind,
    pub node: &'t SyntaxNode,
    pub is_const: bool,
}

/// The address of a node, which keys the maps of one tree.
pub fn id(node: &SyntaxNode) -> usize {
    std::ptr::from_ref(node) as usize
}

/// A unit with its tree, scopes and module.
pub struct UnitModel<'t> {
    pub module: Arc<Module>,
    scopes: &'t UnitScopes,
    references: HashMap<String, usize>,
    sites: HashMap<String, Site<'t>>,
    nodes: HashMap<String, Vec<&'t SyntaxNode>>,
    parents: HashMap<usize, &'t SyntaxNode>,
}

impl<'t> UnitModel<'t> {
    pub fn new(tree: &'t SyntaxNode, scopes: &'t UnitScopes, module: Arc<Module>) -> Self {
        let references = scopes.references().iter().enumerate().map(|(index, reference)| (UnitTypeFacts::key(&reference.span), index)).collect();
        let mut model = Self { module, scopes, references, sites: HashMap::new(), nodes: HashMap::new(), parents: HashMap::new() };
        model.index(tree, None);
        model
    }

    pub fn reference(&self, span: &Span) -> Option<&'t NameReference> {
        self.references.get(&UnitTypeFacts::key(span)).map(|index| &self.scopes.references()[*index])
    }

    /// The references that resolve to `binding`.
    pub fn references_to<'b>(&'b self, binding: &'b Binding) -> impl Iterator<Item = &'t NameReference> + 'b {
        self.scopes.references().iter().filter(move |reference| reference.resolved.as_ref() == Some(binding))
    }

    pub fn site(&self, span: &Span) -> Option<Site<'t>> {
        self.sites.get(&UnitTypeFacts::key(span)).copied()
    }

    pub fn nodes_at(&self, span: &Span) -> Vec<&'t SyntaxNode> {
        self.nodes.get(&UnitTypeFacts::key(span)).cloned().unwrap_or_default()
    }

    pub fn parent(&self, node: &SyntaxNode) -> Option<&'t SyntaxNode> {
        self.parents.get(&id(node)).copied()
    }

    fn index(&mut self, node: &'t SyntaxNode, parent: Option<&'t SyntaxNode>) {
        if let Some(parent) = parent {
            self.parents.insert(id(node), parent);
        }
        self.nodes.entry(UnitTypeFacts::key(&node.span)).or_default().push(node);
        self.declare(node);
        for child in &node.children {
            self.index(child, Some(node));
        }
    }

    fn declare(&mut self, node: &'t SyntaxNode) {
        match node.kind.as_str() {
            "variableDeclaration" => {
                let list = self.parent(node);
                let is_const = declares_const(list) || list.is_some_and(|list| declares_const(self.parent(list)));
                self.record(variable_name(node), SiteKind::Variable, node, is_const);
            }
            "functionDeclaration" => self.record(child(node, "identifier"), SiteKind::Function, node, false),
            "classDeclaration" => self.record(child(node, "identifier"), SiteKind::Class, node, false),
            "arrowFunctionParameters" => {
                if let Some(single) = child(node, "propertyName") {
                    self.record(Some(single), SiteKind::Parameter, node, false);
                }
            }
            kind if PARAMETER_KINDS.contains(&kind) => self.record(find(node, "identifier"), SiteKind::Parameter, node, false),
            _ => {}
        }
    }

    fn record(&mut self, name: Option<&'t SyntaxNode>, kind: SiteKind, node: &'t SyntaxNode, is_const: bool) {
        // a name inside a destructuring pattern has the type of its property, not of the pattern
        if declares_pattern(node) {
            return;
        }
        let identifier = name.and_then(|name| if name.kind == "identifier" { Some(name) } else { find(name, "identifier") });
        if let Some(identifier) = identifier {
            self.sites.insert(UnitTypeFacts::key(&identifier.span), Site { kind, node, is_const });
        }
    }
}

/// Whether the declaration or parameter names a destructuring pattern instead of one identifier.
fn declares_pattern(node: &SyntaxNode) -> bool {
    const PATTERNS: [&str; 3] = ["bindingPattern", "objectLiteral", "arrayLiteral"];
    let name = child(node, "identifierOrPattern").or_else(|| child(node, "assignable")).unwrap_or(node);
    name.children.iter().chain(std::iter::once(name)).any(|part| PATTERNS.contains(&part.kind.as_str()))
}

fn declares_const(node: Option<&SyntaxNode>) -> bool {
    node.and_then(|node| child(node, "varModifier")).is_some_and(|modifier| text(modifier) == "const")
}
