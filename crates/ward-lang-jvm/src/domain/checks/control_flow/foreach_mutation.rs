//! Whether the body of a counting loop changes the collection the loop walks, which an enhanced
//! `for` loop does not allow: its iterator throws `ConcurrentModificationException`, or it keeps
//! walking the old collection after the variable is given another one.
//!
//! The collection is changed when the body calls a method of `Collection` or `List` that does so on
//! it, hands it to a method or constructor that is not one of the JDK that only reads it, or assigns
//! its variable. An array never changes its length, so only the assignment counts for one. An element
//! can also take itself out of its container: `element.remove()` or `element.detach()`, or a `remove`
//! or `removeChild` that is given the element, where the method is not one of the JDK. That says
//! nothing about a list the method made itself with `new`.
use crate::domain::checks::jnodes::field_names;
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::text;

const EXPRESSION: &str = "expression";
const MUTATORS: [&str; 20] = [
    "add", "addAll", "addFirst", "addLast", "clear", "offer", "offerFirst", "offerLast", "poll", "pollFirst", "pollLast", "pop", "push", "remove", "removeAll",
    "removeFirst", "removeIf", "removeLast", "retainAll", "sort",
];
const SELF_REMOVALS: [&str; 2] = ["remove", "detach"];
const REMOVALS_OF_AN_ARGUMENT: [&str; 2] = ["remove", "removeChild"];

/// A counting loop: its body, the collection it walks and its index.
pub struct Loop<'a> {
    pub body: &'a SyntaxNode,
    /// The nodes from the root to the loop.
    pub chain: &'a [&'a SyntaxNode],
    pub collection: &'a str,
    pub index: &'a str,
    pub array: bool,
}

/// A method call: its receiver, the name of the method and the arguments.
struct Call<'a> {
    node: &'a SyntaxNode,
    receiver: Option<&'a SyntaxNode>,
    name: String,
    arguments: Vec<&'a SyntaxNode>,
}

fn expressions(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().flat_map(|c| if c.kind == "expressionList" { expressions(c) } else { vec![c] }).filter(|c| c.kind == EXPRESSION).collect()
}

fn call(node: &SyntaxNode) -> Option<Call<'_>> {
    let method = node.child("methodCall").filter(|_| node.kind == EXPRESSION)?;
    Some(Call {
        node,
        receiver: node.child(EXPRESSION),
        name: method.child("identifier").map(text).unwrap_or_default(),
        arguments: method.child("arguments").map(expressions).unwrap_or_default(),
    })
}

impl Loop<'_> {
    pub fn changes_collection(&self, types: Option<&UnitTypeFacts>) -> bool {
        let names = self.aliases();
        let nodes = all_descendants(self.body);
        let is_collection = |node: &SyntaxNode| names.contains(&text(node));
        let assigned = nodes.iter().any(|n| matches!(n.children.as_slice(), [target, op, _] if op.kind == "'='" && text(target) == self.collection));
        let handed_on = !self.array
            && nodes.iter().filter(|n| hands_on(n, &is_collection)).any(|n| !types.is_some_and(|facts| only_read_by_jdk(n, facts)));
        let mutated = !self.array
            && nodes.iter().filter_map(|n| call(n)).any(|c| c.receiver.is_some_and(is_collection) && MUTATORS.contains(&c.name.as_str()));
        assigned || handed_on || mutated || types.is_some_and(|facts| self.element_leaves(&nodes, facts))
    }

    /// The collection and the locals of the body that are given it.
    fn aliases(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::from([self.collection.to_owned()]);
        names.extend(self.declared_as(|value| text(value) == self.collection));
        names
    }

    /// The locals of the body whose initial value `matches`.
    fn declared_as(&self, matches: impl Fn(&SyntaxNode) -> bool) -> Vec<String> {
        all_descendants(self.body)
            .into_iter()
            .filter(|n| n.kind == "variableDeclarator")
            .filter(|d| d.child("variableInitializer").and_then(|i| i.child(EXPRESSION)).is_some_and(&matches))
            .flat_map(field_names)
            .collect()
    }

    /// Whether the expression is the element at the index, `c.get(i)`, or a local that holds it.
    fn is_element(&self, node: &SyntaxNode, held: &[String]) -> bool {
        let written = text(node);
        written == format!("{}.get({})", self.collection, self.index) || held.contains(&written)
    }

    fn element_leaves(&self, nodes: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
        if self.array || self.made_here() {
            return false;
        }
        let held = self.declared_as(|value| self.is_element(value, &[]));
        let element = |node: &SyntaxNode| self.is_element(node, &held);
        nodes.iter().filter_map(|n| call(n)).any(|c| {
            let by_itself = c.arguments.is_empty() && SELF_REMOVALS.contains(&c.name.as_str()) && c.receiver.is_some_and(element);
            let by_another = REMOVALS_OF_AN_ARGUMENT.contains(&c.name.as_str()) && c.arguments.iter().any(|a| element(a));
            (by_itself || by_another) && declared_outside_jdk(c.node, types)
        })
    }

    /// Whether the collection is a local that the method creates with `new`.
    fn made_here(&self) -> bool {
        self.chain.iter().flat_map(|node| node.children.iter()).filter_map(|c| c.child("localVariableDeclaration")).flat_map(all_descendants).any(|d| {
            d.kind == "variableDeclarator"
                && field_names(d).iter().any(|n| n == self.collection)
                && d.child("variableInitializer").and_then(|i| i.child(EXPRESSION)).is_some_and(|value| value.children.first().is_some_and(|c| c.kind == "'new'"))
        })
    }
}

/// Whether the call or creation has an argument that `wanted` accepts.
fn hands_on(node: &SyntaxNode, wanted: &impl Fn(&SyntaxNode) -> bool) -> bool {
    let holder = match (node.child("methodCall"), node.child("creator")) {
        _ if node.kind != EXPRESSION => return false,
        (Some(method), _) => Some(method),
        (None, creator) => creator.and_then(|c| c.child("classCreatorRest")),
    };
    holder.and_then(|h| h.child("arguments")).is_some_and(|a| expressions(a).into_iter().any(wanted))
}

/// Whether the call reaches a method or constructor of the JDK that only reads the collections it
/// is given: all but the static methods of `Collections`, such as `sort`.
fn only_read_by_jdk(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .call_target(&call.span)
        .and_then(|target| target.declaring_type.as_ref())
        .is_some_and(|owner| owner.name.starts_with("java.") && owner.name != "java.util.Collections")
}

fn declared_outside_jdk(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).and_then(|target| target.declaring_type.as_ref()).is_some_and(|owner| !owner.name.starts_with("java."))
}
