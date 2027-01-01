//! One unit as the type facts see it, as 0.12.x `UnitModel` and `SiteDeclarer` index it: its
//! nodes by span, their parents, its name references and the sites that declare its names.

use super::program::Module;
use super::tree::{child, find, text, variable_name};
use super::uses::{BindingUses, Uses};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, NameReference, UnitScopes};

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

/// The lines and columns of a span, which is what `UnitTypeFacts::key` prints: two spans are one
/// here exactly when their keys are one. A number instead of the text, for the millions of nodes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct SpanKey([u32; 4]);

impl SpanKey {
    fn of(span: &Span) -> Self {
        // a span keeps 32 bits for each of these, so none is cut
        let part = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        Self([span.start_line(), span.start_column(), span.end_line(), span.end_column()].map(part))
    }
}

/// The nodes of a tree by span: two arrays in key order, so the nodes of one span lie together in
/// the order of the tree.
struct NodesBySpan<'t> {
    keys: Vec<SpanKey>,
    nodes: Vec<&'t SyntaxNode>,
}

impl<'t> NodesBySpan<'t> {
    fn new(mut found: Vec<(SpanKey, &'t SyntaxNode)>) -> Self {
        found.sort_by_key(|(key, _)| *key);
        Self { keys: found.iter().map(|(key, _)| *key).collect(), nodes: found.iter().map(|(_, node)| *node).collect() }
    }

    fn at(&self, key: SpanKey) -> &[&'t SyntaxNode] {
        let first = self.keys.partition_point(|other| *other < key);
        let count = self.keys[first..].iter().take_while(|other| **other == key).count();
        &self.nodes[first..first + count]
    }
}

/// A unit with its tree, scopes and module.
pub struct UnitModel<'t> {
    pub module: Arc<Module>,
    scopes: &'t UnitScopes,
    references: HashMap<SpanKey, usize>,
    uses: BindingUses<'t>,
    sites: HashMap<SpanKey, Site<'t>>,
    nodes: NodesBySpan<'t>,
    parents: HashMap<usize, &'t SyntaxNode>,
    /// The names of the classes, interfaces and enums declared anywhere in the unit.
    object_types: HashSet<String>,
}

impl<'t> UnitModel<'t> {
    pub fn new(tree: &'t SyntaxNode, scopes: &'t UnitScopes, module: Arc<Module>) -> Self {
        let references = scopes.references().iter().enumerate().map(|(index, reference)| (SpanKey::of(&reference.span), index)).collect();
        let mut model = Self { module, scopes, references, uses: BindingUses::new(scopes), sites: HashMap::new(), nodes: NodesBySpan::new(Vec::new()), parents: HashMap::new(), object_types: HashSet::new() };
        let mut found = Vec::new();
        model.index(tree, None, &mut found);
        model.nodes = NodesBySpan::new(found);
        model
    }

    /// Whether the unit declares a class, an interface or an enum named `name`, at any depth.
    pub fn declares_object_type(&self, name: &str) -> bool {
        self.object_types.contains(name)
    }

    pub fn reference(&self, span: &Span) -> Option<&'t NameReference> {
        self.references.get(&SpanKey::of(span)).map(|index| &self.scopes.references()[*index])
    }

    /// The references that resolve to `binding`.
    pub fn uses_of(&self, binding: &Binding) -> &Uses<'t> {
        self.uses.of(binding)
    }

    pub fn site(&self, span: &Span) -> Option<Site<'t>> {
        self.sites.get(&SpanKey::of(span)).copied()
    }

    pub fn nodes_at(&self, span: &Span) -> &[&'t SyntaxNode] {
        self.nodes.at(SpanKey::of(span))
    }

    pub fn parent(&self, node: &SyntaxNode) -> Option<&'t SyntaxNode> {
        self.parents.get(&id(node)).copied()
    }

    fn index(&mut self, node: &'t SyntaxNode, parent: Option<&'t SyntaxNode>, found: &mut Vec<(SpanKey, &'t SyntaxNode)>) {
        if let Some(parent) = parent {
            self.parents.insert(id(node), parent);
        }
        found.push((SpanKey::of(&node.span), node));
        self.declare(node);
        for child in &node.children {
            self.index(child, Some(node), found);
        }
    }

    fn declare(&mut self, node: &'t SyntaxNode) {
        if matches!(node.kind.as_str(), "classDeclaration" | "interfaceDeclaration" | "enumDeclaration")
            && let Some(name) = child(node, "identifier")
        {
            self.object_types.insert(text(name));
        }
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
            self.sites.insert(SpanKey::of(&identifier.span), Site { kind, node, is_const });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nodes_of_one_span_come_in_the_order_of_the_tree() {
        let text = "a b";
        let span = |from: usize| Span::from_byte_range(text, from..from + 1).expect("span");
        let (outer, inner, other) = (SyntaxNode::leaf("outer", span(2)), SyntaxNode::leaf("inner", span(2)), SyntaxNode::leaf("other", span(0)));
        let nodes = NodesBySpan::new([&outer, &inner, &other].into_iter().map(|node| (SpanKey::of(&node.span), node)).collect());
        let kinds = |at: usize| nodes.at(SpanKey::of(&span(at))).iter().map(|node| node.kind.as_str()).collect::<Vec<_>>();
        assert_eq!(kinds(2), ["outer", "inner"]);
        assert_eq!(kinds(0), ["other"]);
        assert!(kinds(1).is_empty());
    }
}
